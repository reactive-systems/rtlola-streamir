use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use streamir_lib::ir::memory::{Memory as IrMemory, StreamMemory};
use streamir_lib::ir::{
    InputReference, OutputReference, StreamIr, StreamReference, WindowReference,
};

use crate::closuregen::EvaluationContext;
use crate::value::Value;
use crate::Time;

pub(crate) type Instance = Vec<Value>;

#[derive(Debug)]
pub(crate) struct InstanceBuffer {
    buffer: VecDeque<Value>,
    memory_bound: usize,
}

impl InstanceBuffer {
    fn new(capacity: usize) -> Self {
        Self {
            buffer: VecDeque::with_capacity(capacity),
            memory_bound: capacity,
        }
    }

    #[inline]
    fn replace_value(&mut self, value: Value) {
        match self.buffer.get_mut(0) {
            Some(item) => *item = value,
            None => self.buffer.push_front(value),
        }
    }

    #[inline]
    fn push_value(&mut self) {
        if self.buffer.len() == self.memory_bound {
            self.buffer.pop_back();
        }
        self.buffer.push_front(Value::None);
    }

    #[inline]
    pub(crate) fn get_value(&self, offset: u32) -> Value {
        self.buffer
            .get(offset as usize)
            .cloned()
            .unwrap_or(Value::None)
    }
}

#[derive(Debug)]
pub(crate) enum StreamBuffer {
    SingleValue(Value),
    Static(InstanceBuffer),
    Dynamic {
        buffer: Option<InstanceBuffer>,
        memory_bound: usize,
    },
    Instances {
        instances: HashMap<Rc<Instance>, InstanceBuffer>,
        alive_instances: HashSet<Rc<Instance>>,
        memory_bound: usize,
    },
}

impl From<&IrMemory> for StreamBuffer {
    fn from(value: &IrMemory) -> Self {
        // match &value.buffer {
        // StreamMemory::NoMemory | StreamMemory::Static(StreamBuffer::LastValue) => {
        //     StreamBuffer::SingleValue(Value::None)
        // }
        // StreamMemory::Static(StreamBuffer::Bounded { bound }) => {
        //     StreamBuffer::Static(InstanceBuffer::new(*bound as usize))
        // }
        // StreamMemory::StaticBuffer(StreamBuffer::Unbounded) => {
        //     panic!()
        // }
        // StreamMemory::DynamicBuffer { kind: _, spawned } => {
        //     let memory_bound = value.bound().unwrap() as usize;
        //     StreamBuffer::Dynamic {
        //         buffer: spawned.then_some(InstanceBuffer::new(memory_bound)),
        //         memory_bound,
        //     }
        // }
        // StreamMemory::Instances { buffer, parameter } => {
        //     let memory_bound = value.bound().unwrap() as usize;
        //     StreamBuffer::Instances {
        //         instances: HashMap::new(),
        //         alive_instances: HashSet::new(),
        //         memory_bound,
        //     }
        // }
        // }
        todo!()
    }
}

impl StreamBuffer {
    #[inline]
    fn replace_value(&mut self, value: Value) {
        match self {
            StreamBuffer::SingleValue(buffer) => *buffer = value,
            StreamBuffer::Static(buffer)
            | StreamBuffer::Dynamic {
                buffer: Some(buffer),
                memory_bound: _,
            } => buffer.replace_value(value),
            StreamBuffer::Dynamic { buffer: None, .. } | StreamBuffer::Instances { .. } => {
                unreachable!()
            }
        }
    }

