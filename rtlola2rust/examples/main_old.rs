/// ------------------------------------------
/// Compiled with rtlola-compiler version 0.1.0
/// by janbaumeister at 2025-04-08 12:46:27.829662 +02:00
/// with formatter rtlola2rust version 0.1.0
/// ------------------------------------------
use std::collections::HashMap;
use std::fmt::Debug;
use std::fmt::Display;
use std::fs::File;
use std::hash::Hash;
use std::io::BufRead;
use std::io::BufReader;
use std::marker::PhantomData;
use std::ops::Add;
use std::ops::Div;
use std::ops::Mul;
use std::process::exit;
use std::ptr;
use std::time::Duration;
#[derive(Debug)]
pub enum MonitorError {
    OutOfBoundsAccess {
        accessed_offset: usize,
        buffer_size: usize,
    },
    OverflowError,
    InstanceNotFound {
        stream: &'static str,
        instance: String,
    },
}
pub(crate) trait StreamBufferTrait<StreamType, const STREAM_SIZE: usize> {
    fn stream_buffer_as_mut(&mut self) -> &mut StreamBuffer<StreamType, STREAM_SIZE>;
    fn stream_buffer(&self) -> &StreamBuffer<StreamType, STREAM_SIZE>;

    fn get(&self, offset: usize) -> Result<Option<&StreamType>, MonitorError> {
        let stream_buffer = self.stream_buffer();
        let index = (stream_buffer.current + STREAM_SIZE - offset) % STREAM_SIZE;
        stream_buffer
            .values
            .get(index)
            .map(Option::as_ref)
            .ok_or_else(|| MonitorError::OutOfBoundsAccess {
                accessed_offset: offset,
                buffer_size: STREAM_SIZE,
            })
    }

    fn update(&mut self, new_value: StreamType) -> Result<(), MonitorError> {
        let stream_buffer = self.stream_buffer_as_mut();
        let current_index: usize = stream_buffer.current;
        let value = stream_buffer.values.get_mut(current_index).ok_or_else(|| {
            MonitorError::OutOfBoundsAccess {
                accessed_offset: current_index,
                buffer_size: STREAM_SIZE,
            }
        })?;
        *value = Some(new_value);
        stream_buffer.fresh = true;
        Ok(())
    }

    fn shift(&mut self) {
        let stream_buffer = self.stream_buffer_as_mut();
        stream_buffer.current = (stream_buffer.current + 1) % STREAM_SIZE;
    }

    fn is_fresh(&self) -> bool {
        let stream_buffer = self.stream_buffer();
        stream_buffer.fresh
    }

    fn clear_activation(&mut self) {
        let stream_buffer = self.stream_buffer_as_mut();
        stream_buffer.fresh = false;
    }
}
#[derive(Debug, Clone)]
pub(crate) struct StreamBuffer<StreamType, const STREAM_SIZE: usize> {
    values: [Option<StreamType>; STREAM_SIZE],
    current: usize,
    fresh: bool,
}

impl<StreamType, const STREAM_SIZE: usize> StreamBuffer<StreamType, STREAM_SIZE> {
    pub(crate) fn new() -> Self {
        let values = std::array::from_fn(|_| None);
        Self {
            values,
            current: 0,
            fresh: false,
        }
    }
}

impl<StreamType, const STREAM_SIZE: usize> StreamBufferTrait<StreamType, STREAM_SIZE>
    for StreamBuffer<StreamType, STREAM_SIZE>
{
    fn stream_buffer(&self) -> &StreamBuffer<StreamType, STREAM_SIZE> {
        self
    }

    fn stream_buffer_as_mut(&mut self) -> &mut StreamBuffer<StreamType, STREAM_SIZE> {
        self
    }
}
#[derive(Debug, Clone)]
pub(crate) struct InstanceStreamBuffer<
    Parameter: Eq + Hash + Clone,
    StreamType: Clone,
    const STREAM_SIZE: usize,
> {
    stream_buffer: HashMap<Parameter, StreamBuffer<StreamType, STREAM_SIZE>>,
}

impl<Parameter: Eq + Hash + Clone, StreamType: Clone, const STREAM_SIZE: usize>
    InstanceStreamBuffer<Parameter, StreamType, STREAM_SIZE>
{
    pub(crate) fn new() -> Self {
        InstanceStreamBuffer {
            stream_buffer: HashMap::new(),
        }
    }

    pub(crate) fn get_instance(
        &self,
        parameter: &Parameter,
    ) -> Option<&StreamBuffer<StreamType, STREAM_SIZE>> {
        self.stream_buffer.get(parameter)
    }

    pub(crate) fn get_instance_mut(
        &mut self,
        parameter: &Parameter,
    ) -> Option<&mut StreamBuffer<StreamType, STREAM_SIZE>> {
        self.stream_buffer.get_mut(parameter)
    }

    pub(crate) fn is_alive(&self, parameter: &Parameter) -> bool {
        self.stream_buffer.contains_key(parameter)
    }

    pub(crate) fn spawn(&mut self, parameter: Parameter) -> Result<(), MonitorError> {
        let _ = self
            .stream_buffer
            .entry(parameter)
            .or_insert_with(StreamBuffer::new);
        Ok(())
    }

    pub(crate) fn close(&mut self, parameter: Parameter) -> Result<(), MonitorError> {
        let res = self.stream_buffer.remove(&parameter);
        assert!(res.is_some());
        Ok(())
    }

    pub(crate) fn alive_parameters(&self) -> Vec<Parameter> {
        self.stream_buffer.keys().cloned().collect()
    }

    pub(crate) fn clear_activation(&mut self) {
        for instance in self.stream_buffer.values_mut() {
            instance.clear_activation();
        }
    }

    fn fresh_instances(&self) -> Result<HashMap<Parameter, StreamType>, MonitorError> {
        self.stream_buffer
            .iter()
            .filter(|(_, s)| s.fresh)
            .map(|(p, s)| Ok((p.clone(), s.get(0)?.cloned().unwrap())))
            .collect()
    }
}
#[derive(Debug, Clone)]
struct SlidingWindowBuffer<
    AggregationFunction: WindowAggregation,
    const NUM_BUCKETS: usize,
    const WAIT: bool,
