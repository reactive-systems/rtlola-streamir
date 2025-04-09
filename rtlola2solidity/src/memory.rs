use std::fmt::Write;
use streamir_lib::{
    formatter::{files::Requirement, types::TypeFormatter},
    ir::{
        memory::{Parameter, StreamBuffer, StreamMemory},
        StreamReference,
    },
};

use crate::{RequirementKey, SolidityFormatter};

impl SolidityFormatter {
    pub(crate) fn check_buffer_value(&self, sr: StreamReference, offset: &str) -> String {
        let memory = self.stream_memory(sr);
        let name = self.name(sr);
        match memory {
            StreamMemory::NoMemory => "true".into(),
            StreamMemory::Static(buffer) | StreamMemory::Dynamic { buffer, .. } => match buffer {
                StreamBuffer::SingleValue => format!("{name}_valid"),
                StreamBuffer::Bounded(bound) => {
                    format!("{name}_valid[({name}_current + {offset}) % {bound}]")
                }
                StreamBuffer::UnBounded => panic!("unsupported"),
            },
            StreamMemory::Instances { buffer, .. } => {
                let param_access = self.param_access(sr);
                match buffer {
                    StreamBuffer::SingleValue => {
                        format!("{name}_buffer{param_access}.{name}_valid")
                    }
                    StreamBuffer::Bounded(_) => todo!(),
                    StreamBuffer::UnBounded => todo!(),
                }
            }
        }
    }

    pub(crate) fn param_access(&self, sr: StreamReference) -> String {
        self.sr2memory[&sr]
            .parameters()
            .unwrap()
            .iter()
            .map(|Parameter { name, ty: _ }| format!("[{name}]"))
            .collect()
    }

    pub(crate) fn cycle_param_access(&self, sr: StreamReference) -> String {
        self.sr2memory[&sr]
            .parameters()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, _)| format!("[param{i}]"))
            .collect()
    }

    pub(crate) fn set_buffer_value(&self, sr: StreamReference, value: &str) -> String {
        let memory = self.stream_memory(sr);
        let name = self.name(sr);
        match memory {
            StreamMemory::NoMemory => unreachable!(),
            StreamMemory::Static(buffer) | StreamMemory::Dynamic { buffer, .. } => match buffer {
                streamir_lib::ir::memory::StreamBuffer::SingleValue => {
                    format!("{name}_buffer = {value};\n{name}_valid = true;")
                }
                streamir_lib::ir::memory::StreamBuffer::Bounded(_) => format!("{name}_buffer[{name}_current] = {value};\n{name}_valid[{name}_current] = true;"),
                streamir_lib::ir::memory::StreamBuffer::UnBounded => unimplemented!("Unbounded streambuffer not implemented"),
            },
            StreamMemory::Instances { buffer, parameter: _ } => {
                let parameter = self.param_access(sr);
                match buffer {
                    streamir_lib::ir::memory::StreamBuffer::SingleValue => {
                        let mut res = format!("{name}_buffer{parameter}.{name}_buffer = {value};\n");
                        write!(res, "{name}_buffer{parameter}.{name}_valid = true;").unwrap();
                        res
                    }
                    streamir_lib::ir::memory::StreamBuffer::Bounded(_) => {
                        let mut res = format!("{name}_buffer{parameter}.{name}_buffer[{name}_buffer{parameter}.{name}_current] = {value};");
                        write!(res, "\n{name}_buffer{parameter}.{name}_valid[{name}_buffer{parameter}.{name}_current] = true;").unwrap();
                        res
                    },
                    streamir_lib::ir::memory::StreamBuffer::UnBounded => unimplemented!("Unbounded streambuffer not implemented"),
                }
            },
        }
    }

    pub(crate) fn access_buffer_value(&self, sr: StreamReference, offset: &str) -> String {
        let memory = self.stream_memory(sr);
        let name = self.name(sr);
        match memory {
            StreamMemory::NoMemory => name.into(),
            StreamMemory::Static(buffer) | StreamMemory::Dynamic { buffer, .. } => match buffer {
                StreamBuffer::SingleValue => format!("{name}_buffer"),
                StreamBuffer::Bounded(bound) => {
                    format!("{name}_buffer[({name}_current + {offset}) % {bound}]")
                }
                StreamBuffer::UnBounded => panic!("unsupported"),
            },
            StreamMemory::Instances { buffer, .. } => {
                let param_access = self.param_access(sr);
                match buffer {
                StreamBuffer::SingleValue => format!("{name}_buffer{param_access}.{name}_buffer"),
                StreamBuffer::Bounded(bound) => format!("{name}_buffer{param_access}.{name}_buffer[({name}_buffer{param_access}.{name}_current + {offset}) % {bound}]"),
                StreamBuffer::UnBounded => panic!("unsupported")
            }
            }
        }
    }
}

pub(crate) struct Memory(StreamReference);

impl Requirement<SolidityFormatter> for Memory {
    fn key(&self) -> <SolidityFormatter as streamir_lib::formatter::files::FilesFormatter>::Key {
        RequirementKey::Memory(self.0)
    }

    fn file(&self, formatter: &SolidityFormatter) -> std::path::PathBuf {
        formatter.file().into()
    }

    fn format(self, formatter: &SolidityFormatter) -> String {
        let name = formatter.name(self.0);
        match formatter.stream_memory(self.0) {
            StreamMemory::NoMemory => "".into(),
            StreamMemory::Static(buffer) => formatter.format_static_memory(self.0, &buffer),
            StreamMemory::Dynamic { buffer, .. } => format!(
                "{}\n{name}_spawned;",
                formatter.format_static_memory(self.0, buffer)
            ),
            StreamMemory::Instances { buffer, parameter } => {
                todo!()
            }
        }
    }
}

impl SolidityFormatter {
    fn format_static_memory(&self, sr: StreamReference, buffer: &StreamBuffer) -> String {
        let name = self.name(sr);
        match buffer {
            StreamBuffer::SingleValue => format!(
                "{} {name}_buffer;bool {name}_valid;",
                self.ty(self.stream_type(sr).to_owned())
            ),
            StreamBuffer::Bounded(bound) => format!(
                "{}[{bound}] {name}_buffer;bool[{bound}] {name}_valid;uint64 {name}_current;",
                self.ty(self.stream_type(sr).to_owned())
            ),
            StreamBuffer::UnBounded => panic!("unsupported"),
        }
    }
}
