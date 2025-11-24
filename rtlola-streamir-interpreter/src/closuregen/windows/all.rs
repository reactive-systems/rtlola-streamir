use std::time::Duration;

use rtlola_io_plugins::value::Value;

use crate::closuregen::windows::{aggregations::Aggregation, SlidingWindowTrait};
use crate::monitor::Time;

#[derive(Clone, Debug)]
pub(crate) struct AllAggregation<Inner: Aggregation> {
    bucket: Inner,
}

impl<Inner: Aggregation> AllAggregation<Inner> {
    pub(crate) fn new(ts: Duration) -> Self {
        Self {
            bucket: Inner::default(ts),
        }
    }
}

impl<Inner: Aggregation> SlidingWindowTrait for AllAggregation<Inner> {
    fn get_value(&self, _ts: Time) -> Value {
        self.bucket.lower()
    }

    fn accept_value(&mut self, v: Value, ts: Time) {
        self.bucket += Inner::from_value(v, ts)
    }

    fn activate(&mut self, _ts: Time) {}
}
