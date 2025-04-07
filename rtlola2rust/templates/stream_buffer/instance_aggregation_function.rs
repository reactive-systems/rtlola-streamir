impl<Parameter: Eq + Hash + Clone, StreamType: Clone, const STREAM_SIZE: usize>
    InstanceStreamBuffer<Parameter, StreamType, STREAM_SIZE>
{
    pub(crate) fn aggregate_instances<Aggregation: WindowAggregation>(
        &self,
        fresh: bool,
    ) -> Aggregation::ResultType
    where
        StreamType: Into<Aggregation::ValueType>,
    {
        Aggregation::lower(
            self.stream_buffer
                .values()
                .filter(|buffer| !fresh || buffer.is_fresh())
                .fold(
                    Aggregation::initial_value(Duration::new(0, 0)),
                    |a, buffer| {
                        Aggregation::aggregate(
                            a,
                            Aggregation::map(
                                buffer.get(0).unwrap().unwrap().clone().into(),
                                Duration::new(0, 0),
                            ),
                        )
                    },
                ),
        )
    }

    pub(crate) fn cond_aggregate_instances<'a, Aggregation: WindowAggregation>(
        &'a self,
        fresh: bool,
        filter: impl Fn(&'a Parameter) -> bool,
    ) -> Aggregation::ResultType
    where
        StreamType: Into<Aggregation::ValueType>,
    {
        Aggregation::lower(
            self.stream_buffer
                .iter()
                .filter(|(_, buffer)| !fresh || buffer.is_fresh())
                .filter(|(param, _)| filter(param))
                .fold(
                    Aggregation::initial_value(Duration::new(0, 0)),
                    |a, buffer| {
                        Aggregation::aggregate(
                            a,
                            Aggregation::map(
                                buffer.get(0).unwrap().unwrap().clone().into(),
                                Duration::new(0, 0),
                            ),
                        )
                    },
                ),
        )
    }
}
