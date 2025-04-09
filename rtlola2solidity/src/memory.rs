use std::fmt::Write;
use streamir_lib::ir::{
    memory::{Parameter, StreamBuffer, StreamMemory},
    StreamReference,
};

use crate::SolidityFormatter;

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
            StreamMemory::NoMemory => todo!(),
            StreamMemory::Static(stream_buffer) => todo!(),
            StreamMemory::Dynamic {
                buffer,
                has_spawn,
                has_close,
            } => todo!(),
            StreamMemory::Instances { buffer, parameter } => todo!(),
        }
    }

    // pub(crate) fn access_buffer_value(&self, sr: StreamReference, offset: &str) -> ProgramCode<Self> {
    //     let memory = self.lir().stream_memory(sr);
    //     let name = self.lir().name(sr);
    //     match &memory.kind {
    //         rtlola_compiler::lir::StreamMemoryKind::NoMemory => code_format!("{name}"), //look in stack memory
    //         rtlola_compiler::lir::StreamMemoryKind::StaticBuffer(k)
    //         | rtlola_compiler::lir::StreamMemoryKind::DynamicBuffer { kind: k, .. } => {
    //             match k {
    //                 BufferMemoryKind::LastValue => code_format!("{name}_buffer"),
    //                 BufferMemoryKind::Bounded { bound } => {
    //                     code_format!("{name}_buffer[({name}_current + {offset}) % {bound}]")
    //                 },
    //                 BufferMemoryKind::Unbounded => panic!("unsupported"),
    //             }
    //         },
    //         rtlola_compiler::lir::StreamMemoryKind::Instances { instance_buffer: k, .. } => {
    //             let param_access = self.param_access(sr);
    //             match k {
    //                 BufferMemoryKind::LastValue => code_format!("{name}_buffer{param_access}.{name}_buffer"),
    //                 BufferMemoryKind::Bounded { bound } => {
    //                     code_format!("{name}_buffer{param_access}.{name}_buffer[({name}_buffer{param_access}.{name}_current + {offset}) % {bound}]")
    //                 },
    //                 BufferMemoryKind::Unbounded => panic!("unsupported"),
    //             }
    //         },
    //     }
    // }
}
