use std::time::Duration;

use super::{StreamReference, Type, WindowReference};

#[derive(Debug, Clone)]
pub struct Window {
    pub(crate) wref: WindowReference,
    pub(crate) op: WindowOperation,
    pub(crate) target: StreamReference,
    pub(crate) caller: StreamReference,
    pub(crate) kind: WindowKind,
    pub(crate) ty: Type,
}

#[derive(Debug, Clone)]
pub enum WindowOperation {
    Sum,
    Average,
    Conjunction,
    Disjunction,
    Min,
    Max,
    Integral,
    Count,
    Product,
    Last,
    Variance,
    Covariance,
    StandardDeviation,
    NthPercentile(u8),
}

#[derive(Debug, Clone)]
pub enum WindowKind {
    Sliding {
        duration: Duration,
        bucket_count: usize,
        wait: bool,
    },
    Discrete {
        num_values: usize,
        wait: bool,
    },
    Instances {
        selection: InstanceSelection,
    },
}

#[derive(Debug, Clone)]
pub enum InstanceSelection {
    All,
    Fresh,
    FilteredAll,
    FilteredFresh,
}
