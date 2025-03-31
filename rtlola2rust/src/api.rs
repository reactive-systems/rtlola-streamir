use streamir_lib::ir::Stmt;

use crate::{
    constructs::{FunctionDefinition, FunctionVisibility, RequirementKey},
    io::{ExternalEventStruct, InternalEventFromExternal, VerdictStruct},
    memory::StreamMemoryConstructor,
    CycleFunction, MonitorStruct, RustFormatter, RustType, StreamMemoryStruct, StructDefinition,
};

pub(crate) fn verdicts_result_ty(f: &RustFormatter) -> RustType {
    RustType::Other(format!("Vec<{}>", VerdictStruct.struct_name(f))).result()
}

pub(crate) struct AcceptEventFunction(pub Stmt);

impl FunctionDefinition for AcceptEventFunction {
    fn name(&self, _f: &crate::RustFormatter) -> String {
        "accept_event".into()
    }

    fn method_of(&self, f: &crate::RustFormatter) -> Option<String> {
        Some(MonitorStruct.struct_name(f))
    }

    fn body(self, f: &crate::RustFormatter) -> String {
        f.call_self_function::<_, String>(CloseMonitorFunction, &[]);
        [
            &format!(
                "let event = {};",
                f.call_function(
                    InternalEventFromExternal,
                    &[f.time_argument_name(), ExternalEventStruct.argument_name(f),]
                )
            ),
            "let mut verdicts = Vec::new();",
            &format!(
                "verdicts.push({}?);",
                f.call_self_function(CycleFunction(self.0), &["event"])
            ),
            "Ok(verdicts)",
        ]
        .join("\n")
    }

    fn arguments(&self, f: &crate::RustFormatter) -> Vec<(String, crate::RustType)> {
        f.require_struct(ExternalEventStruct);
        vec![
            ExternalEventStruct.as_argument(f),
            f.time_argument(self.file(f)),
        ]
    }

    fn returns(&self, _f: &crate::RustFormatter) -> Option<RustType> {
        Some(verdicts_result_ty(_f))
    }

    fn key(&self) -> crate::constructs::RequirementKey {
        RequirementKey::AcceptEventFunction
    }

    fn mut_self(&self) -> bool {
        true
    }

    fn visibility(&self) -> FunctionVisibility {
        FunctionVisibility::Public
    }

    fn file(&self, _f: &RustFormatter) -> std::path::PathBuf {
        _f.main_file()
    }
}

pub(crate) struct MonitorConstructor;

impl FunctionDefinition for MonitorConstructor {
    fn name(&self, _f: &RustFormatter) -> String {
        "new".into()
    }

    fn body(self, f: &RustFormatter) -> String {
        format!(
            "Self {{
	{}: {},
	{}: {}
	}}",
            StreamMemoryStruct.argument_name(f),
            f.call_function(StreamMemoryConstructor, &[f.start_time_argument_name()]),
            f.time_argument_name(),
            f.start_time_argument_name()
        )
    }

    fn arguments(&self, f: &RustFormatter) -> Vec<(String, RustType)> {
        f.import("std::time::Duration", self.file(f));
        vec![f.start_time_argument(self.file(f))]
    }

    fn self_argument(&self, _f: &RustFormatter) -> bool {
        false
    }

    fn returns(&self, _f: &RustFormatter) -> Option<RustType> {
        Some(RustType::SelfTy)
    }

    fn key(&self) -> RequirementKey {
        RequirementKey::MonitorConstructor
    }

    fn method_of(&self, f: &RustFormatter) -> Option<String> {
        Some(MonitorStruct.struct_name(f))
    }

    fn visibility(&self) -> FunctionVisibility {
        FunctionVisibility::Public
    }

    fn file(&self, _f: &RustFormatter) -> std::path::PathBuf {
        _f.main_file()
    }
}

struct CloseMonitorFunction;

impl FunctionDefinition for CloseMonitorFunction {
    fn key(&self) -> RequirementKey {
        RequirementKey::CloseMonitor
    }

    fn name(&self, _f: &RustFormatter) -> String {
        "close".into()
    }

    fn arguments(&self, f: &RustFormatter) -> Vec<(String, RustType)> {
        vec![f.time_argument(f.main_file())]
    }

    fn method_of(&self, _f: &RustFormatter) -> Option<String> {
        Some(_f.monitor_struct_name())
    }

    fn returns(&self, _f: &RustFormatter) -> Option<RustType> {
        Some(verdicts_result_ty(_f))
    }

    fn body(self, _f: &RustFormatter) -> String {
        "let mut verdicts = Vec::new();
        // while let Some(timed_event) = self.queue.next(time, true) {
        //     let verdict = self.cycle(timed_event)?;
        //     verdicts.push(verdict)
        // }
        return Ok(verdicts);"
            .into()
    }

    fn visibility(&self) -> FunctionVisibility {
        FunctionVisibility::Public
    }

    fn file(&self, _f: &RustFormatter) -> std::path::PathBuf {
        _f.main_file()
    }
}
