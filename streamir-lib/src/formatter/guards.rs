use std::time::Duration;

use crate::ir::{expressions::Expr, Guard, StreamReference};

use super::{AsCode, CodeFormatter};

pub trait GuardFormatter: CodeFormatter {
    fn format_stream(&self, sr: StreamReference) -> String;
    fn format_alive(&self, sr: StreamReference) -> String;
    fn format_dynamic(&self, expr: &Expr) -> String;
    fn format_global_freq(&self, duration: Duration) -> String;
    fn format_local_freq(&self, duration: Duration, sr: StreamReference) -> String;
    fn format_and(&self, lhs: &Guard, rhs: &Guard) -> String;
    fn format_or(&self, lhs: &Guard, rhs: &Guard) -> String;
    fn format_constant(&self) -> String;
}

impl<F: GuardFormatter> AsCode<F> for Guard {
    fn as_code(&self, formatter: &F) -> String {
        match self {
            Guard::Stream(sr) => formatter.format_stream(*sr),
            Guard::Alive(sr) => formatter.format_alive(*sr),
            Guard::Dynamic(expr) => formatter.format_dynamic(expr),
            Guard::GlobalFreq(duration) => formatter.format_global_freq(*duration),
            Guard::LocalFreq { dur, sr } => formatter.format_local_freq(*dur, *sr),
            Guard::And { lhs, rhs } => formatter.format_and(lhs, rhs),
            Guard::Or { lhs, rhs } => formatter.format_or(lhs, rhs),
            Guard::Constant => formatter.format_constant(),
        }
    }
}
