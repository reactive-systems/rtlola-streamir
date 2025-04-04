use streamir_lib::{
    formatter::files::{FilesFormatter, Requirement},
    ir::{
        windows::{WindowKind, WindowOperation},
        WindowReference,
    },
};
use tera::Context;

use crate::{
    constructs::{RequirementKey, WindowsKey},
    windows::aggregations::{AverageAggregation, CountAggregation, MaxAggregation, MinAggregation},
    RustFormatter,
};

use super::aggregations::SumAggregation;

pub(super) struct SlidingWindowBuffer;

impl SlidingWindowBuffer {
    pub(crate) fn ty(w: usize, f: &RustFormatter) -> String {
        f.add_requirement(Self);
        let window = &f.wref2window[&WindowReference::Sliding(w)];
        let aggregation = match &window.op {
            WindowOperation::Sum => SumAggregation::ty(f, window.ty.clone()),
            WindowOperation::Average => AverageAggregation::ty(f, window.ty.clone()),
            WindowOperation::Count => CountAggregation::ty(
                f,
                f.lola_stream_type(window.target).clone(),
                window.ty.clone(),
            ),
            WindowOperation::Min => MinAggregation::ty(f, window.ty.clone()),
            WindowOperation::Max => MaxAggregation::ty(f, window.ty.clone()),
            WindowOperation::Conjunction => todo!(),
            WindowOperation::Disjunction => todo!(),
            WindowOperation::Integral => todo!(),
            WindowOperation::Product => todo!(),
            WindowOperation::Last => todo!(),
            WindowOperation::Variance => todo!(),
            WindowOperation::Covariance => todo!(),
            WindowOperation::StandardDeviation => todo!(),
            WindowOperation::NthPercentile(_) => todo!(),
        };
        let WindowKind::Sliding {
            duration: _,
            bucket_count,
            bucket_duration: _,
            wait,
        } = &window.kind
        else {
            unreachable!("is sliding window")
        };
        format!(
            "SlidingWindowBuffer<{}, {}, {}>",
            aggregation, bucket_count, wait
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
            "SlidingWindowBuffer::new({}, {})",
            f.start_time_argument_name(),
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
