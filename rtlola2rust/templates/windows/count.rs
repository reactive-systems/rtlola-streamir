#[derive(Debug, Clone)]
struct CountAggregation<T, U, P>(PhantomData<T>, PhantomData<U>, PhantomData<P>);

impl<Value: Copy, Result: From<u8> + Add<Output = Result> + Copy, Param: Copy> WindowAggregation
    for CountAggregation<Value, Result, Param>
{
    type BucketType = Result;
    type ResultType = Result;
    type ValueType = Value;
    type ParameterType = Param;

    fn aggregate(count0: Self::BucketType, count1: Self::BucketType) -> Self::BucketType {
        count0 + count1
    }

    fn map(_: Self::ValueType, _time: core::time::Duration) -> Self::BucketType {
        1.into()
    }

    fn lower(bucket: Self::BucketType) -> Self::ResultType {
        bucket
    }

    fn initial_value(_time: core::time::Duration) -> Self::BucketType {
        0.into()
    }
}
