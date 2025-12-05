#[derive(Debug, Clone)]
struct AllBuffer<AggregationFunction: WindowAggregation> {
    bucket: AggregationFunction::BucketType,
    _phantom: PhantomData<AggregationFunction>,
}

impl<AggregationFunction: WindowAggregation> AllBuffer<AggregationFunction> {
    fn new(start_time: core::time::Duration) -> Self {
        let bucket = AggregationFunction::initial_value(start_time);

        AllBuffer {
            bucket,
            _phantom: PhantomData,
        }
    }

    fn accept_value(
        &mut self,
        time: core::time::Duration,
        new_value: AggregationFunction::ValueType,
    ) {
        let new_value = AggregationFunction::map(new_value, time);
        self.bucket = AggregationFunction::aggregate(self.bucket, new_value)
    }

    fn get_value(&mut self, time: core::time::Duration) -> AggregationFunction::ResultType {
        AggregationFunction::lower(self.bucket)
    }
}
