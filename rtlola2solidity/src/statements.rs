use close::CloseFunction;
use input::EvalInputFunction;
use itertools::Itertools;
use shift::ShiftFunction;
use spawn::SpawnFunction;
use std::fmt::Write;
use streamir_lib::{
    formatter::{
        expressions::ExprFormatter,
        guards::GuardFormatter,
        statements::{DefaultStmtFormatter, StmtFormatter},
        types::TypeFormatter,
    },
    ir::{
        expressions::Expr,
        memory::{Parameter, StreamMemory},
        InputReference, OutputReference, StreamReference,
    },
};
mod close;
mod eval;
mod input;
mod shift;
mod spawn;

use crate::SolidityFormatter;

impl DefaultStmtFormatter for SolidityFormatter {
    fn shift(&self, sr: StreamReference) -> String {
        self.call_function(ShiftFunction(sr), vec![])
    }

    fn input(&self, sr: InputReference) -> String {
        let sref = StreamReference::In(sr);
        let name = self.name(sref);
        match self.stream_memory(sref) {
            StreamMemory::NoMemory => "".into(),
            StreamMemory::Static(_) => {
                format!("{};", self.call_function(EvalInputFunction(sref), vec![]))
            }
            _ => unreachable!("for inputs"),
        }
    }

    fn spawn(
        &self,
        sr: OutputReference,
        with: Option<Vec<Expr>>,
        local_frequencies: Vec<streamir_lib::ir::LocalFreqRef>,
        windows: Vec<streamir_lib::ir::WindowReference>,
    ) -> String {
        assert!(windows.is_empty());
        assert!(local_frequencies.is_empty());
        let parameter = with
            .map(|expr| {
                let parameter = self
                    .stream_parameter(StreamReference::Out(sr))
                    .expect("With clause without parameters");
                expr.into_iter()
                    .zip(parameter.iter())
                    .map(|(expr, Parameter { name, ty })| {
                        format!("{} {} = {}", self.ty(ty.clone()), name, self.expr(expr))
                    })
                    .collect()
            })
            .unwrap_or_else(|| Vec::new());
        format!("{};", self.call_function(SpawnFunction { sr }, parameter))
    }

    fn eval(
        &self,
        sr: streamir_lib::ir::OutputReference,
        with: streamir_lib::ir::expressions::Expr,
    ) -> String {
        "TODO: eval".into()
    }

    fn close(
        &self,
        sr: OutputReference,
        _local_frequencies: Vec<streamir_lib::ir::LocalFreqRef>,
        _windows: Vec<streamir_lib::ir::WindowReference>,
    ) -> String {
        format!("{};", self.call_function(CloseFunction(sr), vec![]))
    }

    fn r#if(
        &self,
        guard: streamir_lib::ir::Guard,
        cons: streamir_lib::ir::Stmt,
        alt: Option<streamir_lib::ir::Stmt>,
    ) -> String {
        let cond = self.guard(guard);
        let cons = self.stmt(cons);
        if let Some(alt) = alt {
            let alt = self.stmt(alt);
            format!("if ({cond}) {{ {cons} }} else {{ {alt} }}")
        } else {
            format!("if ({cond}) {{ {cons} }}")
        }
    }

    fn iterate(
        &self,
        sr: Vec<streamir_lib::ir::OutputReference>,
        inner: streamir_lib::ir::Stmt,
    ) -> String {
        let name = self.name(sr[0].sr());
        let param_assignment = self
            .stream_parameter(sr[0].sr())
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, param)| format!("{} param{i} = param._{i};", self.ty(param.ty.clone())))
            .join("\n");
        format!(
            "for (uint i = 0; i < {name}_params.length; i++) {{
            {name}Param memory param = {name}_params[i];
            {param_assignment}
    {}
    }}",
            self.stmt(inner)
        )
    }

    fn assign(
        &self,
        sr: Vec<streamir_lib::ir::OutputReference>,
        parameter_expr: Vec<streamir_lib::ir::expressions::Expr>,
        inner: streamir_lib::ir::Stmt,
    ) -> String {
        let param_access = self.cycle_param_access(sr[0].sr());
        let assignments = parameter_expr
            .into_iter()
            .enumerate()
            .map(|(i, expr)| {
                format!(
                    "{} param{i} = {};",
                    self.ty(expr.ty.clone()),
                    self.expr(expr)
                )
            })
            .join("\n");
        let name = self.name(sr[0].sr());
        format!(
            "{{
            {assignments}\nif ({name}_buffer{param_access}.{name}_spawned) {{\n{}\n}}
        }}",
            self.stmt(inner)
        )
    }
}
