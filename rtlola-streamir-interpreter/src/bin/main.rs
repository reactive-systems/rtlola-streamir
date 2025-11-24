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
use rtlola_io_plugins::outputs::{TotalIncremental, VerbosityAnnotations, VerdictsSink};
use rtlola_io_plugins::rtlola_frontend;
use rtlola_io_plugins::time::RelativeFloat;
use rtlola_streamir_interpreter::config::builder::ConfigBuilder;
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
}

#[derive(ValueEnum, Clone, Debug)]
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

fn main() -> anyhow::Result<()> {
    let Args {
        spec,
        trace,
        verbosity,
        output_streams,
        optimize,
        output_format,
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

    let mut event_source =
        CsvEventSource::<RelativeFloat>::setup(None, CsvInputSourceKind::File(trace), &ir)
            .map_err(|e| anyhow!("{e}"))?;

    let mut logger_sink = LogPrinter::<RelativeFloat, Ansi<_>>::new_with_annotations(
        verbosity.into(),
        &ir,
        annotations.clone(),
    )
    .unwrap()
    .sink(stdout());
    let mut csv_sink = CsvVerdictSink::<RelativeFloat, Stdout>::for_verbosity(
        &ir,
        stdout(),
        verbosity.into(),
        annotations,
    )
    .map_err(|e| anyhow!(e))?;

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
        let verdict = monitor.accept_event(inputs.into(), ts).unwrap();
        match output_format {
            OutputFormat::Logger => {
                logger_sink
                    .sink_verdicts(verdict)
                    .context("writing event verdict to logger")?;
            }
            OutputFormat::Csv => {
                csv_sink
                    .sink_verdicts(verdict)
                    .context("writing event verdict to csv")?;
            }
            OutputFormat::Benchmark => unsafe {
                std::mem::forget(ptr::read_volatile(&verdict));
            },
        }
        last_ts = ts;
    }
    let verdicts = monitor.finish(last_ts);
    match output_format {
        OutputFormat::Logger => {
            for (ts, timed_verdict) in verdicts {
                logger_sink
                    .sink_verdict(ts, timed_verdict)
                    .context("writing final timed verdicts to logger")?
            }
        }
        OutputFormat::Csv => {
            for (ts, timed_verdict) in verdicts {
                csv_sink
                    .sink_verdict(ts, timed_verdict)
                    .context("writing final timed verdicts to csv")?
            }
        }
        OutputFormat::Benchmark => {
            unsafe {
                std::mem::forget(ptr::read_volatile(&verdicts));
            }
            println!("{}", start.elapsed().as_secs_f64());
        }
    }
    Ok(())
}
