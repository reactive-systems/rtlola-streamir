mod access_functions;
mod constructs;
mod event;
mod expressions;
mod guards;
mod names;
mod statements;
mod types;

use std::{collections::HashMap, path::PathBuf, sync::Mutex};

use statements::CycleFunction;
use streamir_lib::{
    formatter::{
        files::{ConstructStore, ConstructWriteError, FilesFormatter},
        StreamIrFormatter,
    },
    ir::{memory::Parameter, StreamIr, StreamReference, Type},
};

pub struct RustFormatter {
    sr2name: HashMap<StreamReference, String>,
    sr2ty: HashMap<StreamReference, Type>,
    sr2parameters: HashMap<StreamReference, Vec<Parameter>>,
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
            sr2parameters: ir
                .sr2memory
                .iter()
                .map(|(sr, m)| (*sr, m.parameters().unwrap_or(&[]).to_owned()))
                .collect(),
            construct_store: ConstructStore::default(),
            output_folder,
            expr_counter: Mutex::new(0),
        }
    }
}
