mod constructs;
mod event;
mod guards;
mod names;
mod statements;
mod types;

use std::{collections::HashMap, path::PathBuf};

use statements::CycleFunction;
use streamir_lib::{
    formatter::{
        files::{ConstructStore, ConstructWriteError, FilesFormatter},
        StreamIrFormatter,
    },
    ir::{StreamIr, StreamReference, Type},
};

pub struct RustFormatter {
    sr2name: HashMap<StreamReference, String>,
    sr2ty: HashMap<StreamReference, Type>,
    construct_store: ConstructStore<Self>,
    output_folder: PathBuf,
}

impl StreamIrFormatter for RustFormatter {
    type Return = Result<(), ConstructWriteError>;

    fn id(&self) -> String {
        "rust-formatter".into()
    }

    fn format(self, ir: streamir_lib::ir::StreamIr) -> Self::Return {
        let StreamIr { stmt, .. } = ir;
        let cycle_function = CycleFunction(stmt);
        let _ = self.call_function(self.main_file(), cycle_function);
        self.generate_files()
    }
}

impl RustFormatter {
    pub fn new(ir: &streamir_lib::ir::StreamIr, output_folder: PathBuf) -> Self {
        Self {
            sr2name: ir
                .sr2memory
                .iter()
                .map(|(sr, m)| (*sr, m.name.clone()))
                .collect(),
            sr2ty: ir
                .sr2memory
                .iter()
                .map(|(sr, m)| (*sr, m.ty.clone()))
                .collect(),
            construct_store: ConstructStore::default(),
            output_folder,
        }
    }
}
