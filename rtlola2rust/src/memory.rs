use streamir_lib::formatter::{
    files::{FilesFormatter, Requirement},
    names::GetStreamName,
};

use crate::{
    constructs::{RequirementKey, RustType, StructDefinition},
    RustFormatter,
};

pub(crate) struct StreamMemoryStruct;

impl StructDefinition for StreamMemoryStruct {
    fn key(&self) -> RequirementKey {
        RequirementKey::StreamMemory
    }

    fn struct_name(&self, _f: &crate::RustFormatter) -> String {
        "StreamMemory".to_string()
    }

    fn fields(&self, f: &crate::RustFormatter) -> Vec<(String, RustType)> {
        f.streams()
            .map(|sr| {
                let m = f.stream_memory(sr);
                let ty = f.stream_type(sr);
                let ty = match m {
                    streamir_lib::ir::memory::StreamMemory::NoMemory => {
                        f.add_requirement(f.main_file(), StreamBufferStruct);
                        StreamBufferStruct::ty(ty, 1, f)
                    }
                    streamir_lib::ir::memory::StreamMemory::Static(stream_buffer) => todo!(),
                    streamir_lib::ir::memory::StreamMemory::Dynamic {
                        buffer,
                        has_spawn,
                        has_close,
                    } => todo!(),
                    streamir_lib::ir::memory::StreamMemory::Instances { buffer, parameter } => {
                        todo!()
                    }
                };
                (f.stream_name(sr), RustType::Other(ty))
            })
            .collect()
    }
}

pub(crate) struct StreamBufferStruct;

impl StreamBufferStruct {
    fn ty(ty: RustType, len: usize, f: &RustFormatter) -> String {
        format!("StreamBuffer<{}, {len}>", f.rust_ty(ty))
    }
}

impl Requirement<RustFormatter> for StreamBufferStruct {
    fn key(&self) -> RequirementKey {
        RequirementKey::StreamBuffer
    }

    fn format(self, formatter: &RustFormatter) -> String {
        "STREAMBUFFER".to_string()
    }
}
