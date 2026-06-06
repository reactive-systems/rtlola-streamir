//! Defines an tile38 database interface implementing [QueryInterface]
//!
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
    time::Instant,
};

use r2d2_redis::{
    r2d2::{CustomizeConnection, Pool},
    redis::{self, Connection},
    RedisConnectionManager,
};
use redis::Cmd;
use regex::Regex;
use rtlola_io_plugins::value::Value;
use rtlola_streamir::ir::{FloatTy, Type, UIntTy};
use serde::Deserialize;
use threadpool::ThreadPool;

use crate::queries::{
    OpenDatabaseError, PrepareQueryError, PrepareQuerySuccess, QueryInterface, QueryResultSender,
    StatusSignal,
};

/// An tile38 database interface
pub struct Tile38Database {
    thread_pool: ThreadPool,
    prepared_cmds: HashMap<usize, Arc<PreparedCmd>>,
    connection_pool: Pool<RedisConnectionManager>,
}

#[derive(Debug)]
struct Tile38Customizer;
impl CustomizeConnection<Connection, r2d2_redis::Error> for Tile38Customizer {
    fn on_acquire(&self, conn: &mut Connection) -> Result<(), r2d2_redis::Error> {
        redis::cmd("OUTPUT")
            .arg("json")
            .query::<()>(conn)
            .map_err(r2d2_redis::Error::Other)?;
        Ok(())
    }
}

impl QueryInterface for Tile38Database {
    fn new(database_path: String) -> Result<Self, OpenDatabaseError> {
        let manager = RedisConnectionManager::new(database_path)
            .map_err(|_| OpenDatabaseError::Other("Error creating client".into()))?;
        let pool = Pool::builder()
            .connection_customizer(Box::new(Tile38Customizer))
            .build(manager)
            .map_err(|_| OpenDatabaseError::Other("Error creating connection pool".into()))?;
        Ok(Tile38Database {
            thread_pool: ThreadPool::new(8),
            prepared_cmds: HashMap::new(),
            connection_pool: pool,
        })
    }

    fn prepare_query(
        &mut self,
        query_id: usize,
        query: &str,
        _placeholder_ty: Vec<Type>,
        target_ty: Vec<Type>,
    ) -> Result<PrepareQuerySuccess, PrepareQueryError> {
        let cmd = PreparedCmd::new(query.to_owned())
            .map_err(|s| PrepareQueryError::UnsupportedQuery(Some(s)))?;
        if target_ty != cmd.result_type {
            return Err(PrepareQueryError::WrongTargetTy);
        }
        self.check_table_exists(&cmd.table_name)?;

        self.prepared_cmds.insert(query_id, Arc::new(cmd));
        Ok(PrepareQuerySuccess::Unsafe)
    }

    fn accept_query(
        &mut self,
        query_id: usize,
        placeholders: Vec<Value>,
        result_queue: QueryResultSender,
        status_signal: StatusSignal,
    ) {
        let pool = self.connection_pool.clone();
        let prepared_cmd = self.prepared_cmds.get(&query_id).unwrap().clone();
        self.thread_pool.execute(move || {
            let Ok(mut connection) = pool.get() else {
                status_signal.error();
                return;
            };
            let cmd = prepared_cmd.fill_placeholders(placeholders);
            let res = cmd.query::<String>(&mut *connection).unwrap();
            prepared_cmd.parse_into(res, result_queue, status_signal);
        });
    }

    fn finish(&mut self) {
        self.thread_pool.join();
    }
}

impl Tile38Database {
    fn check_table_exists(&self, table_name: &str) -> Result<(), PrepareQueryError> {
        let Ok(mut connection) = self.connection_pool.get() else {
            return Err(PrepareQueryError::Other(
                "Could not connect to database".into(),
            ));
        };
        let mut cmd = redis::cmd("STATS");
        cmd.arg(table_name);
        let res: String = cmd.query(&mut *connection).unwrap();

        #[derive(Deserialize)]
        struct Stats {
            stats: Vec<Option<serde_json::Value>>,
        }

        let stats: Stats = match serde_json::from_str(&res) {
            Ok(stats) => stats,
            Err(_) => {
                return Err(PrepareQueryError::Other(
                    "Could not get statistics for table".into(),
                ))?
            }
        };
        if stats.stats.is_empty() || stats.stats[0].is_none() {
            return Err(PrepareQueryError::Other(format!(
                "Table {} does not exist",
                table_name
            )));
        }
        Ok(())
    }
}

