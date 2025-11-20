use rtlola_streamir::{
    formatter::files::{FilesFormatter, Requirement},
    ir::{
        windows::{WindowKind, WindowOperation},
        WindowReference,
    },
};
use tera::Context;

use crate::{
    constructs::{RequirementKey, RustType, WindowsKey},
    windows::aggregations::{
        ArgMinAggregation, AverageAggregation, ConjunctionAggregation, CountAggregation,
        DisjunctionAggregation, IntegralAggregation, MaxAggregation, MinAggregation,
        VarianceAggregation,
    },
    RustFormatter,
};

use super::aggregations::SumAggregation;

pub(crate) struct SlidingWindowBuffer;

impl RustFormatter {
    pub(crate) fn window_aggregation(&self, w: WindowReference) -> String {
        let window = &self.wref2window[&w];
        let param_ty = self.parameter_ty(window.target).unwrap_or(RustType::Unit);
        match &window.op {
            WindowOperation::Sum => SumAggregation::ty(self, window.ty.clone(), param_ty),
            WindowOperation::Average => AverageAggregation::ty(self, window.ty.clone(), param_ty),
            WindowOperation::Count => CountAggregation::ty(
                self,
                self.lola_stream_type(window.target).clone(),
                window.ty.clone(),
                param_ty,
            ),
            WindowOperation::Min => MinAggregation::ty(self, window.ty.clone(), param_ty),
            WindowOperation::Max => MaxAggregation::ty(self, window.ty.clone(), param_ty),
            WindowOperation::Conjunction => ConjunctionAggregation::ty(self, param_ty),
            WindowOperation::Disjunction => DisjunctionAggregation::ty(self, param_ty),
            WindowOperation::Integral => IntegralAggregation::ty(
                self,
                self.lola_stream_type(window.target).clone(),
                window.ty.clone(),
                param_ty,
            ),
            WindowOperation::Variance => VarianceAggregation::ty(self, window.ty.clone(), param_ty),
            WindowOperation::ArgMin => {
                ArgMinAggregation::ty(self, self.lola_stream_type(window.target).clone(), param_ty)
            }
            WindowOperation::ArgMax => todo!(),
            WindowOperation::Product
            | WindowOperation::Last
            | WindowOperation::Covariance
            | WindowOperation::StandardDeviation
            | WindowOperation::NthPercentile(_)
            | WindowOperation::TrueRatio
            | WindowOperation::ConditionalProbability
            | WindowOperation::ConditionalProbabilityWithPrior => {
                unimplemented!("unsupported window operation")
            }
        }
    }
}

impl SlidingWindowBuffer {
    pub(crate) fn ty(w: usize, f: &RustFormatter) -> String {
        f.add_requirement(Self);
        let w = WindowReference::Sliding(w);
        let aggregation = f.window_aggregation(w);
        let WindowKind::Sliding {
            duration: _,
            bucket_count,
            bucket_duration: _,
            wait,
        } = &f.wref2window[&w].kind
        else {
            unreachable!("is sliding window")
        };
        format!(
            "SlidingWindowBuffer<{}, {}, {}>",
            aggregation, bucket_count, wait
        )
    }

    pub(crate) fn constructor(w: usize, f: &RustFormatter, time: &str) -> String {
        let window = &f.wref2window[&WindowReference::Sliding(w)];
        let WindowKind::Sliding {
            duration: _,
            bucket_count: _,
            bucket_duration,
            wait: _,
        } = &window.kind
        else {
            unreachable!("is sliding window")
        };
        format!(
            "SlidingWindowBuffer::new({time}, {})",
            f.format_duration(*bucket_duration)
        )
    }
}

impl Requirement<RustFormatter> for SlidingWindowBuffer {
    fn key(&self) -> <RustFormatter as FilesFormatter>::Key {
        RequirementKey::Windows(WindowsKey::SlidingBuffer)
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter
            .tera
            .render("windows/sliding_buffer.rs", &Context::new())
            .unwrap()
    }
}

pub(crate) struct ParameterizedSlidingWindowBuffer;

impl ParameterizedSlidingWindowBuffer {
    pub(crate) fn ty(w: usize, f: &RustFormatter) -> String {
        f.add_requirement(Self);
        let wref = WindowReference::Sliding(w);
        let window = &f.wref2window[&wref];
        let WindowKind::Sliding {
            duration: _,
            bucket_count,
            bucket_duration: _,
            wait,
        } = &window.kind
        else {
            unreachable!("is sliding window")
        };
        let aggregation = f.window_aggregation(wref);
        let parameters = f.parameter_ty(window.target).unwrap();
        format!(
            "ParameterizedSlidingWindowBuffer<{}, {}, {}, {}>",
            aggregation,
            f.rust_ty(parameters),
            bucket_count,
            wait
        )
    }

    pub(crate) fn constructor(w: usize, f: &RustFormatter) -> String {
        let window = &f.wref2window[&WindowReference::Sliding(w)];
        let WindowKind::Sliding {
            duration: _,
            bucket_count: _,
            bucket_duration,
            wait: _,
        } = &window.kind
        else {
            unreachable!("is sliding window")
        };
        format!(
            "ParameterizedSlidingWindowBuffer::new({})",
            f.format_duration(*bucket_duration)
        )
    }
}

impl Requirement<RustFormatter> for ParameterizedSlidingWindowBuffer {
    fn key(&self) -> <RustFormatter as FilesFormatter>::Key {
        RequirementKey::Windows(WindowsKey::ParameterizedSlidingBuffer)
    }

    fn file(&self, formatter: &RustFormatter) -> std::path::PathBuf {
        formatter.windows_file()
    }

    fn format(self, formatter: &RustFormatter) -> String {
        formatter.add_requirement(SlidingWindowBuffer);
        formatter.import("std::hash::Hash", self.file(formatter));
        formatter
            .tera
            .render("windows/parameterized_sliding_buffer.rs", &Context::new())
            .unwrap()
    }
}
