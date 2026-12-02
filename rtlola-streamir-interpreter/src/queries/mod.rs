//! Defines methods and interfaces to query databases from the monitor

#[cfg(feature = "bright_sky")]
pub mod bright_sky;
#[cfg(feature = "sqlite")]
pub mod sqlite;
#[cfg(feature = "tile38")]
pub mod tile38;

use std::sync::{Arc, Mutex};

use crossbeam::channel::{unbounded, Receiver, Sender};
use rtlola_io_plugins::{rtlola_frontend::mir::QueryStatus, value::Value};
use rtlola_streamir::ir::{InputReference, Type};
use thiserror::Error;

use crate::closuregen::expressions::CompiledExpr;

/// The kind of success returned when preparing a query
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrepareQuerySuccess {
    /// No runtime error can occur for the given query.
    Safe,
    /// It is possible that runtime errors can occur.
    /// Additional safety measures (such as default values) must be taken.
    Unsafe,
}

#[derive(Error, Debug)]
/// An error that can happen when opening a database
pub enum OpenDatabaseError {
    #[error("The given database is not supported by the backend")]
    /// The given database is not supported by the backend
    UnsupportedDatabase,
    #[error("An error occured opening the database file")]
    /// There was an IO error when opening the database file
    Io(#[from] std::io::Error),
    #[error("An error occured opening the database: {0}")]
    /// Some other error
    Other(String),
}

/// The kind of error than can happen when preparing a query
#[derive(Error, Debug)]
pub enum PrepareQueryError {
    #[error("The query can not be type checked. Must be marked with _unsafe.")]
    /// The query can not be type checked
    UnsafeQuery,
    #[error("The query is not supported by the backend")]
    /// The query string is not supported by the backend
    UnsupportedQuery(Option<String>),
    #[error("The query contains placeholder which don't support the placeholder types")]
    /// The types of the placeholder values does not match the query
    WrongPlaceholderTy,
    #[error("The query produces values which are not compatible with the expected inputs")]
    /// The types of the target input stream does not match the query
    WrongTargetTy,
    #[error("An error occured preparing a query: {0}")]
    /// Some other error
    Other(String),
}

/// Defines the interface to a database backend
pub trait QueryInterface: Send + Sync + 'static {
    /// Create a new query interface for a given database
    fn new(database_path: String) -> Result<Self, OpenDatabaseError>
    where
        Self: Sized;

    /// Is called at the start of the monitor for each `query` call in the specification
    ///
    /// # Arguments
    /// - `query_id`:
    ///   Is unique for each query function in the specification.
    ///   Is the same that is passed to [QueryInterface::accept_query] for a given query.
    /// - `query`: The SQL/query statement of that function.
    /// - `placeholder_ty`: The types of the placeholder that will be filled during monitoring
    /// - `target_ty`: The types of the result that is expected by the inputs
    ///
    /// # Returns
    /// Returns a result whether the query was sucessfully registered.
    /// If it was successful, returns whether there is the options for runtime type errors to occur.
    fn prepare_query(
        &mut self,
        query_id: usize,
        query: &str,
        placeholder_ty: Vec<Type>,
        target_ty: Vec<Type>,
    ) -> Result<PrepareQuerySuccess, PrepareQueryError>;

    /// Is called for each executed query function during monitoring
    ///
    /// # Arguments
    /// - `query_id`: The id of the query that was registered with [QueryInterface::accept_query].
    /// - `placeholders`: The values for the placeholders in the query. They match the `placeholder_ty` types given when preparing.
    fn accept_query(
        &mut self,
        query_id: usize,
        placeholders: Vec<Value>,
        result_queue: QueryResultSender,
        status_signal: StatusSignal,
    );

    /// Is called at the end of the monitor
    fn finish(&mut self) {}
}

pub(crate) enum QueryResult {
    Result(InputReference, Value),
    Finished,
}

/// Opens the [QueryInterface] chosen with [with_database](crate::config::builder::ConfigBuilder::with_database)
pub(crate) type OpenQueryInterface =
    fn(String) -> Result<Box<dyn QueryInterface>, OpenDatabaseError>;

pub(crate) struct QueryManager {
    interface: Arc<Mutex<Box<dyn QueryInterface>>>,
    result_queue: Sender<QueryResult>,
    cur_query_id: Mutex<usize>,
    query_status_stream: Option<InputReference>,
}

#[derive(Debug, Clone)]
/// A queue which accepts query results and automatically assigns them to
/// the corresponding input stream with the corresponding query id
pub struct QueryResultSender {
    sender: Sender<QueryResult>,
    input: InputReference,
    query_stmt_id: usize,
    query_result_id: usize,
}

