use std::io::{Stdout, stdout};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{ptr, thread};

use anyhow::{Context, anyhow};
use clap::{Parser, ValueEnum};
use rtlola_io_plugins::inputs::csv_plugin::{CsvEventSource, CsvInputSourceKind, CsvRecord};
use rtlola_io_plugins::inputs::{AssociatedEventFactory, EventSource};
use rtlola_io_plugins::outputs::csv_plugin::{CsvVerbosity, CsvVerdictSink};
use rtlola_io_plugins::outputs::log_printer::LogPrinter;
use rtlola_io_plugins::outputs::{
    DiscardSink, TotalIncremental, VerbosityAnnotations, VerdictsSink,
};
use rtlola_io_plugins::rtlola_frontend::{self, RtLolaMir};
use rtlola_io_plugins::time::{OutputTimeRepresentation, RelativeFloat};
use rtlola_streamir::ir::StreamIr;
use rtlola_streamir_interpreter::config::builder::ConfigBuilder;
#[cfg(feature = "bright_sky")]
use rtlola_streamir_interpreter::queries::bright_sky::BrightSky;
#[cfg(feature = "sqlite")]
use rtlola_streamir_interpreter::queries::sqlite::SqliteDatabase;
#[cfg(feature = "tile38")]
use rtlola_streamir_interpreter::queries::tile38::Tile38Database;
use termcolor::Ansi;

#[derive(Parser, Debug, Clone)]
struct Args {
    spec: PathBuf,
    #[arg(long)]
    trace: Option<PathBuf>,
    #[arg(short, long, value_enum, default_value_t=Verbosity::Outputs)]
    verbosity: Verbosity,
    #[arg(long)]
    output_streams: Vec<String>,
    #[arg(long)]
    optimize: bool,
    #[arg(long, value_enum, default_value_t=OutputFormat::Logger)]
    output_format: OutputFormat,
    #[arg(long)]
    online: bool,
    #[command(flatten)]
    queries: QueryArgs,
}

// The arguments for database queries. Is empty without the `queries` feature.
#[derive(clap::Args, Debug, Clone)]
struct QueryArgs {
    #[cfg(feature = "queries")]
    #[arg(long)]
    database: Option<String>,
    #[cfg(feature = "queries")]
    #[arg(long)]
    database_backend: DatabaseBackend,
    #[cfg(feature = "queries")]
    #[arg(long, conflicts_with = "online")]
    query_delay: Option<f64>,
}

#[cfg(feature = "queries")]
#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
enum DatabaseBackend {
    #[cfg(feature = "sqlite")]
    Sqlite,
    #[cfg(feature = "tile38")]
    Tile38,
    #[cfg(feature = "bright_sky")]
    BrightSky,
}

impl QueryArgs {
    #[cfg(feature = "queries")]
    fn apply<St, S, V, Vt: OutputTimeRepresentation>(
        self,
        config: ConfigBuilder<StreamIr, St, S, V, Vt>,
    ) -> ConfigBuilder<StreamIr, St, S, V, Vt> {
        let config =
            config.with_query_delay(Duration::from_secs_f64(self.query_delay.unwrap_or(0.0)));
        let Some(database) = self.database else {
            return config;
        };
        match self.database_backend {
            #[cfg(feature = "sqlite")]
            DatabaseBackend::Sqlite => config.with_database::<SqliteDatabase>(database),
            #[cfg(feature = "tile38")]
            DatabaseBackend::Tile38 => config.with_database::<Tile38Database>(database),
            #[cfg(feature = "bright_sky")]
            DatabaseBackend::BrightSky => config.with_database::<BrightSky>(database),
        }
    }

    #[cfg(not(feature = "queries"))]
    fn apply<St, S, V, Vt: OutputTimeRepresentation>(
        self,
        config: ConfigBuilder<StreamIr, St, S, V, Vt>,
    ) -> ConfigBuilder<StreamIr, St, S, V, Vt> {
        config
    }
}

#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
enum OutputFormat {
    Logger,
    Csv,
    Benchmark,
}

