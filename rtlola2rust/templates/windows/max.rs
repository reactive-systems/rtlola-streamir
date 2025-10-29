#[derive(Debug, Clone)]
struct MaxAggregation<BucketType, ParamTy>(PhantomData<BucketType>, PhantomData<ParamTy>);
impl<Value: Copy + Debug + PartialOrd, ParamTy: Copy> WindowAggregation
    for MaxAggregation<Value, ParamTy>
{
    type BucketType = Option<Value>;
    type ResultType = Option<Value>;
    type ValueType = Value;
    type ParameterType = ParamTy;

    fn aggregate(value1: Self::BucketType, value2: Self::BucketType) -> Self::BucketType {
        match (value1, value2) {
            (None, v) | (v, None) => v,
            (Some(v1), Some(v2)) if v1 < v2 => Some(v2),
            (Some(v1), Some(v2)) => Some(v1),
        }
    }

    fn map(value: Self::ValueType, _time: core::time::Duration) -> Self::BucketType {
        Some(value)
    }

    fn lower(value: Self::BucketType) -> Self::ResultType {
        value
    }

    fn initial_value(_time: core::time::Duration) -> Self::BucketType {
        None
    }
}
