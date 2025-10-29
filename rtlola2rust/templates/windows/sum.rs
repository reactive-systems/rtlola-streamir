#[derive(Debug, Clone)]
struct SumAggregation<BucketType, ParameterTy>(PhantomData<BucketType>, PhantomData<ParameterTy>);
impl<Value: Copy + Debug + Add<Output = Value> + From<u8>, ParameterTy: Copy> WindowAggregation
    for SumAggregation<Value, ParameterTy>
{
    type BucketType = Value;
    type ResultType = Value;
    type ValueType = Value;
    type ParameterType = ParameterTy;

    fn aggregate(buffer1: Self::BucketType, buffer2: Self::BucketType) -> Self::BucketType {
        buffer1 + buffer2
    }

    fn map(value: Self::ValueType, _time: core::time::Duration) -> Self::BucketType {
        value
    }

    fn lower(buffer: Self::BucketType) -> Self::ResultType {
        buffer
    }

    fn initial_value(_time: core::time::Duration) -> Self::BucketType {
        0.into()
    }
}
