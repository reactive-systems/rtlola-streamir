//! Defines an sqlite3 database interface implementing [QueryInterface]

use std::{
    collections::HashMap,
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
};

use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::{FloatTy, IntTy, Type};
use rusqlite::{params_from_iter, Column, Connection, Row};

use crate::queries::{
    OpenDatabaseError, PrepareQueryError, PrepareQuerySuccess, QueryInterface, QueryResultSender,
    StatusSignal,
};

enum QueryCmd {
    Query {
        placeholder: Vec<Value>,
        result_queue: QueryResultSender,
        status_signal: StatusSignal,
    },
    Stop,
}

#[derive(Debug)]
/// An sqlite3 database interface
pub struct SqliteDatabase {
    database_path: String,
    query_handlers: HashMap<usize, Sender<QueryCmd>>,
    join_handles: Vec<JoinHandle<()>>,
}

impl QueryInterface for SqliteDatabase {
    fn new(database_path: String) -> Result<Self, OpenDatabaseError> {
        Ok(Self {
            database_path,
            query_handlers: HashMap::new(),
            join_handles: Vec::new(),
        })
    }

    fn prepare_query(
        &mut self,
        query_id: usize,
        query: &str,
        placeholder_ty: Vec<Type>,
        target_ty: Vec<Type>,
    ) -> Result<PrepareQuerySuccess, PrepareQueryError> {
        let res = self.check_query_types(&query, &target_ty, &placeholder_ty)?;
        let sender = self.spawn_query_thread(query.to_owned(), target_ty);
        self.query_handlers.insert(query_id, sender);
        Ok(res)
    }

    fn accept_query(
        &mut self,
        query_id: usize,
        placeholder: Vec<Value>,
        result_queue: QueryResultSender,
        status_signal: StatusSignal,
    ) {
        self.query_handlers
            .get(&query_id)
            .unwrap()
            .send(QueryCmd::Query {
                placeholder,
                result_queue,
                status_signal,
            })
            .unwrap();
    }

    fn finish(&mut self) {
        for (_, queries) in self.query_handlers.drain() {
            queries.send(QueryCmd::Stop).unwrap();
        }
        for handle in self.join_handles.drain(..) {
            handle.join().unwrap();
        }
    }
}

impl SqliteDatabase {
    fn check_query_types(
        &self,
        query: &str,
        target_ty: &[Type],
        placeholder_ty: &[Type],
    ) -> Result<PrepareQuerySuccess, PrepareQueryError> {
        let mut connection =
            Connection::open(&self.database_path).expect("error opening database connection");
        register_haversine(&mut connection).unwrap();
        let stmt = connection
            .prepare(query)
            .map_err(|e| PrepareQueryError::UnsupportedQuery(Some(e.to_string())))?;

        let columns = stmt.columns();
        let res = target_ty
            .iter()
            .zip(columns.iter().map(get_input_ty_for_column_ty))
            .fold(Ok(PrepareQuerySuccess::Safe), |s, (target_ty, col_ty)| {
                if let Some(col_ty) = col_ty {
                    if *target_ty != col_ty {
                        Err(PrepareQueryError::WrongTargetTy)
                    } else {
                        s
                    }
                } else {
                    Ok(PrepareQuerySuccess::Unsafe)
                }
            })?;

        if placeholder_ty.len() != stmt.parameter_count() {
            return Err(PrepareQueryError::WrongPlaceholderTy);
        }
        Ok(res)
    }

    fn spawn_query_thread(&mut self, query: String, target_ty: Vec<Type>) -> Sender<QueryCmd> {
        let (tx, rx) = mpsc::channel();
        let database_path = self.database_path.clone();
        let handle = thread::spawn(move || {
            let mut conn = Connection::open(&database_path).unwrap();
            register_haversine(&mut conn).unwrap();
            let mut stmt = conn.prepare(&query).unwrap();

            while let Ok(cmd) = rx.recv() {
                match cmd {
                    QueryCmd::Query {
                        placeholder,
                        result_queue,
                        status_signal,
                    } => {
                        let params: Vec<_> = placeholder.iter().map(value_to_sqlite).collect();
                        for result in stmt
                            .query_map(params_from_iter(params.iter()), |row| {
                                Ok(row_to_values(row, &target_ty))
                            })
                            .unwrap()
                        {
                            result_queue.send(result.unwrap()).unwrap()
                        }
                        status_signal.finished_successfully();
                    }
                    QueryCmd::Stop => break,
                }
            }
        });
        self.join_handles.push(handle);
        tx
    }
}

fn register_haversine(conn: &mut Connection) -> rusqlite::Result<()> {
    conn.create_scalar_function(
        "haversine",
        4,
        rusqlite::functions::FunctionFlags::SQLITE_UTF8
            | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let lat1: f64 = ctx.get(0)?;
            let lon1: f64 = ctx.get(1)?;
            let lat2: f64 = ctx.get(2)?;
            let lon2: f64 = ctx.get(3)?;

            let r = 6371.0_f64;
            let dlat = (lat2 - lat1).to_radians();
            let dlon = (lon2 - lon1).to_radians();
            let a = (dlat / 2.0).sin().powi(2)
                + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
            let c = 2.0 * a.sqrt().asin();
            Ok(r * c * 1000.0)
        },
    )?;
    Ok(())
}

fn value_to_sqlite(v: &Value) -> rusqlite::types::Value {
    match v {
        Value::Unsigned(u) => rusqlite::types::Value::Integer(*u as i64),
        Value::Signed(i) => rusqlite::types::Value::Integer(*i),
        Value::Float(f) => rusqlite::types::Value::Real((*f).into()),
        Value::Bool(b) => rusqlite::types::Value::Integer(*b as i64),
        Value::Str(s) => rusqlite::types::Value::Text(s.to_string()),
        other => unimplemented!("{other}"),
    }
}

fn row_to_values(row: &Row, target_ty: &[Type]) -> Vec<Value> {
    target_ty
        .iter()
        .enumerate()
        .map(|(i, ty)| match ty {
            Type::Bool => Value::Bool(row.get::<_, bool>(i).unwrap()),
            Type::Int(_) => Value::Signed(row.get::<_, i64>(i).unwrap()),
            Type::UInt(_) => Value::Unsigned(row.get::<_, u32>(i).unwrap() as u64),
            Type::Float(_) => Value::Float(row.get::<_, f64>(i).unwrap().try_into().unwrap()),
            Type::String => Value::Str(row.get::<_, String>(i).unwrap().into_boxed_str()),
            _ => unimplemented!(),
        })
        .collect()
}

fn get_input_ty_for_column_ty(column: &Column<'_>) -> Option<Type> {
    match column.decl_type() {
        Some("REAL") => Some(Type::Float(FloatTy::Float64)),
        Some("INTEGER") => Some(Type::Int(IntTy::Int64)),
        Some("TEXT") => Some(Type::String),
        Some(_) => panic!("unsupported column type"),
        None => None,
    }
}
