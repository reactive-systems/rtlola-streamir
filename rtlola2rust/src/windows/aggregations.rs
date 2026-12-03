use rtlola_streamir::{
    formatter::{
        files::{FilesFormatter, Requirement},
        types::TypeFormatter,
    },
    ir::{windows::WindowOperation, Type},
};
use tera::Context;

use crate::{
    constructs::{RequirementKey, RustType, WindowsKey},
    RustFormatter,
};

use super::AggregationTrait;

pub(crate) struct SumAggregation;

impl SumAggregation {
    pub(crate) fn ty(f: &RustFormatter, ty: Type, param_ty: RustType) -> String {
        f.add_requirement(Self);
        format!(
            "SumAggregation<{}, {}>",
            f.ty(ty.inner_ty().clone()),
            f.rust_ty(param_ty)
        )
    }
}

impl Requirement<RustFormatter> for SumAggregation {
    fn key(&self) -> RequirementKey {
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
    pub(crate) fn ty(f: &RustFormatter, ty: Type, param_ty: RustType) -> String {
        f.add_requirement(Self);
        let Type::Option(inner) = ty else {
            unreachable!("ensured by type checker")
        };
        format!("AvgAggregation<{}, {}>", f.ty(*inner), f.rust_ty(param_ty))
    }
}

impl Requirement<RustFormatter> for AverageAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Average))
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

pub(crate) struct CountAggregation;

impl CountAggregation {
    pub(crate) fn ty(f: &RustFormatter, target_ty: Type, ty: Type, param_ty: RustType) -> String {
        f.add_requirement(Self);
        format!(
            "CountAggregation<{}, {}, {}>",
            f.ty(target_ty),
            f.ty(ty.inner_ty().clone()),
            f.rust_ty(param_ty)
        )
    }
}

impl Requirement<RustFormatter> for CountAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Count))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter
            .tera
            .render("windows/count.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct MinAggregation;

impl MinAggregation {
    pub(crate) fn ty(f: &RustFormatter, ty: Type, param_ty: RustType) -> String {
        f.add_requirement(Self);
        let Type::Option(inner) = ty else {
            unreachable!("ensured by type checker")
        };
        format!("MinAggregation<{}, {}>", f.ty(*inner), f.rust_ty(param_ty))
    }
}

impl Requirement<RustFormatter> for MinAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Min))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter
            .tera
            .render("windows/min.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct MaxAggregation;

impl MaxAggregation {
    pub(crate) fn ty(f: &RustFormatter, ty: Type, param_ty: RustType) -> String {
        f.add_requirement(Self);
        let Type::Option(inner) = ty else {
            unreachable!("ensured by type checker")
        };
        format!("MaxAggregation<{}, {}>", f.ty(*inner), f.rust_ty(param_ty))
    }
}

impl Requirement<RustFormatter> for MaxAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Max))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter
            .tera
            .render("windows/max.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct ConjunctionAggregation;

impl ConjunctionAggregation {
    pub(crate) fn ty(f: &RustFormatter, param_ty: RustType) -> String {
        f.add_requirement(Self);
        format!("ConjunctionAggregation<{}>", f.rust_ty(param_ty))
    }
}

impl Requirement<RustFormatter> for ConjunctionAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Conjunction))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter
            .tera
            .render("windows/conjunction.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct DisjunctionAggregation;

impl DisjunctionAggregation {
    pub(crate) fn ty(f: &RustFormatter, param_ty: RustType) -> String {
        f.add_requirement(Self);
        format!("DisjunctionAggregation<{}>", f.rust_ty(param_ty))
    }
}

impl Requirement<RustFormatter> for DisjunctionAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Disjunction))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter
            .tera
            .render("windows/disjunction.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct VarianceAggregation;

impl VarianceAggregation {
    pub(crate) fn ty(f: &RustFormatter, ty: Type, param_ty: RustType) -> String {
        f.add_requirement(Self);
        let Type::Option(inner) = ty else {
            unreachable!("ensured by type checker")
        };
        format!(
            "VarianceAggregation<{}, {}>",
            f.ty(*inner),
            f.rust_ty(param_ty)
        )
    }
}

impl Requirement<RustFormatter> for VarianceAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Variance))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter.import("std::ops::Div", self.file(formatter));
        formatter
            .tera
            .render("windows/variance.rs", &Context::new())
            .unwrap()
    }
}

/// Argmin (or argmax if `max`), returning the instance for instance aggregations and the time of the
/// value in seconds for all other windows (if `time`).
pub(crate) struct ArgAggregation {
    pub(crate) max: bool,
    pub(crate) time: bool,
}

impl ArgAggregation {
    pub(crate) fn ty(self, f: &RustFormatter, target_type: Type, param_ty: RustType) -> String {
        let name = self.name();
        f.add_requirement(self);
        format!("{name}<{}, {}>", f.ty(target_type), f.rust_ty(param_ty))
    }

    fn name(&self) -> &'static str {
        match (self.max, self.time) {
            (false, false) => "ArgMinAggregation",
            (true, false) => "ArgMaxAggregation",
            (false, true) => "ArgMinTimeAggregation",
            (true, true) => "ArgMaxTimeAggregation",
        }
    }
}

impl Requirement<RustFormatter> for ArgAggregation {
    fn key(&self) -> <RustFormatter as FilesFormatter>::Key {
        let op = if self.max {
            WindowOperation::ArgMax
        } else {
            WindowOperation::ArgMin
        };
        if self.time {
            RequirementKey::Windows(WindowsKey::TimeAggregation(op))
        } else {
            RequirementKey::Windows(WindowsKey::Aggregation(op))
        }
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        let template = match (self.max, self.time) {
            (false, false) => "windows/argmin.rs",
            (true, false) => "windows/argmax.rs",
            (false, true) => "windows/argmin_time.rs",
            (true, true) => "windows/argmax_time.rs",
        };
        formatter.tera.render(template, &Context::new()).unwrap()
    }
}

pub(crate) struct IntegralAggregation;

impl IntegralAggregation {
    pub(crate) fn ty(f: &RustFormatter, target_type: Type, ty: Type, param_ty: RustType) -> String {
        f.add_requirement(Self);
        format!(
            "IntegralAggregation<{}, {}, {}>",
            f.ty(target_type),
            f.ty(ty.inner_ty().clone()),
            f.rust_ty(param_ty)
        )
    }
}

impl Requirement<RustFormatter> for IntegralAggregation {
    fn key(&self) -> RequirementKey {
        RequirementKey::Windows(WindowsKey::Aggregation(WindowOperation::Integral))
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(AggregationTrait);
        formatter.import("std::ops::Mul", self.file(formatter));
        formatter.import("std::ops::Div", self.file(formatter));
        formatter
            .tera
            .render("windows/integral.rs", &Context::new())
            .unwrap()
    }
}
