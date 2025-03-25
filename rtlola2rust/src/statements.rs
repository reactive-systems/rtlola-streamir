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
    event::{EventStruct, VerdictStruct},
    RustFormatter,
};

impl DefaultStmtFormatter for RustFormatter {
    fn shift(&self, sr: StreamReference) -> String {
        format!("shift{sr:?}")
    }

    fn input(&self, sr: InputReference) -> String {
        format!("input{sr:?}")
    }

    fn spawn(
        &self,
        sr: OutputReference,
        _with: Option<Vec<Expr>>,
        _local_frequencies: Vec<LocalFreqRef>,
        _windows: Vec<WindowReference>,
    ) -> String {
        format!("spawn{sr:?}")
    }

    fn eval(&self, sr: OutputReference, _with: Expr) -> String {
        format!("eval{sr:?}")
    }

    fn close(
        &self,
        sr: OutputReference,
        _local_frequencies: Vec<LocalFreqRef>,
        _windows: Vec<WindowReference>,
    ) -> String {
        format!("close{sr:?}")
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
        let parameters = &self.sr2parameters[&sr];
        let parameter_names = parameters
            .iter()
            .enumerate()
            // we purposely don't use the actual name of the parameter because it is hard to keep track of the stream in inner statements
            .map(|(p, _)| format!("{},", self.cycle_parameter_name(p))) // the trailing comma is for a single parameter to still be a tuple
            .collect::<String>();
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
        f.stmt(self.0)
    }

    fn arguments(&self, f: &RustFormatter) -> Vec<(String, RustType)> {
        f.require_struct(f.main_file(), EventStruct);
        vec![EventStruct.as_argument(f)]
    }

    fn key(&self) -> crate::constructs::RequirementKey {
        RequirementKey::Cycle
    }

    fn method_of(&self, f: &RustFormatter) -> Option<String> {
        Some(f.monitor_struct_name())
    }

    fn returns(&self, f: &RustFormatter) -> Option<RustType> {
        f.require_struct(f.main_file(), VerdictStruct);
        Some(VerdictStruct.as_ty(f))
    }

    fn mut_self(&self) -> bool {
        true
    }
}
