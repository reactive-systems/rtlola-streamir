use std::time::Duration;

use streamir_lib::{
    formatter::{expressions::ExprFormatter, guards::DefaultGuardFormatter, names::GetStreamName},
    ir::{expressions::Expr, LocalFreqRef, StreamReference},
};

use crate::{constructs::StructDefinition, event::EventStruct, RustFormatter};

impl DefaultGuardFormatter for RustFormatter {
    fn stream(&self, sr: StreamReference) -> String {
        format!(
            "{}.{}.is_some()",
            EventStruct.argument_name(self),
            self.stream_name(sr)
        )
    }

    fn alive(&self, sr: StreamReference) -> String {
        format!("alive({sr:?}")
    }

    fn dynamic(&self, expr: Expr) -> String {
        self.expr(expr)
    }

    fn global_freq(&self, duration: Duration) -> String {
        todo!()
    }

    fn local_freq(&self, freq_ref: LocalFreqRef) -> String {
        todo!()
    }

    fn constant(&self, b: bool) -> String {
        match b {
            true => "true",
            false => "false",
        }
        .into()
    }
}
