use std::io::{stderr, Stderr};
use std::path::PathBuf;
use std::ptr;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context};
use clap::{Parser, ValueEnum};
use rtlola_io_plugins::inputs::csv_plugin::{CsvEventSource, CsvInputSourceKind, CsvRecord};
use rtlola_io_plugins::inputs::{EventFactory, EventSource, MappedFactory};
use rtlola_io_plugins::outputs::csv_plugin::{CsvVerbosity, CsvVerdictSink};
use rtlola_io_plugins::outputs::{VerbosityAnnotations, VerdictsSink};
use rtlola_io_plugins::rtlola_frontend;
use rtlola_io_plugins::time::RelativeFloat;
use rtlola_streamir::ir::StreamIr;
use rtlola_streamir::{Handler, ParseError, ParserConfig};
use rtlola_streamir_interpreter::Monitor;

#[derive(Parser, Debug, Clone)]
struct Args {
    spec: PathBuf,
    trace: PathBuf,
    #[arg(short, long, value_enum, default_value_t=Verbosity::Outputs)]
    verbosity: Verbosity,
    #[arg(long, conflicts_with = "verbosity")]
    output_streams: Vec<String>,
    #[arg(short, long)]
    optimize: bool,
    #[arg(long)]
    benchmark: bool,
}

#[derive(ValueEnum, Clone, Debug)]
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

fn build(
    config: &ParserConfig,
    trace: PathBuf,
    verbosity: Verbosity,
    output_streams: Vec<String>,
    optimize: bool,
) -> anyhow::Result<(
    Monitor,
    CsvEventSource<RelativeFloat>,
    MappedFactory<CsvRecord>,
    CsvVerdictSink<RelativeFloat, Stderr>,
)> {
    let ir = rtlola_frontend::parse(config)?;
    let input_map = ir
        .inputs
        .iter()
        .map(|i| (i.name.clone(), i.reference))
        .collect();
    let event_source =
        CsvEventSource::<RelativeFloat>::setup(None, CsvInputSourceKind::File(trace), &ir)
            .map_err(|e| anyhow!("{e}"))?;
    let factory = MappedFactory::<CsvRecord>::new(input_map, event_source.init_data().unwrap())
        .map_err(|e| anyhow!("{e}"))?;
    let annotations = VerbosityAnnotations::new_with_debug(&ir, &output_streams)?;
    let verdict_sink = CsvVerdictSink::<RelativeFloat, _>::for_verbosity(
        &ir,
        stderr(),
        if output_streams.is_empty() {
            verbosity.into()
        } else {
            CsvVerbosity::Silent
        },
        annotations,
    )
    .map_err(|e| anyhow!(e))?;
    let streamir: StreamIr = ir.try_into()?;

    let monitor = Monitor::build(streamir, optimize);

    Ok((monitor, event_source, factory, verdict_sink))
}

fn run(
    mut monitor: Monitor,
    mut csv_source: CsvEventSource<RelativeFloat>,
    factory: MappedFactory<CsvRecord>,
    mut csv_writer: CsvVerdictSink<RelativeFloat, Stderr>,
    benchmark: bool,
) -> anyhow::Result<()> {
    let start = Instant::now();
    let mut last_ts = Duration::new(0, 0);
    while let Some((inputs, ts)) = csv_source
        .next_event()
        .context("getting next event from csv source")?
    {
        let inputs = factory.get_event(inputs).map_err(|e| anyhow!("{e:?}"))?;
        let verdict = monitor.accept_event(inputs.into(), ts);
        if !benchmark {
            csv_writer
                .sink_verdicts(verdict)
                .context("writing event verdict to csv")?;
        } else {
            unsafe {
                std::mem::forget(ptr::read_volatile(&verdict));
            }
        }
        last_ts = ts;
    }
    let verdicts = monitor.finish(last_ts);
    if !benchmark {
        for (ts, timed_verdict) in verdicts {
            csv_writer
                .sink_verdict(ts, timed_verdict)
                .context("writing final timed verdicts to csv")?;
        }
    } else {
        unsafe {
            std::mem::forget(ptr::read_volatile(&verdicts));
        }
        println!("{}", start.elapsed().as_secs_f64());
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let Args {
        spec,
        trace,
        verbosity,
        output_streams,
        optimize,
        benchmark,
    } = Args::parse();

    let output_streams = output_streams
        .iter()
        .flat_map(|s| s.split(","))
        .map(|s| s.trim().to_string())
        .collect();

    let config = ParserConfig::from_path(spec).context("loading specification file")?;
    match build(&config, trace, verbosity, output_streams, optimize) {
        Ok((monitor, source, factory, sink)) => {
            run(monitor, source, factory, sink, benchmark).context("running monitor")
        }
        Err(e) => {
            if let Some(ParseError::FrontendError(e)) = e.downcast_ref() {
                let handler = Handler::from(&config);
                handler.emit_error(e);
                std::process::exit(1);
            } else {
                Err(e)
            }
        }
    }
}
