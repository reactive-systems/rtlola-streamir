use streamir_lib::ir::{expressions::Expr, OutputReference};

use crate::{functions::FunctionDefinition, RequirementKey, SolidityFormatter};

pub(super) struct SpawnFunction(pub(super) OutputReference, pub(super) Option<Vec<Expr>>);

impl FunctionDefinition for SpawnFunction {
    fn header(&self, f: &SolidityFormatter) -> String {
        todo!()
    }

    fn body(&self, f: &SolidityFormatter) -> String {
        todo!()
    }

    fn key(&self) -> RequirementKey {
        todo!()
    }

    fn name(&self, f: &SolidityFormatter) -> String {
        todo!()
    }
}
