use streamir_lib::ir::StreamReference;

use crate::constructs::{RequirementKey, RustType, StructDefinition};

pub(crate) struct EventStruct;

impl StructDefinition for EventStruct {
    fn key(&self) -> crate::constructs::RequirementKey {
        RequirementKey::EventStruct
    }

    fn struct_name(&self, f: &crate::RustFormatter) -> String {
        f.event_ty_name()
    }

    fn fields(&self, f: &crate::RustFormatter) -> Vec<(String, crate::constructs::RustType)> {
        f.sr2name
            .iter()
            .filter(|(sr, _)| matches!(sr, StreamReference::In(_)))
            .map(|(sr, name)| (name.clone(), RustType::from(f.sr2ty[sr].clone()).optional()))
            .collect()
    }
}

pub(crate) struct VerdictStruct;

impl StructDefinition for VerdictStruct {
    fn key(&self) -> RequirementKey {
        RequirementKey::VerdictStruct
    }

    fn struct_name(&self, _f: &crate::RustFormatter) -> String {
        "Verdict".into()
    }

    fn fields(&self, f: &crate::RustFormatter) -> Vec<(String, RustType)> {
        f.sr2name
            .iter()
            .filter(|(sr, _)| matches!(sr, StreamReference::Out(_)))
            // TODO: parameterized streams
            .map(|(sr, name)| (name.clone(), RustType::from(f.sr2ty[sr].clone()).optional()))
            .collect()
    }
}
