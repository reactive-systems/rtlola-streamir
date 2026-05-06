//! Defines an tile38 database interface implementing [QueryInterface]
//!
use std::{
    collections::HashMap,
    sync::{
        mpsc::{channel, Sender},
        OnceLock,
    },
    thread::{spawn, JoinHandle},
};

use redis::{Client, Cmd, Connection};
use regex::Regex;
use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::{FloatTy, Type};
use serde::Deserialize;

use crate::queries::{
    OpenDatabaseError, PrepareQueryError, PrepareQuerySuccess, QueryInterface, QueryResultSender,
    StatusSignal,
};

#[derive(Debug)]
/// An tile38 database interface
pub struct Tile38Database {
    handle: Option<JoinHandle<()>>,
    sender: Sender<QueryCmd>,
}

impl QueryInterface for Tile38Database {
    fn new(database_path: String) -> Result<Self, OpenDatabaseError> {
        let client = Client::open(database_path).unwrap();
        let mut connection = client.get_connection().unwrap();
        redis::cmd("OUTPUT")
            .arg("json")
            .query::<()>(&mut connection)
            .unwrap();
        let (handle, sender) = spawn_query_thread(connection);
        Ok(Tile38Database {
            handle: Some(handle),
            sender,
        })
    }

    fn prepare_query(
        &mut self,
        query_id: usize,
        query: &str,
        _placeholder_ty: Vec<Type>,
        target_ty: Vec<Type>,
    ) -> Result<PrepareQuerySuccess, PrepareQueryError> {
        let cmd = PreparedCmd::new(query.to_owned());
        if target_ty != cmd.result_type {
            return Err(PrepareQueryError::WrongTargetTy);
        }

        self.sender.send(QueryCmd::Prepare(query_id, cmd)).unwrap();
        Ok(PrepareQuerySuccess::Unsafe)
    }

    fn accept_query(
        &mut self,
        query_id: usize,
        placeholders: Vec<Value>,
        result_queue: QueryResultSender,
        status_signal: StatusSignal,
    ) {
        self.sender
            .send(QueryCmd::Query(
                query_id,
                placeholders,
                result_queue,
                status_signal,
            ))
            .unwrap();
    }

    fn finish(&mut self) {
        self.sender.send(QueryCmd::Finish).unwrap();
        if let Some(handle) = self.handle.take() {
            handle.join().unwrap();
        }
    }
}

enum QueryCmd {
    Prepare(usize, PreparedCmd),
    Query(usize, Vec<Value>, QueryResultSender, StatusSignal),
    Finish,
}

fn spawn_query_thread(mut connection: Connection) -> (JoinHandle<()>, Sender<QueryCmd>) {
    let (sender, reciever) = channel();
    let handle = spawn(move || {
        let mut prepared_cmds = HashMap::new();
        while let Ok(event) = reciever.recv() {
            match event {
                QueryCmd::Prepare(qid, cmd) => {
                    prepared_cmds.insert(qid, cmd);
                }
                QueryCmd::Query(qid, values, sender, status) => {
                    let prepared_cmd = prepared_cmds.get(&qid).unwrap();
                    let cmd = prepared_cmd.fill_placeholders(values);
                    let res = cmd.query::<String>(&mut connection).unwrap();
                    prepared_cmd.parse_into(res, sender, status);
                }
                QueryCmd::Finish => break,
            }
        }
    });
    (handle, sender)
}

#[derive(Deserialize, Debug)]
struct NearbyObjects {
    objects: Vec<NearbyObject>,
}

#[derive(Deserialize, Debug)]
struct NearbyObject {
    object: ObjectInfo,
    fields: [String; 1],
    distance: Option<f64>,
}

#[derive(Deserialize, Debug)]
struct ObjectInfo {
    coordinates: [f64; 2],
}

struct PreparedCmd {
    result_type: Vec<Type>,
    command_builder: Box<dyn Fn(Vec<Value>) -> Cmd + Send + Sync + 'static>,
    result_parser: Box<dyn Fn(String, QueryResultSender, StatusSignal) + Send + Sync>,
}

static PLACEHOLDER_REGEX: OnceLock<Regex> = OnceLock::new();

impl PreparedCmd {
    fn new(cmd: String) -> PreparedCmd {
        let args = cmd.split_ascii_whitespace().collect::<Vec<_>>();

        match args.as_slice() {
            ["NEARBY", other @ ..] => Self::parse_nearby_cmd(other),
            _ => panic!("unsupported command: {:?}", cmd),
        }
    }

    fn fill_placeholders(&self, placeholders: Vec<Value>) -> Cmd {
        (self.command_builder)(placeholders)
    }

    fn build_placeholder_resolver(
        s: &str,
    ) -> Box<dyn Fn(&Vec<Value>) -> String + Send + Sync + 'static> {
        let regex = PLACEHOLDER_REGEX.get_or_init(|| Regex::new(r"^\?(\d+)$").unwrap());
        if let Some(caps) = regex.captures(&s) {
            let i: usize = caps[1].parse().unwrap();
            Box::new(move |vals: &Vec<Value>| vals[i - 1].to_string())
        } else {
            let owned = s.to_owned();
            Box::new(move |_| owned.clone())
        }
    }

    fn parse_into(&self, s: String, sender: QueryResultSender, signal: StatusSignal) {
        (self.result_parser)(s, sender, signal)
    }

    fn parse_nearby_cmd(args: &[&str]) -> PreparedCmd {
        let includes_distance = args.contains(&"DISTANCE");

        let args = args
            .iter()
            .map(|s| Self::build_placeholder_resolver(*s))
            .collect::<Vec<_>>();

        let command_builder = Box::new(move |values| {
            args.iter().fold(redis::cmd("NEARBY"), |mut cmd, arg| {
                cmd.arg(arg(&values));
                cmd
            })
        });

        let result_parser = Box::new(
            move |res: String, sender: QueryResultSender, signal: StatusSignal| {
                let Ok(objects): Result<NearbyObjects, _> = serde_json::from_str(&res) else {
                    signal.error();
                    return;
                };
                for NearbyObject {
                    object:
                        ObjectInfo {
                            coordinates: [lat, lon],
                        },
                    fields: [name],
                    distance,
                } in objects.objects
                {
                    let value = if includes_distance {
                        vec![
                            Value::Str(name.into_boxed_str()),
                            Value::Float(distance.unwrap().try_into().unwrap()),
                            Value::Float(lat.try_into().unwrap()),
                            Value::Float(lon.try_into().unwrap()),
                        ]
                    } else {
                        vec![
                            Value::Str(name.into_boxed_str()),
                            Value::Float(lat.try_into().unwrap()),
                            Value::Float(lon.try_into().unwrap()),
                        ]
                    };
                    sender.send(value).unwrap();
                }
                signal.finished_successfully();
            },
        );

        let result_type = if includes_distance {
            vec![
                Type::String,
                Type::Float(FloatTy::Float64),
                Type::Float(FloatTy::Float64),
                Type::Float(FloatTy::Float64),
            ]
        } else {
            vec![
                Type::String,
                Type::Float(FloatTy::Float64),
                Type::Float(FloatTy::Float64),
            ]
        };

        Self {
            result_type,
            command_builder,
            result_parser,
        }
    }
}
