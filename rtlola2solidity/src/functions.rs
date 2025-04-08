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
        let mut res = format!("{} {} {{", self.0.header(formatter), self.0.visibility());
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

    fn visibility(&self) -> Visibility {
        Visibility::Private
    }
}

pub(crate) enum Visibility {
    Private,
}

impl std::fmt::Display for Visibility {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Visibility::Private => "private",
        };
        write!(f, "{}", s)
    }
}
