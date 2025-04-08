use streamir_lib::ir::StreamReference;

use crate::{functions::FunctionDefinition, RequirementKey, SolidityFormatter};

pub(super) struct EvalInputFunction(pub(super) StreamReference);

impl FunctionDefinition for EvalInputFunction {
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
