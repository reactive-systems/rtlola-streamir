use std::fmt::format;

use itertools::Itertools;
use streamir_lib::ir::{OutputReference, StreamReference};

use crate::{functions::FunctionDefinition, RequirementKey, SolidityFormatter};

pub(super) struct ShiftFunction(pub(super) StreamReference);

impl FunctionDefinition for ShiftFunction {
    fn header(&self, f: &SolidityFormatter) -> String {
        let parameter = f
            .stream_parameter(self.0)
            .map(|p| p.iter().map(|p| &p.name).join(","))
            .unwrap_or_else(|| String::new());
        format!("{}({parameter})", self.name(f))
    }

    fn body(&self, f: &SolidityFormatter) -> String {
        let name = f.name(self.0);
        let bound = f
            .stream_memory(self.0)
            .buffer()
            .map(|b| {
                b.bound()
                    .expect("The current implementation only supports a bounded streambuffer")
            })
            .unwrap_or_else(|| 0);
        match self.0 {
            StreamReference::In(_) | StreamReference::Out(OutputReference::Unparameterized(_)) => {
                todo!()
            }
            StreamReference::Out(OutputReference::Parameterized(_)) => todo!(),
        }
    }

    fn key(&self) -> RequirementKey {
        RequirementKey::ShiftFunction(self.0)
    }

    fn name(&self, f: &SolidityFormatter) -> String {
        format!("shift_{}", f.name(self.0))
    }
}
