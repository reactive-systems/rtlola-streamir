use std::ops::Add;

use super::Type;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Memory {
    pub buffer: StreamMemory,
    pub ty: Type,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StreamMemory {
    NoMemory,
    Static(StreamBuffer),
    Dynamic {
        buffer: StreamBuffer,
        has_spawn: bool,
        has_close: bool,
    },
    Instances {
        buffer: StreamBuffer,
        parameter: Vec<Parameter>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StreamBuffer {
    SingleValue,
    Bounded(usize),
    UnBounded,
}

impl StreamBuffer {
    /// Returns the Memorybound of the Streambuffer. Returns None if the Buffer is unbounded.
    pub fn bound(&self) -> Option<usize> {
        match self {
            StreamBuffer::SingleValue => Some(1),
            StreamBuffer::Bounded(b) => Some(*b),
            StreamBuffer::UnBounded => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Parameter {
    pub name: String,
    pub ty: Type,
}

impl Memory {
    pub(crate) fn parameters(&self) -> Option<&[Parameter]> {
        match &self.buffer {
            StreamMemory::Instances {
                buffer: _,
                parameter,
            } => Some(&parameter),
            _ => None,
        }
    }

    pub(crate) fn num_parameters(&self) -> usize {
        match &self.buffer {
            StreamMemory::Instances {
                buffer: _,
                parameter,
            } => parameter.len(),
            _ => 0,
        }
    }
}

impl StreamMemory {
    pub(crate) fn buffer(&self) -> Option<&StreamBuffer> {
        match self {
            StreamMemory::NoMemory => None,
            StreamMemory::Static(buffer)
            | StreamMemory::Dynamic { buffer, .. }
            | StreamMemory::Instances { buffer, .. } => Some(buffer),
        }
    }
}

impl Add for StreamMemory {
    type Output = StreamMemory;

    fn add(self, rhs: Self) -> Self::Output {
        assert!(self == rhs);
        self
    }
}
