use std::time::Duration;

use streamir_lib::{
    formatter::{guards::DefaultGuardFormatter, names::GetStreamName},
    ir::{expressions::Expr, LocalFreqRef, StreamReference},
};

use crate::{
    access_functions::ExprFunction, constructs::StructDefinition, event::EventStruct, RustFormatter,
};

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
        self.call_function(self.main_file(), ExprFunction::new(expr, self))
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
