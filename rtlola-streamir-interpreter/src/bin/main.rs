use std::io::{stdout, Stdout};
use std::path::PathBuf;
use std::ptr;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context};
use clap::{Parser, ValueEnum};
use rtlola_io_plugins::inputs::csv_plugin::{CsvEventSource, CsvInputSourceKind, CsvRecord};
use rtlola_io_plugins::inputs::{AssociatedEventFactory, EventSource};
use rtlola_io_plugins::outputs::csv_plugin::{CsvVerbosity, CsvVerdictSink};
use rtlola_io_plugins::outputs::log_printer::LogPrinter;
use rtlola_io_plugins::outputs::{
    DiscardSink, TotalIncremental, VerbosityAnnotations, VerdictsSink,
};
use rtlola_io_plugins::rtlola_frontend::{self, RtLolaMir};
use rtlola_io_plugins::time::RelativeFloat;
use rtlola_streamir_interpreter::config::builder::ConfigBuilder;
use rtlola_streamir_interpreter::queries::{
    bright_sky::BrightSky, sqlite::SqliteDatabase, tile38::Tile38Database, QueryInterface,
};
use termcolor::Ansi;

#[derive(Parser, Debug, Clone)]
struct Args {
    spec: PathBuf,
    trace: PathBuf,
    #[arg(short, long, value_enum, default_value_t=Verbosity::Outputs)]
    verbosity: Verbosity,
    #[arg(long)]
    output_streams: Vec<String>,
    #[arg(long)]
    optimize: bool,
    #[arg(long, value_enum, default_value_t=OutputFormat::Logger)]
    output_format: OutputFormat,
    #[arg(long)]
    database: Option<String>,
    #[arg(long)]
    database_backend: DatabaseBackend,
}

#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
enum DatabaseBackend {
    Sqlite,
    Tile38,
    BrightSky,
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
    Outputs,
    Streams,
}

impl From<Verbosity> for CsvVerbosity {
    fn from(other: Verbosity) -> CsvVerbosity {
        match other {
            Verbosity::Silent => CsvVerbosity::Silent,
            Verbosity::Trigger => CsvVerbosity::Warnings,
            Verbosity::Outputs => CsvVerbosity::Outputs,
            Verbosity::Streams => CsvVerbosity::Streams,
        }
    }
}

impl From<Verbosity> for rtlola_io_plugins::outputs::log_printer::Verbosity {
    fn from(value: Verbosity) -> Self {
        match value {
            Verbosity::Silent => rtlola_io_plugins::outputs::log_printer::Verbosity::Silent,
            Verbosity::Trigger => rtlola_io_plugins::outputs::log_printer::Verbosity::Warnings,
            Verbosity::Outputs => rtlola_io_plugins::outputs::log_printer::Verbosity::Outputs,
            Verbosity::Streams => rtlola_io_plugins::outputs::log_printer::Verbosity::Streams,
        }
    }
}

fn run<Interface: QueryInterface, S: VerdictsSink<TotalIncremental, RelativeFloat>>(
    ir: RtLolaMir,
    mut event_source: CsvEventSource<RelativeFloat>,
    mut verdict_sink: S,
    optimize: bool,
    benchmark: bool,
    database: Option<String>,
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
    let config = if let Some(database) = database {
        config.with_connection(database)
    } else {
        config
    }
    .with_database_interface::<Interface>();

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

macro_rules! database_backend {
    ($ir:expr, $event_source:expr, $csv_sink:expr, $optimize:expr, $benchmark:expr, $database:expr, $database_backend:expr) => {
        match $database_backend {
            DatabaseBackend::Sqlite => run::<SqliteDatabase, _>(
                $ir,
                $event_source,
                $csv_sink,
                $optimize,
                $benchmark,
                $database,
            ),
            DatabaseBackend::Tile38 => run::<Tile38Database, _>(
                $ir,
                $event_source,
                $csv_sink,
                $optimize,
                $benchmark,
                $database,
            ),
            DatabaseBackend::BrightSky => run::<BrightSky, _>(
                $ir,
                $event_source,
                $csv_sink,
                $optimize,
                $benchmark,
                $database,
            ),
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
        database,
        database_backend,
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

    let event_source =
        CsvEventSource::<RelativeFloat>::setup(None, CsvInputSourceKind::File(trace), &ir)
            .map_err(|e| anyhow!("{e}"))?;

    let benchmark = output_format == OutputFormat::Benchmark;

    match output_format {
        OutputFormat::Logger => {
            let logger_sink = LogPrinter::<RelativeFloat, Ansi<_>>::new_with_annotations(
                verbosity.into(),
                &ir,
                annotations.clone(),
            )
            .unwrap()
            .sink(stdout());
            database_backend!(
                ir,
                event_source,
                logger_sink,
                optimize,
                benchmark,
                database,
                database_backend
            )?;
        }
        OutputFormat::Csv => {
            let csv_sink = CsvVerdictSink::<RelativeFloat, Stdout>::for_verbosity(
                &ir,
                stdout(),
                verbosity.into(),
                annotations,
            )
            .map_err(|e| anyhow!(e))?;
            database_backend!(
                ir,
                event_source,
                csv_sink,
                optimize,
                benchmark,
                database,
                database_backend
            )?;
        }
        OutputFormat::Benchmark => {
            let sink = DiscardSink::default();
            database_backend!(
                ir,
                event_source,
                sink,
                optimize,
                benchmark,
                database,
                database_backend
            )?;
        }
    }

    Ok(())
}
