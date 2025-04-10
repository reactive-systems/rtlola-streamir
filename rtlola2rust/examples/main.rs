use core::ptr;
use std::collections::HashMap;
use std::fmt::Debug;
use std::fmt::Display;
use std::fs::File;
use std::hash::Hash;
use std::io::BufRead;
use std::io::BufReader;
use std::marker::PhantomData;
use std::ops::Add;
use std::process::exit;
use std::time::Duration;
#[derive(Debug, Clone)]
pub enum MonitorError {
    InstanceNotFound {
        stream: &'static str,
        instance: String,
    },
    OutOfBoundsAccess {
        accessed_offset: usize,
        buffer_size: usize,
    },
}
pub struct Monitor {
    streammemory: StreamMemory,
    queue: Queue,
    windowsmemory: WindowsMemory,
    time: std::time::Duration,
    spawned: Vec<Deadline>,
    closed: Vec<StreamReference>,
}
impl Monitor {
    pub fn new(start_time: std::time::Duration) -> Self {
        Self {
            streammemory: StreamMemory::new(start_time),
            queue: Queue::new(start_time),
            windowsmemory: WindowsMemory::new(start_time),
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
    mytrigger1: StreamBuffer<i64, 1>,
    mytrigger2: StreamBuffer<i64, 1>,
    mytrigger3: StreamBuffer<i64, 1>,
    mytrigger4: StreamBuffer<i64, 1>,
    mytrigger5: StreamBuffer<i64, 1>,
    mytrigger6: StreamBuffer<i64, 1>,
    mytrigger7: StreamBuffer<i64, 1>,
    mytrigger8: StreamBuffer<i64, 1>,
    intruder_pos: InstanceStreamBuffer<u64, (f64, f64), 1>,
    distance: InstanceStreamBuffer<u64, f64, 2>,
    closer: InstanceStreamBuffer<u64, bool, 1>,
    mytrigger: InstanceStreamBuffer<u64, i64, 2>,
}
impl StreamMemory {
    fn new(start_time: std::time::Duration) -> Self {
        Self {
            lat: StreamBuffer::new(),
            lon: StreamBuffer::new(),
            intruder_id: StreamBuffer::new(),
            intruder_lat: StreamBuffer::new(),
            intruder_lon: StreamBuffer::new(),
            mytrigger1: StreamBuffer::new(),
            mytrigger2: StreamBuffer::new(),
            mytrigger3: StreamBuffer::new(),
            mytrigger4: StreamBuffer::new(),
            mytrigger5: StreamBuffer::new(),
            mytrigger6: StreamBuffer::new(),
            mytrigger7: StreamBuffer::new(),
            mytrigger8: StreamBuffer::new(),
            intruder_pos: InstanceStreamBuffer::new(),
            distance: InstanceStreamBuffer::new(),
            closer: InstanceStreamBuffer::new(),
            mytrigger: InstanceStreamBuffer::new(),
        }
    }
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
    Parameter: Eq + std::hash::Hash + Clone,
    StreamType: Clone,
    const STREAM_SIZE: usize,
> {
    stream_buffer: HashMap<Parameter, StreamBuffer<StreamType, STREAM_SIZE>>,
}

impl<Parameter: Eq + std::hash::Hash + Clone, StreamType: Clone, const STREAM_SIZE: usize>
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum StreamReference {
    Lat,
    Lon,
    Intruder_id,
    Intruder_lat,
    Intruder_lon,
    Mytrigger1,
    Mytrigger2,
    Mytrigger3,
    Mytrigger4,
    Mytrigger5,
    Mytrigger6,
    Mytrigger7,
    Mytrigger8,
    Intruder_pos(u64),
    Distance(u64),
    Closer(u64),
    Mytrigger(u64),
}
#[derive(Debug, Clone, PartialEq, Eq, Ord, PartialOrd)]
enum Deadline {
    Static1000,
    Dynamic1000(Vec<StreamReference>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    time: std::time::Duration,
    deadline: Deadline,
}
impl State {
    fn new_after(deadline: Deadline, time: std::time::Duration) -> Self {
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
struct Queue {
    heap: std::collections::BinaryHeap<State>,
}
impl Queue {
    fn new(start_time: std::time::Duration) -> Self {
        Self {
            heap: std::collections::BinaryHeap::from(vec![State {
                time: start_time + Duration::new(1, 0),
                deadline: Deadline::Static1000,
            }]),
        }
    }
}
impl Queue {
    fn pop(&mut self) -> Option<State> {
        self.heap.pop()
    }
}
impl Queue {
    fn push(&mut self, state: State) -> () {
        self.heap.push(state)
    }
}
impl Queue {
    fn collect_and_add(
        &mut self,
        mut spawned_streams: Vec<Deadline>,
        time: std::time::Duration,
    ) -> () {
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
        self.heap.extend(
            deadlines
                .into_iter()
                .map(|deadline| State::new_after(deadline, time)),
        )
    }
}
impl Queue {
    fn remove(&mut self, closed_streams: Vec<StreamReference>) -> () {
        if !closed_streams.is_empty() {
            self.heap = self
                .heap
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
                .collect()
        }
    }
}
impl Queue {
    fn next(&mut self, end: std::time::Duration, inclusive: bool) -> Option<InternalEvent> {
        let mut current: Option<InternalEvent> = None;
        while let Some(state) = self.pop() {
            if (!inclusive && state.time >= end) || state.time > end {
                self.push(state);
                return current;
            }
            if let Some(current_event) = &current {
                if state.time > current_event.time {
                    self.push(state);
                    return current;
                }
            }
            let State { time, deadline } = state;
            let current_event = current.get_or_insert_with(|| InternalEvent::empty(state.time));
            match &deadline {
                Deadline::Dynamic1000(v) => current_event.dynamic1000.extend(v),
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
impl Monitor {
    fn clear(&mut self) -> Result<(), MonitorError> {
        let spawned: Vec<_> = std::mem::take(self.spawned.as_mut());
        let closed: Vec<StreamReference> = std::mem::take(self.closed.as_mut());
        for &sr in closed.iter() {
            match sr {
                StreamReference::Intruder_pos(p) => {
                    self.streammemory.intruder_pos.close(p)?;
                }
                StreamReference::Distance(p) => {
                    self.streammemory.distance.close(p)?;
                }
                StreamReference::Closer(p) => {
                    self.streammemory.closer.close(p)?;
                }
                StreamReference::Mytrigger(p) => {
                    self.streammemory.mytrigger.close(p)?;
                }
                _ => unreachable!(),
            }
        }
        self.queue.collect_and_add(spawned, self.time);
        self.queue.remove(closed);
        Ok(())
    }
}
struct WindowsMemory {
    sliding0: ParameterizedSlidingWindowBuffer<ConjunctionAggregation, u64, 5, true>,
}
impl WindowsMemory {
    fn new(start_time: std::time::Duration) -> Self {
        Self {
            sliding0: ParameterizedSlidingWindowBuffer::new(Duration::new(1, 0)),
        }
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
    fn current_bucket(&self) -> usize;
    fn index(&self, ts: Duration) -> i32;
    fn start_time(&self) -> Duration;
    fn bucket_duration(&self) -> Duration;

    fn get_value(&mut self, time: Duration) -> Option<AggregationFunction::ResultType> {
        if WAIT && time < self.start_time() + (self.bucket_duration() * NUM_BUCKETS as u32) {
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
                    .reduce(|b1, b2| AggregationFunction::aggregate(b2, b1))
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
    start_time: Duration,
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
            start_time,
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
        self.current = (self.current + NUM_BUCKETS - index) % NUM_BUCKETS;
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
            debug_assert_eq!(self.current, 0);
            self.buckets
                .get_mut(1)
                .map(|v| *v = AggregationFunction::map(new_value, time));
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

    fn current_bucket(&self) -> usize {
        self.current
    }

    fn start_time(&self) -> Duration {
        self.start_time
    }
    fn bucket_duration(&self) -> Duration {
        self.bucket_size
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
    ) -> Option<&mut SlidingWindowBuffer<AggregationFunction, NUM_BUCKETS, WAIT>> {
        self.windows.get_mut(parameter)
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

pub struct Event {
    intruder_lon: Option<f64>,
    lat: Option<f64>,
    intruder_id: Option<u64>,
    intruder_lat: Option<f64>,
    lon: Option<f64>,
}
struct InternalEvent {
    lat: Option<f64>,
    lon: Option<f64>,
    intruder_id: Option<u64>,
    intruder_lat: Option<f64>,
    intruder_lon: Option<f64>,
    static1000: bool,
    dynamic1000: Vec<StreamReference>,
    time: std::time::Duration,
}
impl InternalEvent {
    fn from_event(time: std::time::Duration, event: Event) -> InternalEvent {
        Self {
            lat: event.lat,
            lon: event.lon,
            intruder_id: event.intruder_id,
            intruder_lat: event.intruder_lat,
            intruder_lon: event.intruder_lon,
            static1000: false,
            dynamic1000: Vec::new(),
            time: time,
        }
    }
}
impl InternalEvent {
    fn empty(time: std::time::Duration) -> Self {
        Self {
            lat: None,
            lon: None,
            intruder_id: None,
            intruder_lat: None,
            intruder_lon: None,
            static1000: false,
            dynamic1000: Vec::new(),
            time: time,
        }
    }
}
pub struct Verdict {
    mytrigger1: Option<i64>,
    mytrigger2: Option<i64>,
    mytrigger3: Option<i64>,
    mytrigger4: Option<i64>,
    mytrigger5: Option<i64>,
    mytrigger6: Option<i64>,
    mytrigger7: Option<i64>,
    mytrigger8: Option<i64>,
    intruder_pos: std::collections::HashMap<u64, (f64, f64)>,
    distance: std::collections::HashMap<u64, f64>,
    closer: std::collections::HashMap<u64, bool>,
    mytrigger: std::collections::HashMap<u64, i64>,
    time: std::time::Duration,
}
impl Verdict {
    fn new(monitor: &mut Monitor) -> Result<Verdict, MonitorError> {
        Ok(Self {
            mytrigger1: monitor.mytrigger1_get()?,
            mytrigger2: monitor.mytrigger2_get()?,
            mytrigger3: monitor.mytrigger3_get()?,
            mytrigger4: monitor.mytrigger4_get()?,
            mytrigger5: monitor.mytrigger5_get()?,
            mytrigger6: monitor.mytrigger6_get()?,
            mytrigger7: monitor.mytrigger7_get()?,
            mytrigger8: monitor.mytrigger8_get()?,
            intruder_pos: monitor.streammemory.intruder_pos.fresh_instances()?,
            distance: monitor.streammemory.distance.fresh_instances()?,
            closer: monitor.streammemory.closer.fresh_instances()?,
            mytrigger: monitor.streammemory.mytrigger.fresh_instances()?,
            time: monitor.time,
        })
    }
}

impl Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{},",
            self.mytrigger1
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            self.mytrigger2
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            self.mytrigger3
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            self.mytrigger4
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            self.mytrigger5
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            self.mytrigger6
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            self.mytrigger7
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            self.mytrigger8
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "#".into())
        )?;
        write!(
            f,
            "{},",
            if self.intruder_pos.is_empty() {
                "#"
            } else {
                "!"
            }
        );
        write!(f, "{},", if self.distance.is_empty() { "#" } else { "!" });
        write!(f, "{},", if self.closer.is_empty() { "#" } else { "!" });
        write!(f, "{},", if self.mytrigger.is_empty() { "#" } else { "!" });
        writeln!(f, "{}", self.time.as_secs_f64())
    }
}
impl Verdict {
    fn header() -> () {
        println!("mytrigger1,mytrigger2,mytrigger3,mytrigger4,mytrigger5,mytrigger6,mytrigger7,mytrigger8,intruder_pos,distance,closer,mytrigger,time");
    }
}
impl Monitor {
    fn expr_0(&mut self, id: u64) -> Result<bool, MonitorError> {
        Ok((id == self.intruder_id()?))
    }
}
impl Monitor {
    fn expr_1(&mut self, id: u64) -> Result<bool, MonitorError> {
        Ok((id == self.intruder_id()?))
    }
}
impl Monitor {
    fn expr_2(&mut self, id: u64) -> Result<bool, MonitorError> {
        Ok((id == self.intruder_id()?))
    }
}
impl Monitor {
    fn expr_3(&mut self) -> Result<bool, MonitorError> {
        Ok((self.distance_hold(self.intruder_id()?)?.unwrap_or(1f64) < 0.1f64))
    }
}
impl Monitor {
    fn expr_4(&mut self, id: u64) -> Result<bool, MonitorError> {
        Ok(self
            .windowsmemory
            .sliding0
            .get_window(&id)
            .unwrap()
            .get_value(self.time)
            .unwrap_or_else(|| false))
    }
}
impl Monitor {
    fn clear_activations(&mut self) -> () {
        self.streammemory.lat.clear_activation();
        self.streammemory.lon.clear_activation();
        self.streammemory.intruder_id.clear_activation();
        self.streammemory.intruder_lat.clear_activation();
        self.streammemory.intruder_lon.clear_activation();
        self.streammemory.mytrigger1.clear_activation();
        self.streammemory.mytrigger2.clear_activation();
        self.streammemory.mytrigger3.clear_activation();
        self.streammemory.mytrigger4.clear_activation();
        self.streammemory.mytrigger5.clear_activation();
        self.streammemory.mytrigger6.clear_activation();
        self.streammemory.mytrigger7.clear_activation();
        self.streammemory.mytrigger8.clear_activation();
        self.streammemory.intruder_pos.clear_activation();
        self.streammemory.distance.clear_activation();
        self.streammemory.closer.clear_activation();
        self.streammemory.mytrigger.clear_activation();
    }
}
impl Monitor {
    fn cycle(&mut self, internalevent: InternalEvent) -> Result<Verdict, MonitorError> {
        self.time = internalevent.time;
        if internalevent.lat.is_some() {
            self.streammemory.lat.shift();
            self.eval_lat(
                internalevent
                    .lat
                    .expect("Checked the existence with the guard"),
            )?;
        }
        if internalevent.lon.is_some() {
            self.streammemory.lon.shift();
            self.eval_lon(
                internalevent
                    .lon
                    .expect("Checked the existence with the guard"),
            )?;
        }
        if internalevent.intruder_id.is_some() {
            self.streammemory.intruder_id.shift();
            self.eval_intruder_id(
                internalevent
                    .intruder_id
                    .expect("Checked the existence with the guard"),
            )?;
        }
        if internalevent.intruder_lat.is_some() {
            self.streammemory.intruder_lat.shift();
            self.eval_intruder_lat(
                internalevent
                    .intruder_lat
                    .expect("Checked the existence with the guard"),
            )?;
        }
        if internalevent.intruder_lon.is_some() {
            self.streammemory.intruder_lon.shift();
            self.eval_intruder_lon(
                internalevent
                    .intruder_lon
                    .expect("Checked the existence with the guard"),
            )?;
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger1.shift();
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger2.shift();
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger3.shift();
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger4.shift();
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger5.shift();
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger6.shift();
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger7.shift();
        }
        if internalevent.static1000 {
            self.streammemory.mytrigger8.shift();
        }
        if internalevent.intruder_id.is_some() {
            let p0 = self.intruder_id()?;
            if !self.streammemory.intruder_pos.is_alive(&p0) {
                self.streammemory.intruder_pos.spawn(p0)?;
            }
        }
        if internalevent.intruder_id.is_some() {
            let p0 = self.intruder_id()?;
            if !self.streammemory.distance.is_alive(&p0) {
                self.streammemory.distance.spawn(p0)?;
            }
        }
        if internalevent.intruder_id.is_some() {
            let p0 = self.intruder_id()?;
            if !self.streammemory.closer.is_alive(&p0) {
                self.streammemory.closer.spawn(p0)?;
            }
        }
        for p0 in self.streammemory.intruder_pos.alive_parameters() {
            if (((internalevent.intruder_id.is_some() && internalevent.intruder_lat.is_some())
                && internalevent.intruder_lon.is_some())
                && self.expr_0(p0)?)
            {
                self.streammemory
                    .intruder_pos
                    .get_instance_mut(&p0)
                    .expect("Cannot happen! Checked by RTLola Typechecker")
                    .shift();
            }
        }
        for p0 in self.streammemory.distance.alive_parameters() {
            if (((internalevent.intruder_id.is_some() && internalevent.intruder_lat.is_some())
                && internalevent.intruder_lon.is_some())
                && self.expr_1(p0)?)
            {
                self.streammemory
                    .distance
                    .get_instance_mut(&p0)
                    .expect("Cannot happen! Checked by RTLola Typechecker")
                    .shift();
            }
        }
        for p0 in self.streammemory.closer.alive_parameters() {
            if (((internalevent.intruder_id.is_some() && internalevent.intruder_lat.is_some())
                && internalevent.intruder_lon.is_some())
                && self.expr_2(p0)?)
            {
                self.streammemory
                    .closer
                    .get_instance_mut(&p0)
                    .expect("Cannot happen! Checked by RTLola Typechecker")
                    .shift();
            }
        }
        for p0 in self.streammemory.intruder_pos.alive_parameters() {
            if (((internalevent.intruder_id.is_some() && internalevent.intruder_lat.is_some())
                && internalevent.intruder_lon.is_some())
                && self.expr_0(p0)?)
            {
                self.eval_intruder_pos_0(p0)?;
            }
        }
        for p0 in self.streammemory.distance.alive_parameters() {
            if (((internalevent.intruder_id.is_some() && internalevent.intruder_lat.is_some())
                && internalevent.intruder_lon.is_some())
                && self.expr_1(p0)?)
            {
                self.eval_distance_0(p0)?;
            }
        }
        for p0 in self.streammemory.closer.alive_parameters() {
            if (((internalevent.intruder_id.is_some() && internalevent.intruder_lat.is_some())
                && internalevent.intruder_lon.is_some())
                && self.expr_2(p0)?)
            {
                self.eval_closer_0(p0)?;
            }
        }
        if (internalevent.intruder_id.is_some() && self.expr_3()?) {
            let p0 = self.intruder_id()?;
            if !self.streammemory.mytrigger.is_alive(&p0) {
                self.streammemory.mytrigger.spawn(p0)?;
                self.spawned
                    .push(Deadline::Dynamic1000(vec![StreamReference::Mytrigger(p0)]));
                self.windowsmemory.sliding0.spawn_window(p0, self.time);
            }
        }
        for p0 in self.streammemory.mytrigger.alive_parameters() {
            if (internalevent
                .dynamic1000
                .contains(&StreamReference::Mytrigger(p0))
                && self.expr_4(p0)?)
            {
                self.streammemory
                    .mytrigger
                    .get_instance_mut(&p0)
                    .expect("Cannot happen! Checked by RTLola Typechecker")
                    .shift();
            }
        }
        for p0 in self.streammemory.mytrigger.alive_parameters() {
            if (internalevent
                .dynamic1000
                .contains(&StreamReference::Mytrigger(p0))
                && self.expr_4(p0)?)
            {
                self.eval_mytrigger_0(p0)?;
            }
        }
        if internalevent.static1000 {
            self.eval_mytrigger1_0()?;
        }
        if internalevent.static1000 {
            self.eval_mytrigger2_0()?;
        }
        if internalevent.static1000 {
            self.eval_mytrigger3_0()?;
        }
        if internalevent.static1000 {
            self.eval_mytrigger4_0()?;
        }
        if internalevent.static1000 {
            self.eval_mytrigger5_0()?;
        }
        if internalevent.static1000 {
            self.eval_mytrigger6_0()?;
        }
        if internalevent.static1000 {
            self.eval_mytrigger7_0()?;
        }
        if internalevent.static1000 {
            self.eval_mytrigger8_0()?;
        }
        let verdict = Verdict::new(self)?;
        self.clear();
        self.clear_activations();
        Ok(verdict)
    }
}
impl Monitor {
    pub(crate) fn intruder_id(&self) -> Result<u64, MonitorError> {
        Ok(self
            .streammemory
            .intruder_id
            .get(0)?
            .cloned()
            .expect("sync access"))
    }
}
impl Monitor {
    pub(crate) fn intruder_lat(&self) -> Result<f64, MonitorError> {
        Ok(self
            .streammemory
            .intruder_lat
            .get(0)?
            .cloned()
            .expect("sync access"))
    }
}
impl Monitor {
    pub(crate) fn intruder_lon(&self) -> Result<f64, MonitorError> {
        Ok(self
            .streammemory
            .intruder_lon
            .get(0)?
            .cloned()
            .expect("sync access"))
    }
}
impl Monitor {
    pub(crate) fn intruder_pos(&self, id: u64) -> Result<(f64, f64), MonitorError> {
        Ok(self
            .streammemory
            .intruder_pos
            .get_instance(&id)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "intruder_pos",
                instance: format!("{:?}", (id)),
            })?
            .get(0)?
            .cloned()
            .expect("sync access"))
    }
}
impl Monitor {
    pub(crate) fn distance(&self, id: u64) -> Result<f64, MonitorError> {
        Ok(self
            .streammemory
            .distance
            .get_instance(&id)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "distance",
                instance: format!("{:?}", (id)),
            })?
            .get(0)?
            .cloned()
            .expect("sync access"))
    }
}
impl Monitor {
    pub(crate) fn distance_offset(
        &self,
        offset: usize,
        id: u64,
    ) -> Result<Option<f64>, MonitorError> {
        Ok(self
            .streammemory
            .distance
            .get_instance(&id)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "distance",
                instance: format!("{:?}", (id)),
            })?
            .get(offset)?
            .cloned())
    }
}
impl Monitor {
    pub(crate) fn mytrigger_offset(
        &self,
        offset: usize,
        id: u64,
    ) -> Result<Option<i64>, MonitorError> {
        Ok(self
            .streammemory
            .mytrigger
            .get_instance(&id)
            .ok_or_else(|| MonitorError::InstanceNotFound {
                stream: "mytrigger",
                instance: format!("{:?}", (id)),
            })?
            .get(offset)?
            .cloned())
    }
}
impl Monitor {
    pub(crate) fn lat_hold(&self) -> Result<Option<f64>, MonitorError> {
        Ok(self.streammemory.lat.get(0)?.cloned())
    }
}
impl Monitor {
    pub(crate) fn lon_hold(&self) -> Result<Option<f64>, MonitorError> {
        Ok(self.streammemory.lon.get(0)?.cloned())
    }
}
impl Monitor {
    pub(crate) fn distance_hold(&self, id: u64) -> Result<Option<f64>, MonitorError> {
        Ok(self
            .streammemory
            .distance
            .get_instance(&id)
            .map(|i| i.get(0))
            .transpose()?
            .flatten()
            .cloned())
    }
}
impl Monitor {
    pub(crate) fn mytrigger_hold(&self, id: u64) -> Result<Option<i64>, MonitorError> {
        Ok(self
            .streammemory
            .mytrigger
            .get_instance(&id)
            .map(|i| i.get(0))
            .transpose()?
            .flatten()
            .cloned())
    }
}
impl Monitor {
    pub(crate) fn mytrigger1_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger1.is_fresh() {
            self.streammemory.mytrigger1.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn mytrigger2_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger2.is_fresh() {
            self.streammemory.mytrigger2.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn mytrigger3_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger3.is_fresh() {
            self.streammemory.mytrigger3.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn mytrigger4_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger4.is_fresh() {
            self.streammemory.mytrigger4.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn mytrigger5_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger5.is_fresh() {
            self.streammemory.mytrigger5.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn mytrigger6_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger6.is_fresh() {
            self.streammemory.mytrigger6.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn mytrigger7_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger7.is_fresh() {
            self.streammemory.mytrigger7.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn mytrigger8_get(&self) -> Result<Option<i64>, MonitorError> {
        Ok(if self.streammemory.mytrigger8.is_fresh() {
            self.streammemory.mytrigger8.get(0)?.cloned()
        } else {
            None
        })
    }
}
impl Monitor {
    pub(crate) fn eval_lat(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.streammemory.lat.update(new_value)
    }
}
impl Monitor {
    pub(crate) fn eval_lon(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.streammemory.lon.update(new_value)
    }
}
impl Monitor {
    pub(crate) fn eval_intruder_id(&mut self, new_value: u64) -> Result<(), MonitorError> {
        self.streammemory.intruder_id.update(new_value)
    }
}
impl Monitor {
    pub(crate) fn eval_intruder_lat(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.streammemory.intruder_lat.update(new_value)
    }
}
impl Monitor {
    pub(crate) fn eval_intruder_lon(&mut self, new_value: f64) -> Result<(), MonitorError> {
        self.streammemory.intruder_lon.update(new_value)
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger1_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(1)?.unwrap_or(0);
        self.streammemory.mytrigger1.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger1_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(1)?.unwrap_or(0);
        self.streammemory.mytrigger1.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger2_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(2)?.unwrap_or(0);
        self.streammemory.mytrigger2.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger2_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(2)?.unwrap_or(0);
        self.streammemory.mytrigger2.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger3_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(3)?.unwrap_or(0);
        self.streammemory.mytrigger3.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger3_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(3)?.unwrap_or(0);
        self.streammemory.mytrigger3.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger4_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(4)?.unwrap_or(0);
        self.streammemory.mytrigger4.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger4_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(4)?.unwrap_or(0);
        self.streammemory.mytrigger4.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger5_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(5)?.unwrap_or(0);
        self.streammemory.mytrigger5.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger5_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(5)?.unwrap_or(0);
        self.streammemory.mytrigger5.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger6_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(6)?.unwrap_or(0);
        self.streammemory.mytrigger6.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger6_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(6)?.unwrap_or(0);
        self.streammemory.mytrigger6.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger7_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(7)?.unwrap_or(0);
        self.streammemory.mytrigger7.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger7_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(7)?.unwrap_or(0);
        self.streammemory.mytrigger7.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger8_0(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(8)?.unwrap_or(0);
        self.streammemory.mytrigger8.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger8_1(&mut self) -> Result<(), MonitorError> {
        let new_value = self.mytrigger_hold(8)?.unwrap_or(0);
        self.streammemory.mytrigger8.update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_intruder_pos_0(&mut self, id: u64) -> Result<(), MonitorError> {
        let new_value = (self.intruder_lat()?, self.intruder_lon()?);
        self.streammemory
            .intruder_pos
            .get_instance_mut(&id)
            .expect("Cannot happen! Checked by RTLola Typechecker")
            .update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_intruder_pos_1(&mut self, id: u64) -> Result<(), MonitorError> {
        let new_value = (self.intruder_lat()?, self.intruder_lon()?);
        self.streammemory
            .intruder_pos
            .get_instance_mut(&id)
            .expect("Cannot happen! Checked by RTLola Typechecker")
            .update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_distance_0(&mut self, id: u64) -> Result<(), MonitorError> {
        let new_value = ((self.intruder_pos(id)?.0 - self.lat_hold()?.unwrap_or(0f64)).powf(2f64)
            + (self.intruder_pos(id)?.1 - self.lon_hold()?.unwrap_or(0f64)).powf(2f64))
        .sqrt();
        self.streammemory
            .distance
            .get_instance_mut(&id)
            .expect("Cannot happen! Checked by RTLola Typechecker")
            .update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_distance_1(&mut self, id: u64) -> Result<(), MonitorError> {
        let new_value = ((self.intruder_pos(id)?.0 - self.lat_hold()?.unwrap_or(0f64)).powf(2f64)
            + (self.intruder_pos(id)?.1 - self.lon_hold()?.unwrap_or(0f64)).powf(2f64))
        .sqrt();
        self.streammemory
            .distance
            .get_instance_mut(&id)
            .expect("Cannot happen! Checked by RTLola Typechecker")
            .update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_closer_0(&mut self, id: u64) -> Result<(), MonitorError> {
        let new_value =
            (self.distance_offset(1, id)?.unwrap_or(self.distance(id)?) >= self.distance(id)?);
        self.windowsmemory
            .sliding0
            .get_window(&id)
            .map(|w| w.accept_value(self.time, new_value));
        self.streammemory
            .closer
            .get_instance_mut(&id)
            .expect("Cannot happen! Checked by RTLola Typechecker")
            .update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger_0(&mut self, id: u64) -> Result<(), MonitorError> {
        let new_value = (self.mytrigger_offset(1, id)?.unwrap_or(0) + 1);
        self.streammemory
            .mytrigger
            .get_instance_mut(&id)
            .expect("Cannot happen! Checked by RTLola Typechecker")
            .update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub(crate) fn eval_mytrigger_1(&mut self, id: u64) -> Result<(), MonitorError> {
        let new_value = (self.mytrigger_offset(1, id)?.unwrap_or(0) + 1);
        self.streammemory
            .mytrigger
            .get_instance_mut(&id)
            .expect("Cannot happen! Checked by RTLola Typechecker")
            .update(new_value)?;
        Ok(())
    }
}
impl Monitor {
    pub fn accept_event(
        &mut self,
        event: Event,
        time: std::time::Duration,
    ) -> Result<Vec<Verdict>, MonitorError> {
        let event = InternalEvent::from_event(time, event);
        let mut verdicts = self.accept_time(time)?;
        verdicts.push(self.cycle(event)?);
        Ok(verdicts)
    }
}
impl Monitor {
    pub fn accept_time(&mut self, time: std::time::Duration) -> Result<Vec<Verdict>, MonitorError> {
        let mut verdicts = Vec::new();
        while let Some(timed_event) = self.queue.next(time, false) {
            let verdict = self.cycle(timed_event)?;
            verdicts.push(verdict)
        }
        return Ok(verdicts);
    }
}
impl Monitor {
    pub fn close(&mut self, time: std::time::Duration) -> Result<Vec<Verdict>, MonitorError> {
        let mut verdicts = Vec::new();
        while let Some(timed_event) = self.queue.next(time, true) {
            let verdict = self.cycle(timed_event)?;
            verdicts.push(verdict)
        }
        return Ok(verdicts);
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
    Verdict::header();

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