    #[inline]
    fn replace_instance_value(&mut self, instance: &Rc<Instance>, value: Value) {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances {
                instances,
                memory_bound: _,
                alive_instances: _,
            } => instances
                .get_mut(instance)
                .expect("expect intance")
                .replace_value(value),
        }
    }

    #[inline]
    fn push_value(&mut self) {
        match self {
            StreamBuffer::SingleValue(buffer) => *buffer = Value::None,
            StreamBuffer::Static(stream_buffer)
            | StreamBuffer::Dynamic {
                buffer: Some(stream_buffer),
                ..
            } => stream_buffer.push_value(),
            StreamBuffer::Dynamic { buffer: None, .. } | StreamBuffer::Instances { .. } => {
                unreachable!()
            }
        }
    }

    #[inline]
    fn push_instance_value(&mut self, instance: &Rc<Instance>) {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances { instances, .. } => instances
                .get_mut(instance)
                .expect("instance must exist")
                .push_value(),
        }
    }

    #[inline]
    fn get_value(&self, offset: u32) -> Value {
        match self {
            StreamBuffer::SingleValue(value) => value.clone(),
            StreamBuffer::Static(stream_buffer)
            | StreamBuffer::Dynamic {
                buffer: Some(stream_buffer),
                ..
            } => stream_buffer.get_value(offset),
            StreamBuffer::Dynamic { buffer: None, .. } => Value::None,
            StreamBuffer::Instances { .. } => unreachable!(),
        }
    }

    #[inline]
    fn get_instance_value(&self, instance: &Instance, offset: u32) -> Value {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances { instances, .. } => instances
                .get(instance)
                .as_ref()
                .map(|buffer| buffer.get_value(offset))
                .unwrap_or(Value::None),
        }
    }

    #[inline]
    fn spawn_instance(&mut self, instance: Rc<Instance>) -> bool {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances {
                instances,
                memory_bound,
                alive_instances,
            } => {
                if instances.get(&instance).is_none() {
                    instances.insert(instance.clone(), InstanceBuffer::new(*memory_bound));
                    alive_instances.insert(instance);
                    true
                } else {
                    false
                }
            }
        }
    }

    #[inline]
    fn spawn_stream(&mut self) -> bool {
        match self {
            StreamBuffer::Static(_)
            | StreamBuffer::Instances { .. }
            | StreamBuffer::SingleValue(_) => unreachable!(),
            StreamBuffer::Dynamic {
                buffer: buffer @ None,
                memory_bound,
            } => {
                *buffer = Some(InstanceBuffer::new(*memory_bound));
                true
            }
            StreamBuffer::Dynamic {
                buffer: Some(_), ..
            } => false,
        }
    }

    #[inline]
    fn close_instance(&mut self, instance: &Rc<Instance>) {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances {
                instances,
                memory_bound: _,
                alive_instances,
            } => {
                debug_assert!(instances.get(instance).is_some());
                instances.remove(instance);
                alive_instances.remove(instance);
            }
        }
    }

    #[inline]
    fn close_stream(&mut self) {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { buffer: None, .. }
            | StreamBuffer::Instances { .. } => {
                unreachable!()
            }

            StreamBuffer::Dynamic {
                buffer: buffer @ Some(_),
                ..
            } => *buffer = None,
        }
    }

    #[inline]
    pub(crate) fn take_instances(&mut self) -> HashSet<Rc<Instance>> {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances {
                instances: _,
                memory_bound: _,
                alive_instances,
            } => std::mem::take(alive_instances),
        }
    }

    #[inline]
    pub(crate) fn return_instances(&mut self, instances: HashSet<Rc<Instance>>) {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances {
                instances: _,
                memory_bound: _,
                alive_instances,
            } => *alive_instances = instances,
        }
    }

    #[inline]
    fn stream_is_alive(&self) -> bool {
        match self {
            StreamBuffer::SingleValue(_) | StreamBuffer::Static(_) => true,
            StreamBuffer::Dynamic {
                buffer,
                memory_bound: _,
            } => buffer.is_some(),
            StreamBuffer::Instances { .. } => unreachable!(),
        }
    }

    #[inline]
    fn instance_is_alive(&self, instance: &Vec<Value>) -> bool {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances {
                instances,
                memory_bound: _,
                alive_instances: _,
            } => instances.contains_key(instance),
        }
    }

    #[inline]
    fn instances(&self) -> impl Iterator<Item = &Rc<Instance>> + '_ {
        match self {
            StreamBuffer::SingleValue(_)
            | StreamBuffer::Static(_)
            | StreamBuffer::Dynamic { .. } => unreachable!(),
            StreamBuffer::Instances {
                alive_instances, ..
            } => alive_instances.iter(),
        }
    }
}

pub(crate) struct Memory {
    inputs: Vec<StreamBuffer>,
    outputs: Vec<StreamBuffer>,
    // pub(crate) sliding_windows: Vec<Box<dyn SlidingWindowTrait>>,
    // pub(crate) instanced_sliding_windows: Vec<HashMap<Rc<Instance>, Box<dyn SlidingWindowTrait>>>,
    // instance_windows: Vec<Box<dyn InstanceWindowTrait>>,
}

impl Memory {
    pub(crate) fn shift_input(&mut self, sr: InputReference) {
        self.inputs[sr].push_value()
    }

    pub(crate) fn eval_input(&mut self, sr: InputReference, value: Value) {
        self.inputs[sr].replace_value(value);
    }

    pub(crate) fn shift_output_value(&mut self, sr: OutputReference) {
        self.outputs[sr].push_value()
    }

    pub(crate) fn eval_output_value(&mut self, sr: OutputReference, value: Value) {
        self.outputs[sr].replace_value(value);
    }

    pub(crate) fn shift_output_instance(&mut self, sr: OutputReference, instance: &Rc<Instance>) {
        self.outputs[sr].push_instance_value(instance)
    }

