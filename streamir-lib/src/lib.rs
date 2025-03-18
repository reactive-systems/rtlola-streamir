use formatter::{statements::StmtFormatter, StreamIrFormatter};
use ir::{LoweringError, StreamIr};
use rewrite_rules::{
    assign::IterateAssign, combine_if::CombineIf, combine_iterate::CombineIterate,
    combine_seq::CombineSeq, if_outside::MoveIfOutside, implied_guards::ImpliedGuards,
    memory_optimizations::MemoryOptimizations, nested_ifs::CombineNestedIf, remove_ifs::RemoveIfs,
    remove_shift::RemoveShift, simplify_guard::SimplifyGuard, skip::RemoveSkip, RewriteError,
    RewriteRule, Rewriter,
};
use rtlola_frontend::{FrontendConfig, RtLolaError};
use thiserror::Error;

pub mod formatter;
pub mod ir;
pub mod rewrite_rules;

#[derive(Clone, Debug, Error)]
pub enum ParseError {
    #[error("Parser error: {0}")]
    FrontendError(#[from] RtLolaError),
    #[error("Lowering error: {0}")]
    LoweringError(#[from] LoweringError),
}

pub fn parse<'a>(config: impl Into<FrontendConfig<'a>>) -> Result<StreamIr, ParseError> {
    let mir = rtlola_frontend::parse(config)?;
    let streamir: StreamIr = mir.try_into()?;
    Ok(streamir)
}

pub fn optimize_all(ir: StreamIr) -> Result<StreamIr, RewriteError> {
    optimize(
        ir,
        vec![
            Box::new(SimplifyGuard {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
            Box::new(CombineIf {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
            Box::new(ImpliedGuards {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
            Box::new(MoveIfOutside {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
            Box::new(IterateAssign {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
            Box::new(CombineNestedIf {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
            Box::new(CombineIterate {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
            Box::new(RemoveIfs {}),
            Box::new(RemoveShift {}),
            Box::new(MemoryOptimizations {}),
        ],
    )
}

pub fn optimize(ir: StreamIr, rules: Vec<Box<dyn RewriteRule>>) -> Result<StreamIr, RewriteError> {
    let rewriter = Rewriter::new(rules);
    rewriter.run(ir)
}

pub fn translate<F: StreamIrFormatter>(ir: StreamIr) -> F::Return {
    let formatter = F::new(&ir);
    formatter.format(ir)
}
