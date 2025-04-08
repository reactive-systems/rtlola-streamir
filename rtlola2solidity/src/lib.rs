mod expressions;
mod functions;
mod guards;
mod interface;
mod statements;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Mutex,
};

use functions::{CloseFunction, EvalInputFunction, ShiftFunction, SpawnFunction};
use include_dir::{include_dir, Dir, DirEntry};
use streamir_lib::{
    formatter::{
        files::ConstructStore,
        guards::GuardFormatter,
        statements::{DefaultStmtFormatter, StmtFormatter},
        StreamIrFormatter,
    },
    ir::{
        expressions::Expr, memory::StreamMemory, InputReference, OutputReference, StreamIr,
        StreamReference, Type,
    },
};
use tera::Tera;

pub struct SolidityFormatter {
    tera: Tera,
    contract_name: String,
    streams_with_iteration: Mutex<HashSet<StreamReference>>,
    revert_trigger: bool,
    required_outputs: Mutex<HashSet<StreamReference>>,
    output_idx: Mutex<HashMap<StreamReference, usize>>,
    sr2name: HashMap<StreamReference, String>,
    sr2memory: HashMap<StreamReference, StreamMemory>,
    file: PathBuf,
    construct_store: Mutex<ConstructStore<Self>>,
}

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug)]
pub enum RequirementKey {
    SolidityHeader,
    TupleDefinition(Vec<Type>),
    Memory,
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
    Cycle,
    CloseContract,
}

impl SolidityFormatter {
    pub fn new(
        streamir: &StreamIr,
        contract_name: String,
        revert_trigger: bool,
        file: PathBuf,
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
        let streams_with_iteration = Mutex::new(HashSet::new());
        let sr2name = streamir
            .sr2memory
            .iter()
            .map(|(sr, m)| (*sr, m.name.clone()))
            .collect();

        let sr2memory = streamir
            .sr2memory
            .iter()
            .map(|(sr, m)| (*sr, m.buffer.clone()))
            .collect();
        let construct_store = Mutex::new(ConstructStore::default());
        Self {
            // config,
            tera,
            contract_name,
            streams_with_iteration,
            revert_trigger,
            required_outputs: Mutex::new(HashSet::new()),
            output_idx: Mutex::new(HashMap::new()),
            sr2name,
            sr2memory,
            file,
            construct_store,
        }
    }

    fn name(&self, sr: StreamReference) -> &str {
        &self.sr2name[&sr]
    }

    fn stream_memory(&self, sr: StreamReference) -> &StreamMemory {
        &self.sr2memory[&sr]
    }

    fn file(&self) -> &PathBuf {
        &self.file
    }
}

impl StreamIrFormatter for SolidityFormatter {
    type Return = String;

    fn id(&self) -> String {
        "solidity-formatter".into()
    }

    fn format(self, ir: StreamIr) -> Self::Return {
        // first statemente then memory

        todo!() // function interface
    }
}

impl DefaultStmtFormatter for SolidityFormatter {
    fn shift(&self, sr: StreamReference) -> String {
        self.call_function(ShiftFunction(sr), vec![])
    }

    fn input(&self, sr: InputReference) -> String {
        let sref = StreamReference::In(sr);
        let name = self.name(sref);
        match self.stream_memory(sref) {
            StreamMemory::NoMemory => "".into(),
            StreamMemory::Static(_) => self.call_function(EvalInputFunction(sref), vec![]),
            _ => unreachable!("for inputs"),
        }
    }

    fn spawn(
        &self,
        sr: OutputReference,
        with: Option<Vec<Expr>>,
        _local_frequencies: Vec<streamir_lib::ir::LocalFreqRef>,
        _windows: Vec<streamir_lib::ir::WindowReference>,
    ) -> String {
        self.call_function(SpawnFunction(sr, with), vec![])
    }

    fn eval(
        &self,
        sr: streamir_lib::ir::OutputReference,
        with: streamir_lib::ir::expressions::Expr,
    ) -> String {
        todo!()
    }

    fn close(
        &self,
        sr: OutputReference,
        _local_frequencies: Vec<streamir_lib::ir::LocalFreqRef>,
        _windows: Vec<streamir_lib::ir::WindowReference>,
    ) -> String {
        self.call_function(CloseFunction(sr), vec![])
    }

    fn r#if(
        &self,
        guard: streamir_lib::ir::Guard,
        cons: streamir_lib::ir::Stmt,
        alt: Option<streamir_lib::ir::Stmt>,
    ) -> String {
        let cond = self.guard(guard);
        let cons = self.stmt(cons);
        if let Some(alt) = alt {
            let alt = self.stmt(alt);
            format!("if ({cond}) {{ {cons} }} else {{ {alt} }}")
        } else {
            format!("if ({cond}) {{ {cons} }}")
        }
    }

    fn iterate(
        &self,
        sr: Vec<streamir_lib::ir::OutputReference>,
        inner: streamir_lib::ir::Stmt,
    ) -> String {
        todo!()
    }

    fn assign(
        &self,
        sr: Vec<streamir_lib::ir::OutputReference>,
        parameter_expr: Vec<streamir_lib::ir::expressions::Expr>,
        inner: streamir_lib::ir::Stmt,
    ) -> String {
        todo!()
    }
}
