use std::time::Duration;

use streamir_lib::{
    formatter::guards::{DefaultGuardFormatter, GuardFormatter},
    ir::{expressions::Expr, LocalFreqRef, StreamReference},
};

use crate::SolidityFormatter;

impl DefaultGuardFormatter for SolidityFormatter {
    fn stream(&self, sr: StreamReference) -> String {
        todo!()
    }

    fn alive(&self, sr: StreamReference) -> String {
        todo!()
    }

    fn dynamic(&self, expr: Expr) -> String {
        todo!()
    }

    fn global_freq(&self, _duration: Duration) -> String {
        unimplemented!("no time-based in solidity")
    }

    fn local_freq(&self, _freq_ref: LocalFreqRef) -> String {
        unimplemented!("no time-based in solidity")
    }

    fn constant(&self, b: bool) -> String {
        match b {
            true => "true",
            false => "false",
        }
        .into()
    }
}