impl QueryResultSender {
    /// Send a result back to the monitor
    pub fn send(&self, value: Vec<Value>) -> Result<(), ()> {
        let value = match value.len() {
            0 => Value::Tuple(Box::new([])),
            1 => value.into_iter().next().unwrap(),
            2.. => Value::Tuple(value.into_boxed_slice()),
        };
        let value = Value::Tuple(Box::new([
            query_result_id(self.query_stmt_id, self.query_result_id),
            value,
        ]));
        self.sender
            .send(QueryResult::Result(self.input, value))
            .map_err(|_| ())
    }
}

#[derive(Debug, Clone)]
/// Allows signalling the result of a query operation (whether there was an error or when a query is finished)
pub struct StatusSignal {
    sender: Sender<QueryResult>,
    result_target: Option<InputReference>,
    query_stmt_id: usize,
    query_result_id: usize,
}

impl StatusSignal {
    /// Signal that the query finished successfully
    pub fn finished_successfully(self) {
        self.send_status(QueryStatus::Finished)
    }

    /// Signal that an error happened with that query
    pub fn error(self) {
        self.send_status(QueryStatus::Error)
    }

    fn send_status(self, status: QueryStatus) {
        if let Some(result_target) = self.result_target {
            self.sender
                .send(QueryResult::Result(
                    result_target,
                    Value::Tuple(Box::new([
                        query_result_id(self.query_stmt_id, self.query_result_id),
                        Value::QueryStatus(status),
                    ])),
                ))
                .unwrap()
        }
    }
}

impl QueryManager {
    pub(crate) fn new(
        open: OpenQueryInterface,
        database_path: String,
        query_status_stream: Option<InputReference>,
    ) -> Result<(Self, Receiver<QueryResult>), OpenDatabaseError> {
        let (inputs_sender, inputs_receiver) = unbounded();
        let interface = open(database_path)?;
        let manager = Self {
            interface: Arc::new(Mutex::new(interface)),
            result_queue: inputs_sender,
            cur_query_id: Mutex::new(0),
            query_status_stream,
        };
        Ok((manager, inputs_receiver))
    }

    pub(crate) fn prepare_query(
        &self,
        query: &str,
        target: InputReference,
        target_ty: Type,
        placeholder_ty: Type,
        placeholder_expr: CompiledExpr,
        unchecked: bool,
    ) -> Result<CompiledExpr, PrepareQueryError> {
        let mut cur_query_id = self.cur_query_id.lock().unwrap();
        let query_id = *cur_query_id;
        *cur_query_id += 1;

        let mut interface = self.interface.lock().unwrap();
        let target_ty = Self::unwrap_tuple_ty(target_ty);
        let placeholder_ty = Self::unwrap_tuple_ty(placeholder_ty);
        let succ = interface.prepare_query(query_id, query, placeholder_ty, target_ty)?;

        if succ == PrepareQuerySuccess::Unsafe && !unchecked {
            return Err(PrepareQueryError::UnsafeQuery);
        }

        let interface = self.interface.clone();
        let sender = self.result_queue.clone();
        let status_stream = self.query_status_stream.clone();

        let result_id_counter = Mutex::new(0);

        Ok(CompiledExpr::new(move |ctx| {
            let mut result_id_counter = result_id_counter.lock().unwrap();
            let id = *result_id_counter;
            *result_id_counter += 1;
            let placeholder = placeholder_expr.execute(ctx);
            let placeholders = Self::unwrap_tuple(placeholder);
            let result_queue = QueryResultSender {
                sender: sender.clone(),
                input: target,
                query_stmt_id: query_id,
                query_result_id: id,
            };
            let status_signal = StatusSignal {
                sender: sender.clone(),
                result_target: status_stream,
                query_stmt_id: query_id,
                query_result_id: id,
            };
            interface.lock().unwrap().accept_query(
                query_id,
                placeholders,
                result_queue,
                status_signal,
            );
            query_result_id(query_id, id)
        }))
    }

    pub(crate) fn finish(self) {
        self.interface.lock().unwrap().finish();
        self.result_queue.send(QueryResult::Finished).unwrap();
    }

    fn unwrap_tuple_ty(ty: Type) -> Vec<Type> {
        match ty {
            Type::Tuple(inner) => inner,
            other => vec![other],
        }
    }

    fn unwrap_tuple(value: Value) -> Vec<Value> {
        match value {
            Value::Tuple(inner) => inner.to_vec(),
            other => vec![other],
        }
    }
}

fn query_result_id(query_stmt_id: usize, query_call_id: usize) -> Value {
    Value::Tuple(Box::new([
        Value::Unsigned(query_stmt_id as u64),
        Value::Unsigned(query_call_id as u64),
    ]))
}
