#[derive(Debug, Clone)]
struct ArgMinAggregation<BucketType, ParamTy>(PhantomData<BucketType>, PhantomData<ParamTy>);
impl<Value: Copy + Debug + PartialOrd, ParamTy: Copy + PartialOrd> WindowAggregation
    for ArgMinAggregation<Value, ParamTy>
{
    type BucketType = Option<(Value, Self::ParameterType)>;
    type ResultType = Option<Self::ParameterType>;
    type ValueType = Value;
    type ParameterType = ParamTy;

    fn aggregate(value1: Self::BucketType, value2: Self::BucketType) -> Self::BucketType {
        match (value1, value2) {
            (None, v) | (v, None) => v,
            // Of equal values, the instance with the smaller parameters is returned.
            (Some(v1), Some(v2)) if v2.0 < v1.0 || (v2.0 == v1.0 && v2.1 < v1.1) => Some(v2),
            (Some(v1), Some(_)) => Some(v1),
        }
    }

    fn map_instance(
        value: Self::ValueType,
        instance: &Self::ParameterType,
        _time: core::time::Duration,
    ) -> Self::BucketType {
        Some((value, instance.clone()))
    }

    fn map(_value: Self::ValueType, _time: core::time::Duration) -> Self::BucketType {
        unreachable!()
    }

    fn lower(value: Self::BucketType) -> Self::ResultType {
        value.map(|l| l.1)
    }

    fn initial_value(_time: core::time::Duration) -> Self::BucketType {
        None
    }
}
