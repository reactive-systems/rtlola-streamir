use streamir_lib::{
    formatter::{
        files::{FilesFormatter, Requirement},
        types::TypeFormatter,
    },
    ir::{windows::WindowOperation, Type},
};
use tera::Context;

use crate::{
    constructs::{RequirementKey, WindowsKey},
    RustFormatter,
};

use super::AggregationTrait;

pub(crate) struct SumAggregation;

impl SumAggregation {
    pub(crate) fn ty(f: &RustFormatter, ty: Type) -> String {
        f.add_requirement(Self);
        format!("SumAggregation<{}>", f.ty(ty))
    }
}

impl Requirement<RustFormatter> for SumAggregation {
    fn key(&self) -> <RustFormatter as streamir_lib::formatter::files::FilesFormatter>::Key {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Sum))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter
            .tera
            .render("windows/sum.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct AverageAggregation;

impl AverageAggregation {
    pub(crate) fn ty(f: &RustFormatter, ty: Type) -> String {
        f.add_requirement(Self);
        let Type::Option(inner) = ty else {
            unreachable!("ensured by type checker")
        };
        format!("AvgAggregation<{}>", f.ty(*inner))
    }
}

impl Requirement<RustFormatter> for AverageAggregation {
    fn key(&self) -> <RustFormatter as streamir_lib::formatter::files::FilesFormatter>::Key {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Sum))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.import("std::ops::Div", self.file(formatter));
        formatter.add_requirement(AggregationTrait);
        formatter
            .tera
            .render("windows/average.rs", &Context::new())
            .unwrap()
    }
}
