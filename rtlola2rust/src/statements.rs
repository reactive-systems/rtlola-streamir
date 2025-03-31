use eval::EvalStatement;
use input::InputStatement;
use itertools::Itertools;
use streamir_lib::{
    formatter::{
        guards::GuardFormatter,
        names::GetStreamName,
        statements::{DefaultStmtFormatter, StmtFormatter},
    },
    ir::{
        expressions::Expr, Guard, InputReference, LocalFreqRef, OutputReference, Stmt,
        StreamReference, WindowReference,
    },
};

use crate::{
    constructs::{FunctionDefinition, RequirementKey, RustType, StructDefinition},
    io::{ExternalEventStruct, InternalEventStruct, VerdictConstructor, VerdictStruct},
    RustFormatter, StreamMemoryStruct,
};

mod eval;
mod input;

impl DefaultStmtFormatter for RustFormatter {
    fn shift(&self, sr: StreamReference) -> String {
        let instance = self
            .stream_parameter(sr)
            .iter()
            .enumerate()
            .map(|(p, _)| self.cycle_parameter_name(p)) // the trailing comma is for a single parameter to still be a tuple
            .collect::<Vec<_>>();
        let instance = instance.iter().map(|s| s.as_str()).collect::<Vec<_>>();
        let buffer = self.get_stream_buffer_mut(sr, instance.as_slice());
        format!("{buffer}.shift();")
    }

    fn input(&self, sr: InputReference) -> String {
        let input = InputStatement(sr);
        let name = self.stream_name(StreamReference::In(sr));
        let new_value = format!(
            "{}.{name}.expect(\"Checked the existence with the guard\")",
            InternalEventStruct.argument_name(self)
        );
        format!("{}?;", self.call_self_function(input, &[new_value]))
    }

    fn spawn(
        &self,
        sr: OutputReference,
        with: Option<Vec<Expr>>,
        _local_frequencies: Vec<LocalFreqRef>,
        _windows: Vec<WindowReference>,
    ) -> String {
        if let Some(_with) = with {
            todo!()
        } else {
            format!(
                "self.{}.{}.spawn()?;",
                StreamMemoryStruct.argument_name(self),
                self.output_name(sr)
            )
        }
    }

    fn eval(&self, sr: OutputReference, with: Expr) -> String {
        let eval = EvalStatement { sr, expr: with };
        let instance = self
            .stream_parameter(StreamReference::Out(sr))
            .iter()
            .enumerate()
            .map(|(p, _)| self.cycle_parameter_name(p)) // the trailing comma is for a single parameter to still be a tuple
            .collect::<Vec<_>>();
        format!("{}?;", self.call_self_function(eval, &instance))
    }

    fn close(
        &self,
        sr: OutputReference,
        _local_frequencies: Vec<LocalFreqRef>,
        _windows: Vec<WindowReference>,
    ) -> String {
        if !self.stream_parameter(StreamReference::Out(sr)).is_empty() {
            todo!()
        } else {
            format!(
                "self.{}.{}.close()?;",
                StreamMemoryStruct.argument_name(self),
                self.output_name(sr)
            )
        }
    }

    fn r#if(&self, guard: Guard, cons: Stmt, alt: Option<Stmt>) -> String {
        let cond = self.guard(guard);
        let cons = self.stmt(cons);
        if let Some(alt) = alt {
            let alt = self.stmt(alt);
            format!("if {cond} {{\n{cons}\n}} else {{\n{alt}\n}}")
        } else {
            format!("if {cond} {{\n{cons}\n}}")
        }
    }

    fn iterate(&self, sr: Vec<OutputReference>, inner: Stmt) -> String {
        let sr = StreamReference::Out(sr[0]);
        let parameter_names = self
            .stream_parameter(sr)
            .iter()
            .enumerate()
            // we purposely don't use the actual name of the parameter because it is hard to keep track of the stream in inner statements
            .map(|(p, _)| self.cycle_parameter_name(p).to_string())
            .join(",");
        let stream_name = self.stream_name(sr);
        format!(
            "for ({parameter_names}) in {stream_name}.alive_instances() {{\n{}\n}}",
            self.stmt(inner)
        )
    }

    fn assign(
        &self,
        _sr: Vec<OutputReference>,
        _parameter_expr: Vec<Expr>,
        _inner: Stmt,
    ) -> String {
        todo!()
    }
}

pub(crate) struct CycleFunction(pub Stmt);

impl FunctionDefinition for CycleFunction {
    fn name(&self, f: &RustFormatter) -> String {
        f.cycle_function_name()
    }

    fn body(self, f: &RustFormatter) -> String {
        [
            format!(
                "self.{} = {}.{};",
                f.time_argument_name(),
                InternalEventStruct.argument_name(f),
                f.time_argument_name()
            ),
            f.stmt(self.0),
            f.call_function(VerdictConstructor, &["self"]),
        ]
        .join("\n")
    }

    fn arguments(&self, f: &RustFormatter) -> Vec<(String, RustType)> {
        f.require_struct(InternalEventStruct);
        vec![InternalEventStruct.as_argument(f)]
    }

    fn key(&self) -> crate::constructs::RequirementKey {
        RequirementKey::Cycle
    }

    fn method_of(&self, f: &RustFormatter) -> Option<String> {
        Some(f.monitor_struct_name())
    }

    fn returns(&self, f: &RustFormatter) -> Option<RustType> {
        f.require_struct(VerdictStruct);
        Some(VerdictStruct.as_ty(f).result())
    }

    fn mut_self(&self) -> bool {
        true
    }

    fn file(&self, _f: &RustFormatter) -> std::path::PathBuf {
        _f.main_file()
    }
}