    pub(crate) fn eval_output_instance(
        &mut self,
        sr: OutputReference,
        instance: &Rc<Instance>,
        value: Value,
    ) {
        self.outputs[sr].replace_instance_value(instance, value)
    }

    pub(crate) fn get_input_value(&self, sr: InputReference, offset: u32) -> Value {
        self.inputs[sr].get_value(offset)
    }

    pub(crate) fn get_output_value(&self, sr: OutputReference, offset: u32) -> Value {
        self.outputs[sr].get_value(offset)
    }

    pub(crate) fn get_output_instance_value(
        &self,
        sr: OutputReference,
        instance: &Instance,
        offset: u32,
    ) -> Value {
        self.outputs[sr].get_instance_value(instance, offset)
    }

    pub(crate) fn spawn_instance(&mut self, sr: OutputReference, instance: Rc<Instance>) -> bool {
        self.outputs[sr].spawn_instance(instance)
    }

    pub(crate) fn spawn_stream(&mut self, sr: OutputReference) -> bool {
        self.outputs[sr].spawn_stream()
    }

    pub(crate) fn buffer(&mut self, sr: OutputReference) -> &mut StreamBuffer {
        &mut self.outputs[sr]
    }

    pub(crate) fn stream_is_alive(&self, sr: OutputReference) -> bool {
        self.outputs[sr].stream_is_alive()
    }

    pub(crate) fn instance_is_alive(&self, sr: OutputReference, instance: &Vec<Value>) -> bool {
        self.outputs[sr].instance_is_alive(instance)
    }

    pub(crate) fn close_stream(&mut self, sr: OutputReference) {
        self.outputs[sr].close_stream();
    }

    pub(crate) fn close_instance(&mut self, sr: OutputReference, instance: &Rc<Instance>) {
        self.outputs[sr].close_instance(instance);
    }

    pub(crate) fn sliding_window_accept_value(
        &mut self,
        wref: WindowReference,
        v: Value,
        ts: Time,
    ) {
        // self.sliding_windows[wref.idx()].accept_value(v, ts);
        todo!()
    }

    pub(crate) fn instance_sliding_window_accept_value(
        &mut self,
        wref: WindowReference,
        v: Value,
        instance: &Instance,
        ts: Time,
    ) {
        // if let Some(window) = self.instanced_sliding_windows[wref.idx()].get_mut(instance) {
        //     window.accept_value(v, ts);
        // } // TODO: check what happens if not
        todo!()
    }

    pub(crate) fn sliding_window_get_value(&self, idx: usize, ts: Time) -> Value {
        // self.sliding_windows[idx].get_value(ts)
        todo!()
    }

    pub(crate) fn instance_sliding_window_get_value(
        &self,
        idx: usize,
        instance: &Instance,
        ts: Time,
    ) -> Value {
        // self.instanced_sliding_windows[idx]
        //     .get(instance)
        //     .unwrap()
        //     .get_value(ts)
        todo!()
    }

    pub(crate) fn instance_window_get_value(
        &self,
        idx: usize,
        ctx: &EvaluationContext<'_>,
    ) -> Value {
        // self.instance_windows[idx].get_value(ctx)
        todo!()
    }

    pub(crate) fn instances(&self, idx: usize) -> impl Iterator<Item = &Rc<Instance>> + '_ {
        self.outputs[idx].instances()
    }
}

impl Memory {
    pub(crate) fn new(ir: &StreamIr) -> Self {
        // let mut sliding_windows = Vec::new();
        // let mut instanced_sliding_windows = Vec::new();
        // let mut instance_windows = Vec::new();
        todo!()

        // lir.window_memory.windows().for_each(|w| match &w.kind {
        //     WindowKind::Sliding { .. } => {
        //         sliding_windows.push(sliding_window_from_window(w, Duration::new(0, 0)));
        //         instanced_sliding_windows.push(HashMap::new())
        //     }
        //     rtlola_compiler::lir::WindowMemoryKind::Discrete { .. } => unimplemented!(),
        //     rtlola_compiler::lir::WindowMemoryKind::Instances { .. } => {
        //         instance_windows.push(instance_window_from_window(w))
        //     }
        // });
        // Self {
        //     inputs: lir
        //         .mir
        //         .input_refs()
        //         .map(|sr| StreamBuffer::from(lir.stream_memory(StreamReference::In(sr))))
        //         .collect(),
        //     outputs: lir
        //         .mir
        //         .output_refs()
        //         .map(|sr| StreamBuffer::from(lir.stream_memory(StreamReference::Out(sr))))
        //         .collect(),
        //     sliding_windows,
        //     instanced_sliding_windows,
        //     instance_windows,
        // }
    }
}