> {
    buckets: [AggregationFunction::BucketType; NUM_BUCKETS],
    current: usize,
    current_bucket_end: Duration,
    bucket_size: Duration,
    num_buckets: usize,
    _phantom: PhantomData<AggregationFunction>,
}

impl<AggregationFunction: WindowAggregation, const NUM_BUCKETS: usize, const WAIT: bool>
    SlidingWindowBuffer<AggregationFunction, NUM_BUCKETS, WAIT>
{
    fn new(start_time: Duration, bucket_size: Duration) -> Self {
        let buckets = std::array::from_fn(|_| AggregationFunction::initial_value(start_time));

        SlidingWindowBuffer {
            buckets,
            current: 0,
            current_bucket_end: start_time + bucket_size,
            _phantom: PhantomData,
            bucket_size,
            num_buckets: 0,
        }
    }
}

impl<AggregationFunction: WindowAggregation, const NUM_BUCKETS: usize, const WAIT: bool>
    Window<AggregationFunction, NUM_BUCKETS, WAIT>
    for SlidingWindowBuffer<AggregationFunction, NUM_BUCKETS, WAIT>
{
    fn index(&self, ts: Duration) -> i32 {
        let diff = ts - (self.current_bucket_end - self.bucket_size);
        let index = (diff.as_nanos() / self.bucket_size.as_nanos()) as i32;
        if diff == self.bucket_size * (index as u32) {
            index - 1
        } else {
            index
        }
    }

    fn shift(&mut self, index: usize, time: Duration) {
        self.current_bucket_end += self.bucket_size * (index as u32);
        if index >= NUM_BUCKETS {
            self.buckets
                .iter_mut()
                .for_each(|bucket| *bucket = AggregationFunction::initial_value(time));
            return;
        }
        self.current = (self.current + index) % NUM_BUCKETS;
        let (second_half, first_half) = self.buckets.split_at_mut(self.current);
        first_half
            .iter_mut()
            .chain(second_half.iter_mut())
            .take(index)
            .for_each(|bucket| *bucket = AggregationFunction::initial_value(time));
    }

    fn accept_value(&mut self, time: Duration, new_value: AggregationFunction::ValueType) {
        let index = self.index(time);
        if index == -1 {
            assert_eq!(self.current, 0);
            *self.buckets.last_mut().unwrap() = AggregationFunction::map(new_value, time);
            return;
        }
        self.shift(index as usize, time);
        let cur_bucket = self.buckets.get_mut(self.current).expect("Cannot fail");
        let new_value = AggregationFunction::map(new_value, time);

        *cur_bucket = AggregationFunction::aggregate(*cur_bucket, new_value)
    }

    fn buckets(&self) -> &[AggregationFunction::BucketType; NUM_BUCKETS] {
        &self.buckets
    }

    fn num_buckets(&self) -> usize {
        self.num_buckets
    }

    fn current_bucket(&self) -> usize {
        self.current
    }
}
struct ParameterizedSlidingWindowBuffer<
    AggregationFunction: WindowAggregation,
    Parameter: Hash + Eq,
    const NUM_BUCKETS: usize,
    const WAIT: bool,
> {
    windows: HashMap<Parameter, SlidingWindowBuffer<AggregationFunction, NUM_BUCKETS, WAIT>>,
    bucket_size: Duration,
}

impl<
        AggregationFunction: WindowAggregation,
        Parameter: Hash + Eq,
        const NUM_BUCKETS: usize,
        const WAIT: bool,
    > ParameterizedSlidingWindowBuffer<AggregationFunction, Parameter, NUM_BUCKETS, WAIT>
{
    fn get_window(
        &mut self,
        parameter: &Parameter,
    ) -> &mut SlidingWindowBuffer<AggregationFunction, NUM_BUCKETS, WAIT> {
        self.windows.get_mut(parameter).unwrap()
    }

    fn new(bucket_size: Duration) -> Self {
        Self {
            windows: HashMap::new(),
            bucket_size,
        }
    }

    fn spawn_window(&mut self, parameter: Parameter, start_time: Duration) {
        self.windows.insert(
            parameter,
            SlidingWindowBuffer::new(start_time, self.bucket_size),
        );
    }
}
trait WindowAggregation {
    type BucketType: Copy;
    type ValueType: Copy;
    type ResultType: Copy;

    fn aggregate(buffer1: Self::BucketType, buffer2: Self::BucketType) -> Self::BucketType;
    fn map(value: Self::ValueType, time: Duration) -> Self::BucketType;
    fn lower(buffer: Self::BucketType) -> Self::ResultType;
    fn initial_value(time: Duration) -> Self::BucketType;
}

trait Window<AggregationFunction: WindowAggregation, const NUM_BUCKETS: usize, const WAIT: bool> {
    fn shift(&mut self, index: usize, time: Duration);
    fn accept_value(&mut self, _time: Duration, new_value: AggregationFunction::ValueType);
    fn buckets(&self) -> &[AggregationFunction::BucketType; NUM_BUCKETS];
    fn num_buckets(&self) -> usize;
    fn current_bucket(&self) -> usize;
    fn index(&self, ts: Duration) -> i32;

    fn get_value(&mut self, time: Duration) -> Option<AggregationFunction::ResultType> {
        if WAIT && self.num_buckets() < NUM_BUCKETS {
            return None;
        }

        let index = self.index(time) as usize;
        if index >= NUM_BUCKETS {
            Some(AggregationFunction::lower(
                AggregationFunction::initial_value(time),
            ))
        } else {
            Some(AggregationFunction::lower(
                self.buckets()
                    .iter()
                    .cycle()
                    .skip(self.current_bucket())
                    .take(NUM_BUCKETS - index)
                    .cloned()
                    .reduce(|b1, b2| AggregationFunction::aggregate(b1, b2))
                    .unwrap(),
            ))
        }
    }
}
#[derive(Debug, Clone)]
struct ConjunctionAggregation;
impl WindowAggregation for ConjunctionAggregation {
    type BucketType = bool;
    type ResultType = bool;
    type ValueType = bool;

