use std::fmt::Write;

use itertools::Itertools;
use streamir_lib::{
    formatter::{
        files::{FilesFormatter, Requirement},
        types::TypeFormatter,
    },
    ir::Type,
};

use crate::{RequirementKey, SolidityFormatter};

impl SolidityFormatter {
    pub(crate) fn call_function<F: FunctionDefinition>(
        &self,
        f: F,
        parameter: Vec<String>,
    ) -> String {
        let c = format!("{}({})", f.name(self), parameter.join(","));
        self.add_requirement((f,));
        c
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
        let returns = match self.0.returns(formatter).as_slice() {
            [] => String::new(),
            returns => {
                let returns = returns
                    .iter()
                    .map(|(ty, name)| format!("{} {name}", formatter.ty(ty.clone())))
                    .join(", ");
                format!(" returns ({returns})")
            }
        };
        let mut res = format!(
            "function {} {}{} {{\n",
            self.0.header(formatter),
            self.0.visibility(),
            returns
        );
        writeln!(&mut res, "{}", self.0.body(formatter)).unwrap();
        writeln!(&mut res, "}}").unwrap();
        res
    }
}

impl FilesFormatter for SolidityFormatter {
    type Key = RequirementKey;

    fn get_construct_store(&self) -> &streamir_lib::formatter::files::ConstructStore<Self> {
        &self.construct_store
    }

    fn overwrite(&self) -> bool {
        self.overwrite
    }
}

pub(crate) trait FunctionDefinition {
    fn name(&self, f: &SolidityFormatter) -> String;

    fn header(&self, f: &SolidityFormatter) -> String;

    fn body(self, f: &SolidityFormatter) -> String;

    fn key(&self) -> RequirementKey;

    fn visibility(&self) -> Visibility {
        Visibility::Private
    }

    fn returns(&self, _f: &SolidityFormatter) -> Vec<(Type, String)> {
        vec![]
    }
}

pub(crate) enum Visibility {
    Private,
    Public,
}

impl std::fmt::Display for Visibility {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Visibility::Private => "private",
            Visibility::Public => "public",
        };
        write!(f, "{}", s)
    }
}
