use anyhow::Context;
use rtlola2solidity::{interface::InterfaceConfig, SolidityFormatter};
use std::path::PathBuf;
use streamir_lib::{
    optimize, optimize_all, parse,
    rewrite_rules::{
        CombineIf, CombineIterate, CombineNestedIf, CombineSeq, ImpliedGuards, IterateAssign,
        MemoryOptimizations, MoveCommonGuardsOutside, MoveIfOutside, RemoveClose, RemoveIfs,
        RemoveShift, RemoveSpawn, SimplifyGuard,
    },
    translate, MemoryBoundMode, ParserConfig, ParserConfigExt,
};

use clap::{Parser, ValueEnum};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
/// A tool to compile RTLola specifications to Solidity
struct Args {
    /// Path to the specification
    spec_path: PathBuf,
    /// Configuration that maps function arguments/return values to input/output streams
    config_file: PathBuf,
    #[clap(long, short = 'n', default_value = "Contract")]
    /// The name of the resulting contract
    contract_name: String,
    #[clap(long, short, value_enum)]
    /// Whether to optimize the IR
    optimize: OptimizationLevel,
    /// Whether a trigger throws revert
    #[clap(long, short, value_enum, default_value_t=TriggerAction::Emit)]
    trigger_action: TriggerAction,
    #[clap(long)]
    /// The path where the output contract is written to
    output_file: PathBuf,
    /// Whether to overwrite already existing output files
    #[clap(long)]
    overwrite: bool,
}

#[derive(ValueEnum, Debug, Clone, Copy, Eq, PartialEq)]
enum OptimizationLevel {
    PartialEval,
    Rewriting,
    Memory,
    All,
}

#[derive(ValueEnum, Debug, Clone, Copy, Eq, PartialEq)]
enum TriggerAction {
    Revert,
    Emit,
}

fn main() -> anyhow::Result<()> {
    let Args {
        spec_path,
        config_file,
        contract_name,
        optimize: optimize_level,
        trigger_action,
        output_file,
        overwrite,
    } = Args::parse();

    let parser_config = ParserConfig::from_path(spec_path).context("loading specification file")?;
    let parser_config = parser_config.with_memory_bound_mode(MemoryBoundMode::Dynamic);

    let ir = parse(parser_config).context("parsing specification to StreamIR")?;

    let optimized_ir = match optimize_level {
        OptimizationLevel::PartialEval => Ok(ir),
        OptimizationLevel::Rewriting => optimize(
            ir,
            vec![
                Box::new(CombineIf),
                Box::new(SimplifyGuard),
                Box::new(MoveCommonGuardsOutside),
                Box::new(ImpliedGuards),
                Box::new(SimplifyGuard),
                Box::new(RemoveIfs),
                Box::new(CombineSeq),
                Box::new(MoveIfOutside),
                Box::new(IterateAssign),
                Box::new(CombineNestedIf),
                Box::new(CombineIterate),
                Box::new(RemoveIfs),
            ],
        ),
        OptimizationLevel::Memory => optimize(
            ir,
            vec![
                Box::new(RemoveShift),
                Box::new(MemoryOptimizations),
                Box::new(RemoveSpawn),
                Box::new(RemoveClose),
            ],
        ),
        OptimizationLevel::All => optimize_all(ir),
    }
    .context("optimizing specification")?;

    let config = std::fs::read_to_string(config_file).context("reading config file")?;
    let config = InterfaceConfig::from_toml(&config).map_err(anyhow::Error::msg)?;

    let formatter = SolidityFormatter::new(
        &optimized_ir,
        config,
        contract_name,
        trigger_action == TriggerAction::Revert,
        output_file,
        overwrite,
    );

    translate(optimized_ir, formatter).map_err(anyhow::Error::msg)
}
