#[derive(Debug, Clone)]
struct ConjunctionAggregation<ParameterTy>(PhantomData<ParameterTy>);
impl<ParameterTy: Copy> WindowAggregation for ConjunctionAggregation<ParameterTy> {
    type BucketType = bool;
    type ResultType = bool;
    type ValueType = bool;
    type ParameterType = ParameterTy;

    fn aggregate(current: Self::BucketType, value: Self::BucketType) -> Self::BucketType {
        current && value
    }

    fn map(value: Self::ValueType, time: core::time::Duration) -> Self::BucketType {
        value
    }

    fn lower(value: Self::BucketType) -> Self::ResultType {
        value
    }

    fn initial_value(_time: core::time::Duration) -> Self::BucketType {
        true
    }
}
