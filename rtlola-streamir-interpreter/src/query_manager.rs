use std::{
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, Sender},
        Mutex,
    },
    thread::{self, JoinHandle},
};

use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::{FloatTy, InputReference, IntTy, StreamIr, Type};
use rusqlite::{params_from_iter, types::ToSqlOutput, Column, Connection, Row, ToSql};

pub(crate) struct QueryManager {
    db: PathBuf,
    result_sender: Sender<(InputReference, Value)>,
    thread_handles: Mutex<Vec<(JoinHandle<()>, Sender<QueryCmd>)>>,
}

pub(crate) enum QueryCmd {
    Query(Value),
    Stop,
}

impl QueryManager {
    pub(crate) fn new(db: PathBuf) -> (QueryManager, Receiver<(InputReference, Value)>) {
        let (sender, receiver) = mpsc::channel();
        let manager = Self {
            db,
            result_sender: sender,
            thread_handles: Mutex::new(Vec::new()),
        };

        (manager, receiver)
    }

    pub(crate) fn into_handles(self) -> Vec<(JoinHandle<()>, Sender<QueryCmd>)> {
        self.thread_handles.into_inner().unwrap()
    }

    pub(crate) fn prepare_sql(
        &self,
        sql: &str,
        target: InputReference,
        target_ty: Type,
    ) -> Sender<QueryCmd> {
        let (sender, receiver) = mpsc::channel();
        let db = self.db.clone();
        let sql = sql.to_owned();

        let conversion = generate_ty_conversion(&target_ty);

        let result_sender = self.result_sender.clone();

        let handle = thread::spawn(move || {
            let connection = Connection::open(db).expect("error opening database connection");
            let mut stmt = connection
                .prepare(&sql)
                .expect("Error preparing sql statement");

            let columns = stmt.columns();
            assert_eq!(target_ty, get_input_ty_for_columns(&columns));

            while let Ok(QueryCmd::Query(query)) = receiver.recv() {
                let wrapper = ValueWrapper(&query);
                let query = params_from_iter(wrapper.values());
                for row in stmt
                    .query_map(query, |row| {
                        return Ok(conversion(row));
                    })
                    .expect("error querying database")
                {
                    result_sender.send((target, row.unwrap())).unwrap();
                }
            }
        });

        self.thread_handles
            .lock()
            .unwrap()
            .push((handle, sender.clone()));
        sender
    }
}

fn generate_basic_ty_conversion(ty: &Type, i: usize) -> Box<dyn Fn(&Row) -> Value + Send + Sync> {
    match ty {
        Type::Bool => Box::new(move |row| Value::Bool(row.get::<_, bool>(i).unwrap())),
        Type::Int(_) => Box::new(move |row| Value::Signed(row.get::<_, i64>(i).unwrap())),
        Type::UInt(_) => Box::new(move |row| Value::Unsigned(row.get::<_, u32>(i).unwrap() as u64)),
        Type::Float(_) => {
            Box::new(move |row| Value::Float(row.get::<_, f64>(i).unwrap().try_into().unwrap()))
        }
        _ => unimplemented!(),
    }
}

fn generate_ty_conversion(ty: &Type) -> Box<dyn Fn(&Row) -> Value + Send + Sync> {
    match ty {
        Type::Tuple(tys) => {
            let inner: Vec<_> = tys
                .iter()
                .enumerate()
                .map(|(i, ty)| generate_basic_ty_conversion(ty, i))
                .collect();
            Box::new(move |row| Value::Tuple(inner.iter().map(|f| f(row)).collect()))
        }
        other => generate_basic_ty_conversion(other, 0),
    }
}

fn get_input_ty_for_columns(columns: &[Column<'_>]) -> Type {
    match columns.len() {
        0 => panic!("empty select statement"),
        1 => get_input_ty_for_column_ty(&columns[0]),
        2.. => Type::Tuple(columns.iter().map(get_input_ty_for_column_ty).collect()),
    }
}

fn get_input_ty_for_column_ty(column: &Column<'_>) -> Type {
    match column.decl_type() {
        Some("REAL") => Type::Float(FloatTy::Float64),
        Some("INTEGER") => Type::Int(IntTy::Int64),
        Some("TEXT") => Type::String,
        Some(_) => panic!("unsupported column type"),
        None => panic!("expression in select statement"),
    }
}

struct ValueWrapper<'a>(&'a Value);

impl<'a> ToSql for ValueWrapper<'a> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        match &self.0 {
            Value::Bool(b) => Ok(ToSqlOutput::from(*b)),
            Value::Signed(i) => Ok(ToSqlOutput::from(*i)),
            Value::Unsigned(u) => Ok(ToSqlOutput::from(*u as i64)),
            Value::Float(f) => Ok(ToSqlOutput::from(f.into_inner())),
            Value::Str(s) => Ok(ToSqlOutput::from(s.to_string())),
            _ => unimplemented!(),
        }
    }
}

impl<'a> ValueWrapper<'a> {
    fn values(&'a self) -> Box<dyn Iterator<Item = ValueWrapper<'a>> + 'a> {
        match &self.0 {
            Value::Tuple(values) => Box::new(values.iter().map(ValueWrapper)),
            other => Box::new(std::iter::once(ValueWrapper(other))),
        }
    }
}
