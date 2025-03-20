use std::{path::PathBuf, process::exit};

use clap::{Parser, ValueEnum};
use rtlola_frontend::{Handler, ParserConfig};
use streamir_lib::{ir::DebugFormatter, parse, translate, ParseError};

#[derive(Parser)]
struct Args {
    spec: PathBuf,
    #[clap(short, long)]
    optimize_all: bool,
    #[clap(long, value_enum, conflicts_with = "optimize_all")]
    optimize_only: Vec<Optimization>,
}

#[derive(ValueEnum, Clone)]
enum Optimization {}

fn print(
    config: &ParserConfig,
    optimize_all: bool,
    optimize_only: Vec<Optimization>,
) -> Result<String, ParseError> {
    let streamir = parse(config)?;
    let streamir = if optimize_all {
        streamir_lib::optimize_all(streamir).expect("optimize error")
    } else {
        assert!(!optimize_all);
        // streamir_lib::optimize(
        //     streamir,
        //     optimize_only
        //         .into_iter()
        //         .map(|o| Box::new(Optimization::from(o)))
        //         .collect(),
        // )
        if optimize_only.is_empty() {
            streamir
        } else {
            todo!()
        }
    };
    // println!("{:#?}", &streamir.livetime_equivalences);
    // exit(1);
    let formatter = DebugFormatter::new(&streamir);
    Ok(translate(streamir, formatter))
}

fn main() {
    let Args {
        spec,
        optimize_all,
        optimize_only,
    } = Args::parse();

    let config = ParserConfig::from_path(spec).unwrap();
    match print(&config, optimize_all, optimize_only) {
        Ok(s) => println!("{s}"),
        Err(ParseError::FrontendError(e)) => {
            let handler = Handler::from(&config);
            handler.emit_error(&e);
            exit(1)
        }
        Err(other) => {
            eprintln!("{other}");
            exit(1)
        }
    }
}
