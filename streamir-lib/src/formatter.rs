use crate::ir::{Stmt, StreamIr};

pub mod expressions;
pub mod function_formatter;
pub mod guards;
pub mod statements;
pub mod types;

pub trait StreamIrFormatter {
    type Return;
    fn id(&self) -> String;
    fn new(ir: &StreamIr) -> Self;
    fn format(self, ir: StreamIr) -> Self::Return;
}
