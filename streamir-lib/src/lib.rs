use formatter::{statements::StmtFormatter, StreamIrFormatter};
use ir::{LoweringError, StreamIr};
use rtlola_frontend::{FrontendConfig, RtLolaError};
use thiserror::Error;

pub mod formatter;
pub mod ir;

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

pub fn optimize_all(ir: StreamIr) -> StreamIr {
    todo!()
}

pub trait Optimization {}

pub fn optimize(ir: StreamIr, optimizations: Vec<Box<dyn Optimization>>) -> StreamIr {
    todo!()
}

pub fn translate<F: StreamIrFormatter>(ir: StreamIr) -> F::Return {
    let formatter = F::new(&ir);
    let StreamIr {
        stmt,
        sr2memory: _,
        wref2window: _,
    } = ir;
    formatter.format(stmt)
}