    fn aggregate(current: Self::BucketType, value: Self::BucketType) -> Self::BucketType {
        current && value
    }

    fn map(value: Self::ValueType, time: Duration) -> Self::BucketType {
        value
    }

    fn lower(value: Self::BucketType) -> Self::ResultType {
        value
    }

    fn initial_value(_time: Duration) -> Self::BucketType {
        true
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum StreamReference {
    Lat,
    Lon,
    IntruderId,
    IntruderLat,
    IntruderLon,
    IntruderPos(u64),
    Distance(u64),
    Closer(u64),
    Mytrigger(u64),
    Mytrigger1,
    Mytrigger2,
    Mytrigger3,
    Mytrigger4,
    Mytrigger5,
    Mytrigger6,
    Mytrigger7,
    Mytrigger8,
}
#[derive(Debug, Clone, Eq, PartialEq, PartialOrd, Ord)]
enum Deadline {
    Dynamic1000(Vec<StreamReference>),
    Static1000,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    time: Duration,
    deadline: Deadline,
}

impl State {
    fn new_after(deadline: Deadline, time: Duration) -> Self {
        match deadline {
            Deadline::Dynamic1000(_) => State {
                time: time + Duration::new(1, 0),
                deadline,
            },
            Deadline::Static1000 => State {
                time: time + Duration::new(1, 0),
                deadline,
            },
        }
    }
}

impl Ord for State {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.time.cmp(&self.time)
    }
}

impl PartialOrd for State {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone)]
struct Queue(std::collections::BinaryHeap<State>);

impl Queue {
    fn new(start_time: Duration) -> Self {
        let state1 = State::new_after(Deadline::Static1000, start_time);
        Self(std::collections::BinaryHeap::from(vec![state1]))
    }

    fn push(&mut self, item: State) {
        self.0.push(item)
    }

    fn pop(&mut self) -> Option<State> {
        self.0.pop()
    }
    fn collect_and_add(&mut self, mut spawned_streams: Vec<Deadline>, time: Duration) {
        spawned_streams.sort();
        let deadlines = spawned_streams
            .into_iter()
            .fold(Vec::new(), |mut acc, deadline| {
                if let Some(last) = acc.last_mut() {
                    match (last, deadline) {
                        (Deadline::Dynamic1000(ref mut last), Deadline::Dynamic1000(deadline)) => {
                            last.extend(deadline)
                        }
                        (_, _) => {}
                    };
                } else {
                    acc.push(deadline);
                }
                acc
            });
        self.0.extend(
            deadlines
                .into_iter()
                .map(|deadline| State::new_after(deadline, time)),
        )
    }

    fn remove(&mut self, closed_streams: Vec<StreamReference>) {
        if !closed_streams.is_empty() {
            self.0 = self
                .0
                .drain()
                .filter_map(|State { time, deadline }| match deadline {
                    Deadline::Dynamic1000(mut streams) => {
                        streams.retain(|sr| !closed_streams.contains(sr));
                        if streams.is_empty() {
                            None
                        } else {
                            Some(State {
                                time,
                                deadline: Deadline::Dynamic1000(streams),
                            })
                        }
                    }
                    _ => Some(State { time, deadline }),
                })
                .collect();
        }
    }

    // fn next(&mut self, end: Duration) -> Option<Internal> {
    //     while let Some(state) = self.pop() {
    //         if state.time >= end {
    //             self.push(state);
    //             return None;
    //         }
    //         let State { time, deadline } = state;
    //         let event = Internal::new_periodic_event(&time, &deadline);
    //         let new_state = State::new_after(deadline, time);
    //         self.push(new_state);
    //         Some(event)
    //     } else {
    //         None
    //     }
    // }

