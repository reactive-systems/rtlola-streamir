use clap::ValueEnum;
use serde_json::json;
use streamir_lib::{
    formatter::{
        files::{FilesFormatter, Requirement},
        names::GetStreamName,
    },
    ir::Type,
};
use tera::Context;

use crate::{constructs::RequirementKey, RustFormatter};

#[derive(Clone, Debug, ValueEnum)]
pub enum MainFunction {
    NoMain,
    CsvOffline,
}

impl MainFunction {
    pub(crate) fn insert_requirement(&self, f: &RustFormatter) {
        match self {
            MainFunction::NoMain => {}
            MainFunction::CsvOffline => {
                f.add_requirement(f.main_file(), CsvOffline);
            }
        }
    }
}

struct CsvOffline;

impl CsvOffline {
    pub fn parse_ty_from_str(&self, ty: &Type, str: &str) -> String {
        match ty {
            Type::Int(_) | Type::Float64 | Type::Float32 | Type::Bool => {
                format!("{str}.parse().unwrap()")
            }
            Type::UInt(b) => format!("{str}.parse::<i64>().unwrap() as u{b}"),
            _ => unimplemented!(),
        }
    }
}

impl Requirement<RustFormatter> for CsvOffline {
    fn key(&self) -> <RustFormatter as streamir_lib::formatter::files::FilesFormatter>::Key {
        RequirementKey::MainFunction
    }

    fn format(self, formatter: &RustFormatter) -> String {
        let mut context = Context::new();
        context.insert(
            "inputs",
            &formatter
                .inputs()
                .map(|input| {
                    json!({
                        "name": formatter.stream_name(input),
                        "parse_code": self.parse_ty_from_str(formatter.lola_stream_type(input), &format!("{}_str", formatter.stream_name(input)))
                    })
                })
                .collect::<Vec<_>>(),
        );

        context.insert(
            "outputs",
            &formatter
                .outputs()
                .map(|o| formatter.stream_name(o))
                .collect::<Vec<_>>(),
        );

        formatter.import(formatter.main_file(), "std::fs::File");
        formatter.import(formatter.main_file(), "std::time::Duration");
        formatter.import(formatter.main_file(), "std::io::BufReader");
        formatter.import(formatter.main_file(), "std::io::BufRead");
        formatter.import(formatter.main_file(), "std::process::exit");
        formatter.import(formatter.main_file(), "core::ptr");

        formatter
            .tera
            .render("main_function/csv_offline.rs", &context)
            .unwrap()
    }
}
