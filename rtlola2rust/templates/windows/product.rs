#[derive(Debug, Clone)]
struct ProductAggregation<BucketType, ParamType>(PhantomData<BucketType>, PhantomData<ParamType>);
impl<Value: Copy + Debug + Add<Output = Value> + From<u8>, ParamTy: Copy> WindowAggregation
    for ProductAggregation<Value, ParamType>
{
    type BucketType = Value;
    type ResultType = Value;
    type ValueType = Value;
    type ParameterType = ParamTy;

    fn aggregate(buffer1: Self::BucketType, buffer2: Self::BucketType) -> Self::BucketType {
        buffer1 * buffer2
    }

    fn map(value: Self::ValueType, _time: core::time::Duration) -> Self::BucketType {
        value
    }

    fn lower(buffer: Self::BucketType) -> Self::ResultType {
        buffer
    }

    fn initial_value(_time: core::time::Duration) -> Self::BucketType {
        1.into()
    }
}
