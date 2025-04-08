use streamir_lib::ir::OutputReference;

use crate::{functions::FunctionDefinition, RequirementKey, SolidityFormatter};

pub(super) struct CloseFunction(pub(super) OutputReference);

impl FunctionDefinition for CloseFunction {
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