    fn next(&mut self, end: Duration, inclusive: bool) -> Option<Internal> {
        let mut current: Option<Internal> = None;
        while let Some(state) = self.pop() {
            if (!inclusive && state.time >= end) || state.time > end {
                self.push(state);
                return current;
            }

            if let Some(current_event) = &current {
                if state.time > current_event.event_time {
                    self.push(state);
                    return current;
                }
            }

            let State { time, deadline } = state;

            let current_event = current.get_or_insert_with(|| Internal::empty(state.time));
            match &deadline {
                Deadline::Dynamic1000(v) => {
                    current_event.dynamic1000.extend(v);
                }
                Deadline::Static1000 => {
                    current_event.static1000 = true;
                }
            }
            let new_state = State::new_after(deadline, time);
            self.push(new_state);
        }
        current
    }
}
struct Monitor {
    stream_memory: StreamMemory,
    window_memory: WindowMemory,
    queue: Queue,
    time: Duration,
    spawned: Vec<Deadline>,
    closed: Vec<StreamReference>,
}
impl Monitor {
    fn new(start_time: Duration) -> Self {
        assert_eq!(start_time, Duration::new(0, 0));
        Self {
            stream_memory: StreamMemory::new(),
            window_memory: WindowMemory::new(start_time),
            queue: Queue::new(start_time),
            time: start_time,
            spawned: Vec::new(),
            closed: Vec::new(),
        }
    }
}
struct StreamMemory {
    lat: StreamBuffer<f64, 1>,
    lon: StreamBuffer<f64, 1>,
    intruder_id: StreamBuffer<u64, 1>,
    intruder_lat: StreamBuffer<f64, 1>,
    intruder_lon: StreamBuffer<f64, 1>,
    intruder_pos: InstanceStreamBuffer<(u64), (f64, f64), 1>,
    distance: InstanceStreamBuffer<(u64), f64, 2>,
    closer: InstanceStreamBuffer<(u64), bool, 1>,
    mytrigger: InstanceStreamBuffer<(u64), i64, 2>,
    mytrigger1: StreamBuffer<i64, 1>,
    mytrigger2: StreamBuffer<i64, 1>,
    mytrigger3: StreamBuffer<i64, 1>,
    mytrigger4: StreamBuffer<i64, 1>,
    mytrigger5: StreamBuffer<i64, 1>,
    mytrigger6: StreamBuffer<i64, 1>,
    mytrigger7: StreamBuffer<i64, 1>,
    mytrigger8: StreamBuffer<i64, 1>,
}
impl StreamMemory {
    fn new() -> Self {
        Self {
            lat: StreamBuffer::new(),
            lon: StreamBuffer::new(),
            intruder_id: StreamBuffer::new(),
            intruder_lat: StreamBuffer::new(),
            intruder_lon: StreamBuffer::new(),
            intruder_pos: InstanceStreamBuffer::new(),
            distance: InstanceStreamBuffer::new(),
            closer: InstanceStreamBuffer::new(),
            mytrigger: InstanceStreamBuffer::new(),
            mytrigger1: StreamBuffer::new(),
            mytrigger2: StreamBuffer::new(),
            mytrigger3: StreamBuffer::new(),
            mytrigger4: StreamBuffer::new(),
            mytrigger5: StreamBuffer::new(),
            mytrigger6: StreamBuffer::new(),
            mytrigger7: StreamBuffer::new(),
            mytrigger8: StreamBuffer::new(),
        }
    }
}
struct WindowMemory {
    sw0: ParameterizedSlidingWindowBuffer<ConjunctionAggregation, u64, 5, true>,
}
impl WindowMemory {
    fn new(start_time: Duration) -> Self {
        Self {
            sw0: ParameterizedSlidingWindowBuffer::new(Duration::new(1, 0)),
        }
    }
}
impl Monitor {
    /// RtLola expression: intruder_id
    fn intruder_id(&self) -> Result<u64, MonitorError> {
        Ok(self
            .stream_memory
            .intruder_id
            .get(0)?
            .copied()
            .expect("sync access"))
    }
    /// RtLola expression: intruder_lat
    fn intruder_lat(&self) -> Result<f64, MonitorError> {
        Ok(self
            .stream_memory
            .intruder_lat
            .get(0)?
            .copied()
            .expect("sync access"))
    }
    /// RtLola expression: intruder_lon
    fn intruder_lon(&self) -> Result<f64, MonitorError> {
        Ok(self
            .stream_memory
            .intruder_lon
            .get(0)?
            .copied()
            .expect("sync access"))
    }
    /// RtLola expression: intruder_pos
    fn intruder_pos(&self, parameter: u64) -> Result<(f64, f64), MonitorError> {
        Ok(self
            .stream_memory
            .intruder_pos
            .get_instance(&parameter)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "intruder_pos",
                instance: format!("{:?}", parameter),
            })?
            .get(0)?
            .copied()
            .expect("sync access"))
    }
    /// RtLola expression: distance
    fn distance(&self, parameter: u64) -> Result<f64, MonitorError> {
        Ok(self
            .stream_memory
            .distance
            .get_instance(&parameter)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "distance",
                instance: format!("{:?}", parameter),
            })?
            .get(0)?
            .copied()
            .expect("sync access"))
    }
    /// RtLola expression: distance.offset(by: `offset`).default(to: `default`)
    fn distance_offset(&self, offset: usize, parameter: u64) -> Result<Option<f64>, MonitorError> {
        Ok(self
            .stream_memory
            .distance
            .get_instance(&parameter)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "distance",
                instance: format!("{:?}", parameter),
            })?
            .get(offset)?
            .copied())
    }
    /// RtLola expression: mytrigger.offset(by: `offset`).default(to: `default`)
    fn mytrigger_offset(&self, offset: usize, parameter: u64) -> Result<Option<i64>, MonitorError> {
        Ok(self
            .stream_memory
            .mytrigger
            .get_instance(&parameter)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "mytrigger",
                instance: format!("{:?}", parameter),
            })?
            .get(offset)?
            .copied())
    }
    /// RtLola expression: lat.hold().default(to: `default`)
    fn lat_hold(&self) -> Result<Option<f64>, MonitorError> {
        Ok(self.stream_memory.lat.get(0)?.copied())
    }
    /// RtLola expression: lon.hold().default(to: `default`)
    fn lon_hold(&self) -> Result<Option<f64>, MonitorError> {
        Ok(self.stream_memory.lon.get(0)?.copied())
    }
    /// RtLola expression: distance.hold().default(to: `default`)
    fn distance_hold(&self, parameter: u64) -> Result<Option<f64>, MonitorError> {
        Ok(self
            .stream_memory
            .distance
            .get_instance(&parameter)
            .map(|inst| inst.get(0))
            .transpose()?
            .flatten()
            .copied())
    }
    /// RtLola expression: mytrigger.hold().default(to: `default`)
    fn mytrigger_hold(&self, parameter: u64) -> Result<Option<i64>, MonitorError> {
        Ok(self
            .stream_memory
            .mytrigger
            .get_instance(&parameter)
            .map(|inst| inst.get(0))
            .transpose()?
            .flatten()
            .copied())
    }
    fn clear_activations(&mut self) {
        self.stream_memory.lat.clear_activation();
        self.stream_memory.lon.clear_activation();
        self.stream_memory.intruder_id.clear_activation();
        self.stream_memory.intruder_lat.clear_activation();
        self.stream_memory.intruder_lon.clear_activation();
        self.stream_memory.intruder_pos.clear_activation();
        self.stream_memory.distance.clear_activation();
        self.stream_memory.closer.clear_activation();
        self.stream_memory.mytrigger.clear_activation();
        self.stream_memory.mytrigger1.clear_activation();
        self.stream_memory.mytrigger2.clear_activation();
        self.stream_memory.mytrigger3.clear_activation();
        self.stream_memory.mytrigger4.clear_activation();
        self.stream_memory.mytrigger5.clear_activation();
        self.stream_memory.mytrigger6.clear_activation();
        self.stream_memory.mytrigger7.clear_activation();
        self.stream_memory.mytrigger8.clear_activation();
    }
    fn clear(&mut self, time: Duration) -> Result<(), MonitorError> {
        let spawned: Vec<_> = std::mem::take(self.spawned.as_mut());
        let closed: Vec<StreamReference> = std::mem::take(self.closed.as_mut());
        for sr in closed.iter() {
            match sr {
                _ => unreachable!(),
            }
        }
        self.queue.collect_and_add(spawned, time);
        self.queue.remove(closed);
        Ok(())
    }
}
impl Monitor {
    fn expr_intruder_pos_spawn(&mut self) -> Result<u64, MonitorError> {
        let sync_0 = self.intruder_id()?;
        Ok(sync_0)
    }
    fn expr_distance_spawn(&mut self) -> Result<u64, MonitorError> {
        let sync_0 = self.intruder_id()?;
        Ok(sync_0)
    }
    fn expr_closer_spawn(&mut self) -> Result<u64, MonitorError> {
        let sync_0 = self.intruder_id()?;
        Ok(sync_0)
    }
    fn expr_mytrigger_spawn(&mut self) -> Result<u64, MonitorError> {
        let sync_0 = self.intruder_id()?;
        Ok(sync_0)
    }
    fn expr_intruder_pos_eval_0(&mut self) -> Result<(f64, f64), MonitorError> {
        let tuple_0 = (self.intruder_lat()?, self.intruder_lon()?);
        Ok(tuple_0)
    }
    fn expr_distance_eval_0(&mut self, parameter: u64) -> Result<f64, MonitorError> {
        let tuple_access_0 = (self.intruder_pos((parameter))?).0;
        let const_0 = 0f64;
        let hold_0 = self.lat_hold()?.unwrap_or(const_0);
        let sub_0 = (tuple_access_0 - hold_0);
        let const_1 = 2f64;
        let pow_0 = sub_0.powf(const_1);
        let tuple_access_1 = (self.intruder_pos((parameter))?).1;
        let const_2 = 0f64;
        let hold_1 = self.lon_hold()?.unwrap_or(const_2);
        let sub_1 = (tuple_access_1 - hold_1);
        let const_3 = 2f64;
        let pow_1 = sub_1.powf(const_3);
        let add_0 = (pow_0 + pow_1);
        let sqrt_0 = add_0.sqrt();
        Ok(sqrt_0)
    }
    fn expr_closer_eval_0(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let sync_0 = self.distance((parameter))?;
        let offset_0 = self.distance_offset(1, (parameter))?.unwrap_or(sync_0);
        let sync_1 = self.distance((parameter))?;
        let ge_0 = (offset_0 >= sync_1);
        Ok(ge_0)
    }
    fn expr_mytrigger_eval_0(&mut self, parameter: u64) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let offset_0 = self.mytrigger_offset(1, (parameter))?.unwrap_or(const_0);
        let const_1 = 1;
        let add_0 = (offset_0 + const_1);
        Ok(add_0)
    }
    fn expr_mytrigger1_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((1))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_mytrigger2_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((2))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_mytrigger3_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((3))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_mytrigger4_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((4))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_mytrigger5_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((5))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_mytrigger6_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((6))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_mytrigger7_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((7))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_mytrigger8_eval_0(&mut self) -> Result<i64, MonitorError> {
        let const_0 = 0;
        let hold_0 = self.mytrigger_hold((8))?.unwrap_or(const_0);
        Ok(hold_0)
    }
    fn expr_when_0(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let parameter_0 = parameter;
        let sync_0 = self.intruder_id()?;
        let eq_0 = (parameter_0 == sync_0);
        Ok(eq_0)
    }
    fn expr_when_1(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let parameter_0 = parameter;
        let sync_0 = self.intruder_id()?;
        let eq_0 = (parameter_0 == sync_0);
        Ok(eq_0)
    }
    fn expr_when_2(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let parameter_0 = parameter;
        let sync_0 = self.intruder_id()?;
        let eq_0 = (parameter_0 == sync_0);
        Ok(eq_0)
    }
    fn expr_when_3(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let parameter_0 = parameter;
        let sync_0 = self.intruder_id()?;
        let eq_0 = (parameter_0 == sync_0);
        Ok(eq_0)
    }
    fn expr_when_4(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let parameter_0 = parameter;
        let sync_0 = self.intruder_id()?;
        let eq_0 = (parameter_0 == sync_0);
        Ok(eq_0)
    }
    fn expr_when_5(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let parameter_0 = parameter;
        let sync_0 = self.intruder_id()?;
        let eq_0 = (parameter_0 == sync_0);
        Ok(eq_0)
    }
    fn expr_when_6(&mut self) -> Result<bool, MonitorError> {
        let const_0 = 1f64;
        let hold_0 = self
            .distance_hold((self.intruder_id()?))?
            .unwrap_or(const_0);
        let const_1 = 0.1f64;
        let lt_0 = (hold_0 < const_1);
        Ok(lt_0)
    }
    fn expr_when_7(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let const_0 = false;
        let window_0 = self
            .window_memory
            .sw0
            .get_window(&parameter)
            .get_value(self.time)
            .unwrap_or_else(|| const_0);
        Ok(window_0)
    }
    fn expr_when_8(&mut self, parameter: u64) -> Result<bool, MonitorError> {
        let const_0 = false;
        let window_0 = self
            .window_memory
            .sw0
            .get_window(&parameter)
            .get_value(self.time)
            .unwrap_or_else(|| const_0);
        Ok(window_0)
    }
    /// RtLola definition: input lat : Float64
    fn eval_lat(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.stream_memory.lat.update(new_value)?;
        Ok(())
    }
    /// RtLola definition: input lon : Float64
    fn eval_lon(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.stream_memory.lon.update(new_value)?;
        Ok(())
    }
    /// RtLola definition: input intruder_id : UInt64
    fn eval_intruder_id(&mut self, new_value: u64) -> Result<(), MonitorError> {
        self.stream_memory.intruder_id.update(new_value)?;
        Ok(())
    }
    /// RtLola definition: input intruder_lat : Float64
    fn eval_intruder_lat(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.stream_memory.intruder_lat.update(new_value)?;
        Ok(())
    }
    /// RtLola definition: input intruder_lon : Float64
    fn eval_intruder_lon(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.stream_memory.intruder_lon.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output intruder_pos(id : UInt64) : (Float64,Float64)
    ///   spawn @intruder_id with intruder_id
    ///   eval @intruder_id∧intruder_lat∧intruder_lon when id = intruder_id with (intruder_lat, intruder_lon)
    fn eval_intruder_pos_0(&mut self, parameter: u64) -> Result<(), MonitorError> {
        let new_value = self.expr_intruder_pos_eval_0()?;
        self.stream_memory
            .intruder_pos
            .get_instance_mut(&parameter)
            .expect("is_spawned")
            .update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output distance(id : UInt64) : Float64
    ///   spawn @intruder_id with intruder_id
    ///   eval @intruder_id∧intruder_lat∧intruder_lon when id = intruder_id with sqrt((intruder_pos(id)(0) - lat.hold().defaults(to: 0.0)) ^ 2.0 + (intruder_pos(id)(1) - lon.hold().defaults(to: 0.0)) ^ 2.0)
    fn eval_distance_0(&mut self, parameter: u64) -> Result<(), MonitorError> {
        let new_value = self.expr_distance_eval_0(parameter)?;
        self.stream_memory
            .distance
            .get_instance_mut(&parameter)
            .expect("is_spawned")
            .update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output closer(id : UInt64) : Bool
    ///   spawn @intruder_id with intruder_id
    ///   eval @intruder_id∧intruder_lat∧intruder_lon when id = intruder_id with distance(id).offset(by:-1).defaults(to: distance(id)) ≥ distance(id)
    fn eval_closer_0(&mut self, parameter: u64) -> Result<(), MonitorError> {
        let new_value = self.expr_closer_eval_0(parameter)?;
        self.stream_memory
            .closer
            .get_instance_mut(&parameter)
            .expect("is_spawned")
            .update(new_value)?;
        self.window_memory
            .sw0
            .get_window(&parameter)
            .accept_value(self.time, new_value);
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger(id : UInt64) : Int64
    ///   spawn @intruder_id with intruder_id when distance(intruder_id).hold().defaults(to: 1.0) < 0.1
    ///   eval @Local(1Hz) when closer.aggregate(over: 5s, using: conjunction).defaults(to: false) with mytrigger(id).offset(by:-1).defaults(to: 0) + 1
    fn eval_mytrigger_0(&mut self, parameter: u64) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger_eval_0(parameter)?;
        self.stream_memory
            .mytrigger
            .get_instance_mut(&parameter)
            .expect("is_spawned")
            .update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger1 : Int64
    ///   eval @Global(1Hz) with mytrigger(1).hold().defaults(to: 0)
    fn eval_mytrigger1_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger1_eval_0()?;
        self.stream_memory.mytrigger1.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger2 : Int64
    ///   eval @Global(1Hz) with mytrigger(2).hold().defaults(to: 0)
    fn eval_mytrigger2_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger2_eval_0()?;
        self.stream_memory.mytrigger2.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger3 : Int64
    ///   eval @Global(1Hz) with mytrigger(3).hold().defaults(to: 0)
    fn eval_mytrigger3_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger3_eval_0()?;
        self.stream_memory.mytrigger3.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger4 : Int64
    ///   eval @Global(1Hz) with mytrigger(4).hold().defaults(to: 0)
    fn eval_mytrigger4_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger4_eval_0()?;
        self.stream_memory.mytrigger4.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger5 : Int64
    ///   eval @Global(1Hz) with mytrigger(5).hold().defaults(to: 0)
    fn eval_mytrigger5_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger5_eval_0()?;
        self.stream_memory.mytrigger5.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger6 : Int64
    ///   eval @Global(1Hz) with mytrigger(6).hold().defaults(to: 0)
    fn eval_mytrigger6_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger6_eval_0()?;
        self.stream_memory.mytrigger6.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger7 : Int64
    ///   eval @Global(1Hz) with mytrigger(7).hold().defaults(to: 0)
    fn eval_mytrigger7_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger7_eval_0()?;
        self.stream_memory.mytrigger7.update(new_value)?;
        Ok(())
    }
    /// RtLola definition:
    /// output mytrigger8 : Int64
    ///   eval @Global(1Hz) with mytrigger(8).hold().defaults(to: 0)
    fn eval_mytrigger8_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.expr_mytrigger8_eval_0()?;
        self.stream_memory.mytrigger8.update(new_value)?;
        Ok(())
    }
    fn spawn_intruder_pos(&mut self, parameter: u64) -> Result<(), MonitorError> {
        if self.stream_memory.intruder_pos.is_alive(&parameter) {
            return Ok(());
        }
        self.stream_memory.intruder_pos.spawn(parameter)
    }
    fn spawn_distance(&mut self, parameter: u64) -> Result<(), MonitorError> {
        if self.stream_memory.distance.is_alive(&parameter) {
            return Ok(());
        }
        self.stream_memory.distance.spawn(parameter)
    }
    fn spawn_closer(&mut self, parameter: u64) -> Result<(), MonitorError> {
        if self.stream_memory.closer.is_alive(&parameter) {
            return Ok(());
        }
        self.window_memory.sw0.spawn_window(parameter, self.time);

        self.stream_memory.closer.spawn(parameter)
    }
    fn spawn_mytrigger(&mut self, parameter: u64) -> Result<(), MonitorError> {
        if self.stream_memory.mytrigger.is_alive(&parameter) {
            return Ok(());
        }
        self.spawned
            .push(Deadline::Dynamic1000(vec![StreamReference::Mytrigger(
                parameter,
            )]));
        self.stream_memory.mytrigger.spawn(parameter)
    }
}
#[derive(Debug, Clone)]
pub struct Event {
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub intruder_id: Option<u64>,
    pub intruder_lat: Option<f64>,
    pub intruder_lon: Option<f64>,
}

struct Internal {
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub intruder_id: Option<u64>,
    pub intruder_lat: Option<f64>,
    pub intruder_lon: Option<f64>,
    static1000: bool,
    dynamic1000: Vec<StreamReference>,
    event_time: Duration,
}

impl Internal {
    fn new_event(ts: Duration, ev: Event) -> Self {
        let Event {
            lat,
            lon,
            intruder_id,
            intruder_lat,
            intruder_lon,
        } = ev;
        Self {
            lat,
            lon,
            intruder_id,
            intruder_lat,
            intruder_lon,
            static1000: Default::default(),
            dynamic1000: Default::default(),
            event_time: ts,
        }
    }

    fn empty(ts: Duration) -> Self {
        Self {
            lat: Default::default(),
            lon: Default::default(),
            intruder_id: Default::default(),
            intruder_lat: Default::default(),
            intruder_lon: Default::default(),
            static1000: Default::default(),
            dynamic1000: Default::default(),
            event_time: ts,
        }
    }
}
pub struct Verdict {
    time: Duration,
}

impl Verdict {
    fn new(monitor: &Monitor) -> Result<Self, MonitorError> {
        Ok(Self { time: monitor.time })
    }
}

impl Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{}", self.time.as_secs_f64())
    }
}
impl Monitor {
    fn layer0(&mut self, event: &Internal) -> Result<(), MonitorError> {
        if event.lat.is_some() {
            self.stream_memory.lat.shift();
        }
        if let Some(value) = event.lat {
            self.eval_lat(value)?;
        }
        if event.lon.is_some() {
            self.stream_memory.lon.shift();
        }
        if let Some(value) = event.lon {
            self.eval_lon(value)?;
        }
        if event.intruder_id.is_some() {
            self.stream_memory.intruder_id.shift();
        }
        if let Some(value) = event.intruder_id {
            self.eval_intruder_id(value)?;
        }
        if event.intruder_lat.is_some() {
            self.stream_memory.intruder_lat.shift();
        }
        if let Some(value) = event.intruder_lat {
            self.eval_intruder_lat(value)?;
        }
        if event.intruder_lon.is_some() {
            self.stream_memory.intruder_lon.shift();
        }
        if let Some(value) = event.intruder_lon {
            self.eval_intruder_lon(value)?;
        }
        Ok(())
    }
    fn layer1(&mut self, event: &Internal) -> Result<(), MonitorError> {
        if event.static1000 {
            self.stream_memory.mytrigger1.shift();
        }
        if event.static1000 {
            self.stream_memory.mytrigger2.shift();
        }
        if event.static1000 {
            self.stream_memory.mytrigger3.shift();
        }
        if event.static1000 {
            self.stream_memory.mytrigger4.shift();
        }
        if event.static1000 {
            self.stream_memory.mytrigger5.shift();
        }
        if event.static1000 {
            self.stream_memory.mytrigger6.shift();
        }
        if event.static1000 {
            self.stream_memory.mytrigger7.shift();
        }
        if event.static1000 {
            self.stream_memory.mytrigger8.shift();
        }
        Ok(())
    }
    fn layer3(&mut self, event: &Internal) -> Result<(), MonitorError> {
        if event.intruder_id.is_some() {
            let parameter = self.expr_intruder_pos_spawn()?;
            self.spawn_intruder_pos(parameter)?;
        }
        if event.intruder_id.is_some() {
            let parameter = self.expr_distance_spawn()?;
            self.spawn_distance(parameter)?;
        }
        if event.intruder_id.is_some() {
            let parameter = self.expr_closer_spawn()?;
            self.spawn_closer(parameter)?;
        }
        Ok(())
    }
    fn layer4(&mut self, event: &Internal) -> Result<(), MonitorError> {
        for parameter in self.stream_memory.intruder_pos.alive_parameters() {
            if (event.intruder_id.is_some()
                && event.intruder_lat.is_some()
                && event.intruder_lon.is_some())
                && self.expr_when_0(parameter)?
            {
                self.stream_memory
                    .intruder_pos
                    .get_instance_mut(&parameter)
                    .expect("spawned")
                    .shift();
            }
        }
        for parameter in self.stream_memory.distance.alive_parameters() {
            if (event.intruder_id.is_some()
                && event.intruder_lat.is_some()
                && event.intruder_lon.is_some())
                && self.expr_when_1(parameter)?
            {
                self.stream_memory
                    .distance
                    .get_instance_mut(&parameter)
                    .expect("spawned")
                    .shift();
            }
        }
        for parameter in self.stream_memory.closer.alive_parameters() {
            if (event.intruder_id.is_some()
                && event.intruder_lat.is_some()
                && event.intruder_lon.is_some())
                && self.expr_when_2(parameter)?
            {
                self.stream_memory
                    .closer
                    .get_instance_mut(&parameter)
                    .expect("spawned")
                    .shift();
            }
        }
        Ok(())
    }
    fn layer5(&mut self, event: &Internal) -> Result<(), MonitorError> {
        for parameter in self.stream_memory.intruder_pos.alive_parameters() {
            if (event.intruder_id.is_some()
                && event.intruder_lat.is_some()
                && event.intruder_lon.is_some())
                && self.expr_when_3(parameter)?
            {
                self.eval_intruder_pos_0(parameter)?;
            }
        }
        Ok(())
    }
    fn layer6(&mut self, event: &Internal) -> Result<(), MonitorError> {
        for parameter in self.stream_memory.distance.alive_parameters() {
            if (event.intruder_id.is_some()
                && event.intruder_lat.is_some()
                && event.intruder_lon.is_some())
                && self.expr_when_4(parameter)?
            {
                self.eval_distance_0(parameter)?;
            }
        }
        Ok(())
    }
    fn layer7(&mut self, event: &Internal) -> Result<(), MonitorError> {
        for parameter in self.stream_memory.closer.alive_parameters() {
            if (event.intruder_id.is_some()
                && event.intruder_lat.is_some()
                && event.intruder_lon.is_some())
                && self.expr_when_5(parameter)?
            {
                self.eval_closer_0(parameter)?;
            }
        }
        if (event.intruder_id.is_some()) && self.expr_when_6()? {
            let parameter = self.expr_mytrigger_spawn()?;
            self.spawn_mytrigger(parameter)?;
        }
        Ok(())
    }
    fn layer8(&mut self, event: &Internal) -> Result<(), MonitorError> {
        for parameter in self.stream_memory.mytrigger.alive_parameters() {
            if (event
                .dynamic1000
                .iter()
                .any(|r| matches!(r, StreamReference::Mytrigger(p) if p == &parameter)))
                && self.expr_when_7(parameter)?
            {
                self.stream_memory
                    .mytrigger
                    .get_instance_mut(&parameter)
                    .expect("spawned")
                    .shift();
            }
        }
        Ok(())
    }
    fn layer9(&mut self, event: &Internal) -> Result<(), MonitorError> {
        for parameter in self.stream_memory.mytrigger.alive_parameters() {
            if (event
                .dynamic1000
                .iter()
                .any(|r| matches!(r, StreamReference::Mytrigger(p) if p == &parameter)))
                && self.expr_when_8(parameter)?
            {
                self.eval_mytrigger_0(parameter)?;
            }
        }
        Ok(())
    }
    fn layer10(&mut self, event: &Internal) -> Result<(), MonitorError> {
        if event.static1000 {
            self.eval_mytrigger1_0()?;
        }
        if event.static1000 {
            self.eval_mytrigger2_0()?;
        }
        if event.static1000 {
            self.eval_mytrigger3_0()?;
        }
        if event.static1000 {
            self.eval_mytrigger4_0()?;
        }
        if event.static1000 {
            self.eval_mytrigger5_0()?;
        }
        if event.static1000 {
            self.eval_mytrigger6_0()?;
        }
        if event.static1000 {
            self.eval_mytrigger7_0()?;
        }
        if event.static1000 {
            self.eval_mytrigger8_0()?;
        }
        Ok(())
    }
}
impl Monitor {
    fn accept_time(&mut self, time: Duration) -> Result<Vec<Verdict>, MonitorError> {
        let mut verdicts = Vec::new();
        while let Some(timed_event) = self.queue.next(time, false) {
            let verdict = self.cycle(timed_event)?;
            verdicts.push(verdict)
        }
        return Ok(verdicts);
    }
    fn accept_event(&mut self, event: Event, time: Duration) -> Result<Vec<Verdict>, MonitorError> {
        let event = Internal::new_event(time, event);
        let mut verdicts = self.accept_time(time)?;
        verdicts.push(self.cycle(event)?);
        Ok(verdicts)
    }
    fn close(&mut self, time: Duration) -> Result<Vec<Verdict>, MonitorError> {
        let mut verdicts = Vec::new();
        while let Some(timed_event) = self.queue.next(time, true) {
            let verdict = self.cycle(timed_event)?;
            verdicts.push(verdict)
        }
        return Ok(verdicts);
    }
}
impl Monitor {
    fn cycle(&mut self, event: Internal) -> Result<Verdict, MonitorError> {
        self.time = event.event_time;
        self.layer0(&event)?;

        self.layer1(&event)?;

        self.layer3(&event)?;

        self.layer4(&event)?;

        self.layer5(&event)?;

        self.layer6(&event)?;

        self.layer7(&event)?;

        self.layer8(&event)?;

        self.layer9(&event)?;

        self.layer10(&event)?;

        let verdict = Verdict::new(self);
        self.clear_activations();
        self.clear(event.event_time)?;
        verdict
    }
}
impl Event {
    fn from_csv(line: &str) -> (Self, Duration) {
        let mut values = line.split(",");
        let lat_str = values.next().expect("expecting value for input lat").trim();
        let lat = (lat_str != "#").then(|| lat_str.parse().unwrap());
        let lon_str = values.next().expect("expecting value for input lon").trim();
        let lon = (lon_str != "#").then(|| lon_str.parse().unwrap());
        let intruder_id_str = values
            .next()
            .expect("expecting value for input intruder_id")
            .trim();
        let intruder_id =
            (intruder_id_str != "#").then(|| intruder_id_str.parse::<i64>().unwrap() as u64);
        let intruder_lat_str = values
            .next()
            .expect("expecting value for input intruder_lat")
            .trim();
        let intruder_lat = (intruder_lat_str != "#").then(|| intruder_lat_str.parse().unwrap());
        let intruder_lon_str = values
            .next()
            .expect("expecting value for input intruder_lon")
            .trim();
        let intruder_lon = (intruder_lon_str != "#").then(|| intruder_lon_str.parse().unwrap());

        let time_str = values.next().expect("expecting value for time").trim();
        let time = Duration::from_secs_f64(time_str.parse::<f64>().expect("error parsing time"));

        (
            Event {
                lat,
                lon,
                intruder_id,
                intruder_lat,
                intruder_lon,
            },
            time,
        )
    }
}
fn main() {
    let trace_path = std::env::args()
        .nth(1)
        .expect("Give trace as first argument");
    let trace_file = File::open(trace_path).unwrap();
    let mut csv_lines = BufReader::new(trace_file).lines().skip(1); // skip header file
                                                                    // Verdict::header();

    let first_line = csv_lines.next().unwrap_or_else(|| exit(0)).unwrap();
    let (first_event, start_time) = Event::from_csv(&first_line);

    let mut monitor = Monitor::new(start_time);
    let verdicts = monitor
        .accept_event(first_event, start_time)
        .expect("error monitoring event");
    verdicts.iter().for_each(|v| print!("{v}"));

    let mut current_time = Duration::new(0, 0);
    for csv_line in csv_lines.map(|line| line.unwrap()) {
        let (event, time) = Event::from_csv(&csv_line);
        let verdicts = monitor
            .accept_event(event, time)
            .expect("error monitoring event");
        unsafe {
            std::mem::forget(ptr::read_volatile(&verdicts));
        }
        verdicts.iter().for_each(|v| print!("{v}"));
        current_time = time;
    }
    let verdicts = monitor.close(current_time).expect("error closing monitor");
    verdicts.iter().for_each(|v| print!("{v}"));
    unsafe {
        std::mem::forget(ptr::read_volatile(&verdicts));
    }
}