#[derive(Deserialize, Debug)]
struct NearbyObjects {
    objects: Vec<NearbyObject>,
}

#[derive(Deserialize, Debug)]
struct NearbyObject {
    id: String,
    object: Feature,
    distance: Option<f64>,
}

/// GeoJSON Feature
#[derive(Deserialize, Debug)]
struct Feature {
    geometry: Geometry,
    properties: Properties,
}

/// GeoJSON Point geometry — coordinates are [lon, lat, alt]
#[derive(Deserialize, Debug)]
struct Geometry {
    coordinates: [f64; 3],
}

#[derive(Deserialize, Debug)]
struct Properties {
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize, Debug)]
struct ObjectCount {
    count: u64,
}

struct PreparedCmd {
    result_type: Vec<Type>,
    command_builder: Box<dyn Fn(Vec<Value>) -> Cmd + Send + Sync + 'static>,
    result_parser: Box<dyn Fn(String, QueryResultSender, StatusSignal) + Send + Sync>,
    table_name: String,
}

static PLACEHOLDER_REGEX: OnceLock<Regex> = OnceLock::new();

impl PreparedCmd {
    fn new(cmd: String) -> Result<PreparedCmd, String> {
        let args = cmd.split_ascii_whitespace().collect::<Vec<_>>();

        Ok(match args.as_slice() {
            ["NEARBY", other @ ..] if other.contains(&"COUNT") => Self::parse_count_cmd(other),
            ["NEARBY", other @ ..] => Self::parse_nearby_cmd(other),
            _ => return Err(format!("unsupported command: {:?}", cmd)),
        })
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

    fn parse_count_cmd(args: &[&str]) -> PreparedCmd {
        assert!(args.contains(&"COUNT"));
        let table_name = args[0].to_owned();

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
                let object_count: ObjectCount = match serde_json::from_str(&res) {
                    Ok(count) => count,
                    Err(e) => {
                        println!("{res}");
                        println!("{e}");
                        signal.error();
                        return;
                    }
                };
                sender
                    .send(vec![Value::Unsigned(object_count.count)])
                    .unwrap();
                signal.finished_successfully();
            },
        );

        let result_type = vec![Type::UInt(UIntTy::UInt64)];

        PreparedCmd {
            result_type,
            command_builder,
            result_parser,
            table_name,
        }
    }

    fn parse_nearby_cmd(args: &[&str]) -> PreparedCmd {
        let includes_distance = args.contains(&"DISTANCE");
        let table_name = args[0].to_owned();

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
                let objects: NearbyObjects = match serde_json::from_str(&res) {
                    Ok(objects) => objects,
                    Err(e) => {
                        println!("{res}");
                        println!("{e}");
                        signal.error();
                        return;
                    }
                };
                for NearbyObject {
                    id: _,
                    object:
                        Feature {
                            geometry:
                                Geometry {
                                    coordinates: [lat, lon, _alt],
                                },
                            properties: _,
                        },
                    distance,
                } in objects.objects
                {
                    let value = if includes_distance {
                        vec![
                            Value::Float(lat.try_into().unwrap()),
                            Value::Float(lon.try_into().unwrap()),
                            Value::Float(distance.unwrap().try_into().unwrap()),
                        ]
                    } else {
                        vec![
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
                Type::Float(FloatTy::Float64),
                Type::Float(FloatTy::Float64),
                Type::Float(FloatTy::Float64),
            ]
        } else {
            vec![Type::Float(FloatTy::Float64), Type::Float(FloatTy::Float64)]
        };

        Self {
            result_type,
            command_builder,
            result_parser,
            table_name,
        }
    }
}
