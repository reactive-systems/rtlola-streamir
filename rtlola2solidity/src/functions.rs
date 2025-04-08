use streamir_lib::ir::{expressions::Expr, OutputReference, StreamReference};

use crate::SolidityFormatter;

impl SolidityFormatter {
    pub(crate) fn call_function<F: FunctionDefinition>(&self, f: F) -> String {
        todo!()
    }
}

pub(crate) trait FunctionDefinition {}

pub(crate) struct EvalInputFunction(pub(crate) StreamReference);

impl FunctionDefinition for EvalInputFunction {}

pub(crate) struct ShiftFunction(pub(crate) StreamReference);

impl FunctionDefinition for ShiftFunction {}

pub(crate) struct SpawnFunction(pub(crate) OutputReference, pub(crate) Option<Vec<Expr>>);

impl FunctionDefinition for SpawnFunction {}

pub(crate) struct CloseFunction(pub(crate) OutputReference);

impl FunctionDefinition for CloseFunction {}
