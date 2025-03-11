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
}
