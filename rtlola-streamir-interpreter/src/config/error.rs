//! Module to collect the errors produced by the [ConfigBuilder]
use rtlola_io_plugins::rtlola_frontend::RtLolaError;
use rtlola_streamir::ir::LoweringError;
use thiserror::Error;

#[derive(Debug, Error)]
/// Enum to collect the different Errors
pub enum BuilderError {
    /// Error while building the [StreamIr]
    #[error("Invalid Specification for the StreamIR: {0}")]
    StreamIrLowering(#[from] LoweringError),
    /// Error while reading the specification from a path
    #[error("Invalid path: {0}")]
    Io(#[from] std::io::Error),
    /// Error while building the [RtLolaMir]
    #[error("Invalid Specification: {0}")]
    Frontend(#[from] RtLolaError),
    /// Error while optimizing the [StreamIr]
    #[error("Invalid Rewrite: {0}")]
    Rewrite(#[from] rtlola_streamir::rewrite_rules::RewriteError),
}