#[derive(ValueEnum, Clone, Debug, Copy)]
enum Verbosity {
    Silent,
    Trigger,
    Public,
    Outputs,
    Streams,
}

impl From<Verbosity> for CsvVerbosity {
    fn from(other: Verbosity) -> CsvVerbosity {
        match other {
            Verbosity::Silent => CsvVerbosity::Silent,
            Verbosity::Trigger => CsvVerbosity::Warnings,
            Verbosity::Outputs => CsvVerbosity::Outputs,
            Verbosity::Public => CsvVerbosity::Public,
            Verbosity::Streams => CsvVerbosity::Streams,
        }
    }
}

impl From<Verbosity> for rtlola_io_plugins::outputs::log_printer::Verbosity {
    fn from(value: Verbosity) -> Self {
        match value {
            Verbosity::Silent => rtlola_io_plugins::outputs::log_printer::Verbosity::Silent,
            Verbosity::Trigger => rtlola_io_plugins::outputs::log_printer::Verbosity::Warnings,
            Verbosity::Public => rtlola_io_plugins::outputs::log_printer::Verbosity::Public,
            Verbosity::Outputs => rtlola_io_plugins::outputs::log_printer::Verbosity::Outputs,
            Verbosity::Streams => rtlola_io_plugins::outputs::log_printer::Verbosity::Streams,
        }
    }
}

fn run_online<S: VerdictsSink<TotalIncremental, RelativeFloat> + Send + 'static>(
    ir: RtLolaMir,
    mut event_source: CsvEventSource<RelativeFloat>,
    mut verdict_sink: S,
    optimize: bool,
    queries: QueryArgs,
) -> anyhow::Result<()> {
    let config = ConfigBuilder::new()
        .online()
        .with_ir(ir)?
        .output_time::<RelativeFloat>()
        .with_event_factory::<<CsvRecord as AssociatedEventFactory>::Factory>()
        .with_verdict::<TotalIncremental>();
    let config = queries.apply(config);
    let config = if optimize {
        config.optimize_all()?
    } else {
        config
    };
    let (monitor, receiver) = config.build().into_queued(event_source.init_data()?);

    let output_handler = thread::spawn(move || {
        while let Ok(verdict) = receiver.recv() {
            let (ts, event) = verdict.into_parts();
            verdict_sink.sink_verdict(ts, event).unwrap();
        }
    });

    monitor.start().unwrap();
    while let Some((inputs, _)) = event_source
        .next_event()
        .context("getting next event from csv source")?
    {
        monitor.accept_event(inputs, ()).unwrap();
    }
    monitor.end().unwrap();
    output_handler.join().unwrap();
    Ok(())
}

fn run<S: VerdictsSink<TotalIncremental, RelativeFloat>>(
    ir: RtLolaMir,
    mut event_source: CsvEventSource<RelativeFloat>,
    mut verdict_sink: S,
    optimize: bool,
    benchmark: bool,
    queries: QueryArgs,
) -> anyhow::Result<()> {
    let config = ConfigBuilder::new()
        .offline::<RelativeFloat>()
        .with_ir(ir)?
        .output_time::<RelativeFloat>()
        .with_event_factory::<<CsvRecord as AssociatedEventFactory>::Factory>()
        .with_verdict::<TotalIncremental>();
    let config = if optimize {
        config.optimize_all()?
    } else {
        config
    };
    let config = queries.apply(config);

    let mut monitor = config
        .build()
        .monitor_with_data(event_source.init_data()?)
        .unwrap();

    let start = Instant::now();
    let mut last_ts = Duration::new(0, 0);
    while let Some((inputs, ts)) = event_source
        .next_event()
        .context("getting next event from csv source")?
    {
        let verdict = monitor.accept_event(inputs, ts).unwrap();
        if !benchmark {
            verdict_sink
                .sink_verdicts(verdict)
                .map_err(|e| anyhow!("{}", e))?;
        }
        last_ts = ts;
    }
    let verdicts = monitor.finish(last_ts);
    if benchmark {
        unsafe {
            std::mem::forget(ptr::read_volatile(&verdicts));
        }
        println!("{}", start.elapsed().as_secs_f64());
    } else {
        for (ts, timed_verdict) in verdicts {
            verdict_sink
                .sink_verdict(ts, timed_verdict)
                .map_err(|e| anyhow!("{}", e))?;
        }
    }
    Ok(())
}

