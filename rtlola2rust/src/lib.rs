mod constructs;
mod expressions;
mod guards;
mod io;
mod memory;
mod names;
mod statements;
mod types;

use std::{collections::HashMap, path::PathBuf, sync::Mutex};

use constructs::RustType;
use itertools::Itertools;
use statements::CycleFunction;
use streamir_lib::{
    formatter::{
        files::{ConstructStore, ConstructWriteError, FilesFormatter},
        StreamIrFormatter,
    },
    ir::{
        memory::{Memory, Parameter, StreamMemory},
        StreamIr, StreamReference, Type,
    },
};

pub struct RustFormatter {
    sr2name: HashMap<StreamReference, String>,
    sr2ty: HashMap<StreamReference, Type>,
    sr2parameters: HashMap<StreamReference, Vec<Parameter>>,
    sr2memory: HashMap<StreamReference, StreamMemory>,
    construct_store: ConstructStore<Self>,
    output_folder: PathBuf,
    // for each expression we generate a separate function
    // this counter is incremented for each expression that is generated
    expr_counter: Mutex<usize>,
}

impl StreamIrFormatter for RustFormatter {
    type Return = Result<(), ConstructWriteError>;

    fn id(&self) -> String {
        "rust-formatter".into()
    }

    fn format(self, ir: streamir_lib::ir::StreamIr) -> Self::Return {
        let StreamIr { stmt, .. } = ir;
        let cycle_function = CycleFunction(stmt);
        let _ = self.call_function(self.main_file(), cycle_function, Vec::new());
        self.generate_files()
    }
}

impl RustFormatter {
    pub fn new(ir: &streamir_lib::ir::StreamIr, output_folder: PathBuf) -> Self {
        let (sr2name, sr2ty, sr2parameters, sr2memory) = ir
            .sr2memory
            .iter()
            .map(|(sr, m)| {
                let Memory { buffer, ty, name } = m;
                (
                    (*sr, name.clone()),
                    (*sr, ty.clone()),
                    (*sr, m.parameters().unwrap_or(&[]).to_owned()),
                    (*sr, buffer.clone()),
                )
            })
            .multiunzip();
        Self {
            sr2name,
            sr2ty,
            sr2parameters,
            sr2memory,
            construct_store: ConstructStore::default(),
            output_folder,
            expr_counter: Mutex::new(0),
        }
    }

    pub(crate) fn streams(&self) -> impl Iterator<Item = StreamReference> + '_ {
        self.sr2name.keys().sorted().copied()
    }

    pub(crate) fn stream_type(&self, sr: StreamReference) -> RustType {
        self.sr2ty[&sr].clone().into()
    }

    pub(crate) fn stream_memory(&self, sr: StreamReference) -> &StreamMemory {
        &self.sr2memory[&sr]
    }

    pub(crate) fn stream_parameter(&self, sr: StreamReference) -> &[Parameter] {
        &self.sr2parameters[&sr]
    }
}
