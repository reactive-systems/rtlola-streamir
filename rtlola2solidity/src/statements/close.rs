use itertools::Itertools;
use std::fmt::Write;
use streamir_lib::{
    formatter::types::TypeFormatter,
    ir::{memory::Parameter, OutputReference},
};

use crate::{functions::FunctionDefinition, RequirementKey, SolidityFormatter};

pub(super) struct CloseFunction(pub(super) OutputReference);

impl FunctionDefinition for CloseFunction {
    fn header(&self, f: &SolidityFormatter) -> String {
        let parameter = f
            .stream_parameter(streamir_lib::ir::StreamReference::Out(self.0))
            .map(|p| {
                p.iter()
                    .map(|Parameter { name, ty }| format!("{} {name}", f.ty(ty.clone())))
                    .join(",")
            })
            .unwrap_or_else(|| String::new());
        format!("{}({parameter})", self.name(f))
    }

    fn body(self, f: &SolidityFormatter) -> String {
        let name = f.name(streamir_lib::ir::StreamReference::Out(self.0));
        match self.0 {
            OutputReference::Unparameterized(_) => format!("{name}_spawned = false;"),
            OutputReference::Parameterized(_) => {
                let param_access = f.param_access(streamir_lib::ir::StreamReference::Out(self.0));

                let mut res = String::new();
                writeln!(res, "{name}_buffer{param_access}.{name}_spawned = true;").unwrap();
                if f.streams_with_iteration.lock().unwrap().contains(&self.0) {
                    writeln!(
                        res,
                        "for (uint i = 0; i < {name}_params.length; i++) {{) {{"
                    )
                    .unwrap();
                    let condition = match f
                        .stream_parameter(streamir_lib::ir::StreamReference::Out(self.0))
                        .unwrap()
                    {
                        [] => unreachable!("used paramtererized stream with no paramters"),
                        [Parameter { name, .. }] => format!("{name}_params[i] == {name}"),
                        p => p
                            .iter()
                            .map(|Parameter { name: pname, .. }| {
                                format!("{name}_params[i].{pname} == {pname}")
                            })
                            .join(" && "),
                    };
                    writeln!(res, "if ({condition}) {{").unwrap();
                    writeln!(res, "delete {name}_params[i];",).unwrap();
                    writeln!(res, "return;",).unwrap();
                    writeln!(res, "}}").unwrap();
                    writeln!(res, "}}").unwrap();
                }
                res
            }
        }
    }

    fn key(&self) -> RequirementKey {
        RequirementKey::CloseFunction(streamir_lib::ir::StreamReference::Out(self.0))
    }

    fn name(&self, f: &SolidityFormatter) -> String {
        format!(
            "close_{}",
            f.name(streamir_lib::ir::StreamReference::Out(self.0))
        )
    }
}
