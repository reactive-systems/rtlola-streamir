use std::fmt::Write;

use itertools::Itertools;
use streamir_lib::{
    formatter::files::{FilesFormatter, Requirement},
    ir::{expressions::Expr, OutputReference, StreamReference},
};

use crate::{RequirementKey, SolidityFormatter};

impl SolidityFormatter {
    pub(crate) fn call_function<F: FunctionDefinition>(
        &self,
        f: F,
        parameter: Vec<String>,
    ) -> String {
        format!("{}({})", f.name(self), parameter.join(","))
    }
}

impl<F: FunctionDefinition> Requirement<SolidityFormatter> for (F,) {
    fn key(&self) -> <SolidityFormatter as streamir_lib::formatter::files::FilesFormatter>::Key {
        self.0.key()
    }

    fn file(&self, formatter: &SolidityFormatter) -> std::path::PathBuf {
        formatter.file().clone()
    }

    fn format(self, formatter: &SolidityFormatter) -> String {
        let mut res = format!("{} {{", self.0.header(formatter));
        writeln!(&mut res, "{}", self.0.body(formatter)).unwrap();
        writeln!(&mut res, "}}").unwrap();
        res
    }
}

impl FilesFormatter for SolidityFormatter {
    type Key = RequirementKey;

    fn get_construct_store(&self) -> &streamir_lib::formatter::files::ConstructStore<Self> {
        todo!()
    }
}

pub(crate) trait FunctionDefinition {
    fn name(&self, f: &SolidityFormatter) -> String;

    fn header(&self, f: &SolidityFormatter) -> String;

    fn body(&self, f: &SolidityFormatter) -> String;

    fn key(&self) -> RequirementKey;
}

pub(crate) struct EvalInputFunction(pub(crate) StreamReference);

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

pub(crate) struct ShiftFunction(pub(crate) StreamReference);

impl FunctionDefinition for ShiftFunction {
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

pub(crate) struct SpawnFunction(pub(crate) OutputReference, pub(crate) Option<Vec<Expr>>);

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

pub(crate) struct CloseFunction(pub(crate) OutputReference);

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
