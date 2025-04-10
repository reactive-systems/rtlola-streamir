use close::CloseFunction;
use eval::EvalFunction;
use input::EvalInputFunction;
use itertools::Itertools;
use shift::ShiftFunction;
use spawn::SpawnFunction;
use streamir_lib::{
    formatter::{
        expressions::ExprFormatter,
        guards::GuardFormatter,
        statements::{DefaultStmtFormatter, StmtFormatter},
        types::TypeFormatter,
    },
    ir::{
        expressions::{Constant, Expr, ExprKind},
        memory::{Parameter, StreamMemory},
        InputReference, Origin, OutputReference, StreamAccessKind, StreamReference,
    },
};
mod close;
mod eval;
mod input;
mod shift;
mod spawn;

use crate::{functions::TriggerFunction, SolidityFormatter};

impl DefaultStmtFormatter for SolidityFormatter {
    fn shift(&self, sr: StreamReference) -> String {
        let parameter = self.get_parameter_from_iterator(sr);
        format!("{};", self.call_function(ShiftFunction(sr), parameter))
    }

    fn input(&self, sr: InputReference) -> String {
        match self.stream_memory(StreamReference::In(sr)) {
            StreamMemory::NoMemory => "".into(),
            StreamMemory::Static(_) => format!(
                "{};",
                self.call_function(
                    EvalInputFunction(sr),
                    vec![self.name(StreamReference::In(sr)).to_string()],
                )
            ),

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

    fn eval(&self, sr: OutputReference, with: Expr) -> String {
        if let Some(trigger_idx) = self.triggers.get(&sr) {
            let ExprKind::Constant(Constant::Str(msg)) = &with.kind else {
                panic!("Trigger messages have to be static")
            };
            format!(
                "{};",
                self.call_function(TriggerFunction(*trigger_idx, msg.into()), vec![])
            )
        } else {
            let mut binding = self.output_idx.lock().unwrap();
            let idx_counter = binding.entry(sr.sr()).or_default();
            let idx = *idx_counter;
            *idx_counter += 1;
            let parameter = self.get_parameter_from_iterator(StreamReference::Out(sr));
            let syn_accesses = self
                .accesses(StreamReference::Out(sr))
                .iter()
                .filter_map(|(sr, accesses)| {
                    let sync_accesses = accesses
                        .iter()
                        .filter(|(o, _a)| matches!(o, Origin::EvalWith(i) if *i == idx))
                        .filter(|(_o, a)| matches!(a, StreamAccessKind::Sync))
                        .collect::<Vec<_>>();
                    (!sync_accesses.is_empty()).then(|| sr)
                })
                .copied()
                .collect::<Vec<_>>();

            let parameter = parameter
                .into_iter()
                .chain(syn_accesses.iter().map(|sr| self.name(*sr).to_string()))
                .collect();

            let ty = with.ty.clone();
            let c = self.call_function(
                EvalFunction {
                    sr: sr,
                    with,
                    idx,
                    syn_accesses,
                },
                parameter,
            );
            format!("{} {} = {c};", self.ty(ty), self.name(sr.sr()))
        }
    }

    fn close(
        &self,
        sr: OutputReference,
        local_frequencies: Vec<streamir_lib::ir::LocalFreqRef>,
        windows: Vec<streamir_lib::ir::WindowReference>,
    ) -> String {
        assert!(local_frequencies.is_empty());
        assert!(windows.is_empty());
        let parameter = self.get_parameter_from_iterator(StreamReference::Out(sr));
        format!("{};", self.call_function(CloseFunction(sr), parameter))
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
        assert!(sr.iter().all(|sr| self.streams_with_iteration.contains(sr)));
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
