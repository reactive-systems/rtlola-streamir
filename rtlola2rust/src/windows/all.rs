use rtlola_streamir::{
    formatter::files::{FilesFormatter, Requirement},
    ir::{windows::WindowKind, WindowReference},
};
use tera::Context;

use crate::{
    constructs::{RequirementKey, WindowsKey},
    RustFormatter,
};

pub(crate) struct AllAggregationBuffer;

impl AllAggregationBuffer {
    pub(crate) fn ty(w: usize, f: &RustFormatter) -> String {
        f.add_requirement(Self);
        let w = WindowReference::All(w);
        let aggregation = f.window_aggregation(w);
        let WindowKind::All = &f.wref2window[&w].kind else {
            unreachable!("is all aggr")
        };
        format!("AllBuffer<{}>", aggregation)
    }

    pub(crate) fn constructor(w: usize, f: &RustFormatter, time: &str) -> String {
        let window = &f.wref2window[&WindowReference::All(w)];
        let WindowKind::All = &window.kind else {
            unreachable!("is all aggr")
        };
        format!("AllBuffer::new({time})",)
    }
}

impl Requirement<RustFormatter> for AllAggregationBuffer {
    fn key(&self) -> <RustFormatter as FilesFormatter>::Key {
        RequirementKey::Windows(WindowsKey::AllBuffer)
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter
            .tera
            .render("windows/all_buffer.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct ParameterizedAllBuffer;

impl ParameterizedAllBuffer {
    pub(crate) fn ty(w: usize, f: &RustFormatter) -> String {
        f.add_requirement(Self);
        let wref = WindowReference::All(w);
        let window = &f.wref2window[&wref];
        let WindowKind::All = &window.kind else {
            unreachable!("is all aggr")
        };
        let aggregation = f.window_aggregation(wref);
        let parameters = f.parameter_ty(window.target).unwrap();
        format!(
            "ParameterizedAllBuffer<{}, {}>",
            aggregation,
            f.rust_ty(parameters),
        )
    }

    pub(crate) fn constructor(w: usize, f: &RustFormatter) -> String {
        let window = &f.wref2window[&WindowReference::All(w)];
        let WindowKind::All = &window.kind else {
            unreachable!("is sliding window")
        };
        "ParameterizedAllBuffer::new()".into()
    }
}

impl Requirement<RustFormatter> for ParameterizedAllBuffer {
    fn key(&self) -> <RustFormatter as FilesFormatter>::Key {
        RequirementKey::Windows(WindowsKey::ParameterizedAllBuffer)
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AllAggregationBuffer);
        formatter.import("std::hash::Hash", self.file(formatter));
        formatter
            .tera
            .render("windows/parameterized_all_buffer.rs", &Context::new())
            .unwrap()
    }
}
