use std::path::PathBuf;

use anyhow::Context;
use clap::Parser;
use rtlola2rust::{MainFunction, RustFormatter};
use streamir_lib::{optimize_all, parse, translate, ParserConfig};

#[derive(Parser)]
struct Args {
    spec: PathBuf,
    #[clap(short, long)]
    optimize: bool,
    #[clap(short = 'd', long, default_value = ".")]
    output_dir: PathBuf,
    #[clap(long)]
    overwrite: bool,
    #[clap(short, long, value_enum, default_value_t=MainFunction::NoMain)]
    main: MainFunction,
}

fn main() -> anyhow::Result<()> {
    let Args {
        spec,
        optimize,
        output_dir,
        overwrite,
        main,
    } = Args::parse();
    let config = ParserConfig::from_path(spec).context("Loading specification file")?;
    let mut ir = parse(&config).context("parsing specification")?;
    if optimize {
        ir = optimize_all(ir).context("optimizing StreamIR")?;
    }
    let formatter = RustFormatter::new(&ir, output_dir, overwrite, main);
    translate(ir, formatter).context("generating rust code")
}
