#[derive(Debug, Clone)]
struct ArgMinTimeAggregation<BucketType, ParamTy>(PhantomData<BucketType>, PhantomData<ParamTy>);
impl<Value: Copy + Debug + PartialOrd, ParamTy: Copy> WindowAggregation
    for ArgMinTimeAggregation<Value, ParamTy>
{
    type BucketType = Option<(Value, core::time::Duration)>;
    type ResultType = Option<f64>;
    type ValueType = Value;
    type ParameterType = ParamTy;

    fn aggregate(value1: Self::BucketType, value2: Self::BucketType) -> Self::BucketType {
        match (value1, value2) {
            (None, v) | (v, None) => v,
            // of equal values, the earlier one is kept
            (Some(v1), Some(v2)) if v2.0 < v1.0 || (v2.0 == v1.0 && v2.1 < v1.1) => Some(v2),
            (Some(v1), Some(_)) => Some(v1),
        }
    }

    fn map(value: Self::ValueType, time: core::time::Duration) -> Self::BucketType {
        Some((value, time))
    }

    fn lower(value: Self::BucketType) -> Self::ResultType {
        value.map(|(_, time)| time.as_secs_f64())
    }

    fn initial_value(_time: core::time::Duration) -> Self::BucketType {
        None
    }
}
