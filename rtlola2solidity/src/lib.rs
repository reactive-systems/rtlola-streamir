mod expressions;
mod functions;
mod guards;
pub mod interface;
mod memory;
mod statements;
mod types;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Mutex,
};

use include_dir::{include_dir, Dir, DirEntry};
use interface::{partial_evaluation, InterfaceConfig};
use itertools::Itertools;
use memory::Memory;
use streamir_lib::{
    formatter::{
        files::{ConstructStore, FilesFormatter},
        StreamIrFormatter,
    },
    ir::{
        memory::{Parameter, StreamMemory},
        Accesses, OutputReference, StreamIr, StreamReference, Type,
    },
};
use tera::Tera;

pub struct SolidityFormatter {
    config: InterfaceConfig,
    tera: Tera,
    contract_name: String,
    streams_with_iteration: HashSet<OutputReference>,
    revert_trigger: bool,
    required_outputs: Mutex<HashSet<StreamReference>>,
    output_idx: Mutex<HashMap<StreamReference, usize>>,
    sr2name: HashMap<StreamReference, String>,
    sr2memory: HashMap<StreamReference, StreamMemory>,
    sr2ty: HashMap<StreamReference, Type>,
    file: PathBuf,
    construct_store: ConstructStore<Self>,
    overwrite: bool,
    accesses: HashMap<StreamReference, Accesses>,
    accessed_by: HashMap<StreamReference, Accesses>,
}

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug)]
pub enum RequirementKey {
    SolidityHeader,
    TupleDefinition(Vec<Type>),
    Memory(StreamReference),
    SpawnFunction(StreamReference),
    CloseFunction(StreamReference),
    EvalFunction(StreamReference, usize),
    ShiftFunction(StreamReference),
    #[allow(dead_code)]
    SyncFunction(StreamReference),
    GetFunction(StreamReference),
    TriggerEvent,
    TriggerFunction(String),
    UnpartialCycle,
    Cycle(String),
    CloseContract,
}

impl SolidityFormatter {
    pub fn new(
        streamir: &StreamIr,
        config: InterfaceConfig,
        contract_name: String,
        revert_trigger: bool,
        file: PathBuf,
        overwrite: bool,
    ) -> Self {
        let mut tera = Tera::default();
        static TEMPLATE_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/templates");

        for entry in TEMPLATE_DIR.find("**/*").unwrap() {
            if let DirEntry::File(template) = entry {
                tera.add_raw_template(
                    template.path().to_str().unwrap(),
                    template.contents_utf8().unwrap(),
                )
                .unwrap();
            }
        }
        let streams_with_iteration = streamir
            .outputs()
            .filter(|sr| streamir.stmt.contains_interate(*sr))
            .collect();
        let (sr2name, sr2ty) = streamir
            .sr2memory
            .iter()
            .map(|(sr, m)| ((*sr, m.name.clone()), (*sr, m.ty.clone())))
            .collect();

        let sr2memory = streamir
            .sr2memory
            .iter()
            .map(|(sr, m)| (*sr, m.buffer.clone()))
            .collect();
        let construct_store = ConstructStore::default();
        Self {
            config,
            tera,
            contract_name,
            streams_with_iteration,
            revert_trigger,
            required_outputs: Mutex::new(HashSet::new()),
            output_idx: Mutex::new(HashMap::new()),
            sr2name,
            sr2memory,
            sr2ty,
            file,
            construct_store,
            overwrite,
            accesses: streamir.accesses.clone(),
            accessed_by: streamir.accessed_by.clone(),
        }
    }

    fn name(&self, sr: StreamReference) -> &str {
        &self.sr2name[&sr]
    }

    fn stream_memory(&self, sr: StreamReference) -> &StreamMemory {
        &self.sr2memory[&sr]
    }

    fn stream_parameter(&self, sr: StreamReference) -> Option<&[Parameter]> {
        self.stream_memory(sr).parameters()
    }

    fn stream_type(&self, sr: StreamReference) -> &Type {
        &self.sr2ty[&sr]
    }

    fn file(&self) -> &PathBuf {
        &self.file
    }
}

impl StreamIrFormatter for SolidityFormatter {
    type Return = Result<(), String>;

    fn id(&self) -> String {
        "solidity-formatter".into()
    }

    fn format(self, ir: StreamIr) -> Self::Return {
        self.add_requirement_string(
            self.file(),
            RequirementKey::SolidityHeader,
            format!("contract {} {{", self.contract_name),
        );
        self.add_requirement_string(self.file(), RequirementKey::CloseContract, "}".into());
        for stream in ir.streams() {
            self.add_requirement(Memory(stream));
        }
        self.format_cycle_functions(&self.config, ir)?;

        self.generate_files().unwrap();
        Ok(())
    }
}
