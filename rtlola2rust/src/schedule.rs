use std::time::Duration;

use streamir_lib::{
    formatter::files::Requirement,
    ir::{Guard, LocalFreq},
};

use crate::constructs::EnumDefinition;

struct DeadlineEnum(Vec<Duration>, Vec<Duration>);

impl EnumDefinition for DeadlineEnum {
    fn key(&self) -> crate::constructs::RequirementKey {
        crate::constructs::RequirementKey::DeadlineEnum
    }

    fn file(&self, _f: &crate::RustFormatter) -> std::path::PathBuf {
        _f.main_file()
    }

    fn enum_name(&self, _f: &crate::RustFormatter) -> String {
        _f.deadline_enum_name()
    }

    fn variants(&self, f: &crate::RustFormatter) -> Vec<String> {
        self.0
            .iter()
            .map(|d| format!("Static{}", f.format_duration_name(*d)))
            .chain(self.1.iter().map(|d| {
                format!(
                    "Dynamic{}(Vec<StreamReference>)",
                    f.format_duration_name(*d)
                )
            }))
            .collect()
    }
}