macro_rules! run_monitor1 {
    ($ir:expr, $trace:expr, $output_format:expr, $optimize:expr, $benchmark:expr, $online:expr, $verbosity:expr, $annotations:expr, $queries:expr) => {
        let input = match $trace {
            Some(trace) => CsvInputSourceKind::File(trace),
            None => CsvInputSourceKind::StdIn,
        };

        let event_source = CsvEventSource::<RelativeFloat>::setup(None, input, &$ir)
            .map_err(|e| anyhow!("{e}"))?;
        run_monitor2!(
            $ir,
            event_source,
            $output_format,
            $optimize,
            $benchmark,
            $online,
            $verbosity,
            $annotations,
            $queries
        )
    };
}

macro_rules! run_monitor2 {
    ($ir:expr, $event_source:expr, $output_format:expr, $optimize:expr, $benchmark:expr, $online:expr, $verbosity:expr, $annotations:expr, $queries:expr) => {
        match $output_format {
            OutputFormat::Logger => {
                let logger_sink = LogPrinter::<RelativeFloat, Ansi<_>>::new_with_annotations(
                    $verbosity.into(),
                    &$ir,
                    $annotations.clone(),
                )
                .unwrap()
                .sink(stdout());
                run_monitor3!(
                    $ir,
                    $event_source,
                    logger_sink,
                    $optimize,
                    $benchmark,
                    $online,
                    $queries
                )?;
            }
            OutputFormat::Csv => {
                let csv_sink = CsvVerdictSink::<RelativeFloat, Stdout>::for_verbosity(
                    &$ir,
                    stdout(),
                    $verbosity.into(),
                    $annotations,
                )
                .map_err(|e| anyhow!(e))?;
                run_monitor3!(
                    $ir,
                    $event_source,
                    csv_sink,
                    $optimize,
                    $benchmark,
                    $online,
                    $queries
                )?;
            }
            OutputFormat::Benchmark => {
                let sink = DiscardSink::default();
                run_monitor3!(
                    $ir,
                    $event_source,
                    sink,
                    $optimize,
                    $benchmark,
                    $online,
                    $queries
                )?;
            }
        }
    };
}

macro_rules! run_monitor3 {
    ($ir:expr, $event_source:expr, $logger_sink:expr, $optimize:expr, $benchmark:expr, $online:expr, $queries:expr) => {
        if $online {
            assert!(!$benchmark);
            run_online($ir, $event_source, $logger_sink, $optimize, $queries)
        } else {
            run(
                $ir,
                $event_source,
                $logger_sink,
                $optimize,
                $benchmark,
                $queries,
            )
        }
    };
}

fn main() -> anyhow::Result<()> {
    let Args {
        spec,
        trace,
        verbosity,
        output_streams,
        optimize,
        output_format,
        online,
        queries,
    } = Args::parse();
    let config = rtlola_frontend::ParserConfig::from_path(spec).unwrap_or_else(|e| {
        eprintln!("{}", e);
        std::process::exit(1)
    });
    let handler = rtlola_frontend::Handler::from(&config);
    let ir = rtlola_frontend::parse(&config).unwrap_or_else(|e| {
        handler.emit_error(&e);
        std::process::exit(1);
    });
    let output_streams = output_streams
        .iter()
        .flat_map(|s| s.split(","))
        .map(|s| s.trim().to_string())
        .collect::<Vec<_>>();
    let annotations = VerbosityAnnotations::new_with_debug(&ir, &output_streams)?;
    let benchmark = output_format == OutputFormat::Benchmark;

    run_monitor1!(
        ir,
        trace,
        output_format,
        optimize,
        benchmark,
        online,
        verbosity,
        annotations,
        queries
    );

    Ok(())
}
