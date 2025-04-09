use itertools::Itertools;
use std::fmt::Write;
use streamir_lib::{
    formatter::types::TypeFormatter,
    ir::{expressions::Expr, memory::Parameter, OutputReference},
};

use crate::{functions::FunctionDefinition, RequirementKey, SolidityFormatter};

pub(super) struct SpawnFunction {
    pub(super) sr: OutputReference,
    pub(super) with: Option<Vec<Expr>>,
}

impl FunctionDefinition for SpawnFunction {
    fn header(&self, f: &SolidityFormatter) -> String {
        let parameter = f
            .stream_parameter(streamir_lib::ir::StreamReference::Out(self.sr))
            .map(|p| {
                p.iter()
                    .map(|Parameter { name, ty }| format!("{} {name}", f.ty(ty.clone())))
                    .join(",")
            })
            .unwrap_or_else(|| String::new());
        format!("{}({parameter})", self.name(f))
    }

    fn body(self, f: &SolidityFormatter) -> String {
        let name = f.name(streamir_lib::ir::StreamReference::Out(self.sr));
        match self.sr {
            OutputReference::Unparameterized(_) => format!("{name}_spawned = true;"),
            OutputReference::Parameterized(_) => {
                let param_access = f.param_access(streamir_lib::ir::StreamReference::Out(self.sr));

                let mut res = String::new();
                if f.streams_with_iteration.lock().unwrap().contains(&self.sr) {
                    writeln!(res, "if (!{name}_buffer{param_access}.{name}_spawned) {{").unwrap();
                    let p = match f
                        .stream_parameter(streamir_lib::ir::StreamReference::Out(self.sr))
                        .unwrap()
                    {
                        [] => unreachable!("used paramtererized stream with no paramters"),
                        [Parameter { name, .. }] => name,
                        p => &format!(
                            "{name}Param({{ {} }})",
                            p.iter()
                                .map(|Parameter { name, .. }| format!("{name}: {name}"))
                                .join(",")
                        ),
                    };
                    writeln!(res, "{name}_params.push({p});",).unwrap();
                    writeln!(res, "}}").unwrap();
                }
                writeln!(res, "{name}_buffer{param_access}.{name}_spawned = true;").unwrap();
                res
            }
        }
    }

    fn key(&self) -> RequirementKey {
        RequirementKey::SpawnFunction(streamir_lib::ir::StreamReference::Out(self.sr))
    }

    fn name(&self, f: &SolidityFormatter) -> String {
        format!(
            "spawn_{}",
            f.name(streamir_lib::ir::StreamReference::Out(self.sr))
        )
    }
}
