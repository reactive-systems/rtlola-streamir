use std::time::Duration;

use crate::ir::{expressions::Expr, Guard, StreamReference};

pub trait GuardFormatter {
    type Return;
    fn stream(&self, sr: StreamReference) -> Self::Return;
    fn alive(&self, sr: StreamReference) -> Self::Return;
    fn dynamic(&self, expr: Expr) -> Self::Return;
    fn global_freq(&self, duration: Duration) -> Self::Return;
    fn local_freq(&self, duration: Duration, sr: StreamReference) -> Self::Return;
    fn and(&self, lhs: Guard, rhs: Guard) -> Self::Return;
    fn or(&self, lhs: Guard, rhs: Guard) -> Self::Return;
    fn constant(&self, b: bool) -> Self::Return;

    fn guard(&self, g: Guard) -> Self::Return {
        match g {
            Guard::Stream(sr) => self.stream(sr),
            Guard::Alive(sr) => self.alive(sr),
            Guard::Dynamic(expr) => self.dynamic(expr),
            Guard::GlobalFreq(duration) => self.global_freq(duration),
            Guard::LocalFreq { dur, sr } => self.local_freq(dur, sr),
            Guard::And { lhs, rhs } => self.and(*lhs, *rhs),
            Guard::Or { lhs, rhs } => self.or(*lhs, *rhs),
            Guard::Constant(b) => self.constant(b),
        }
    }
}

pub trait DefaultGuardFormatter {
    fn stream(&self, sr: StreamReference) -> String;
    fn alive(&self, sr: StreamReference) -> String;
    fn dynamic(&self, expr: Expr) -> String;
    fn global_freq(&self, duration: Duration) -> String;
    fn local_freq(&self, duration: Duration, sr: StreamReference) -> String;
    fn constant(&self, b: bool) -> String;
}

impl<F: DefaultGuardFormatter> GuardFormatter for F {
    type Return = String;

    fn stream(&self, sr: StreamReference) -> Self::Return {
        <Self as DefaultGuardFormatter>::stream(&self, sr)
    }

    fn alive(&self, sr: StreamReference) -> Self::Return {
        <Self as DefaultGuardFormatter>::alive(&self, sr)
    }

    fn dynamic(&self, expr: Expr) -> Self::Return {
        <Self as DefaultGuardFormatter>::dynamic(&self, expr)
    }

    fn global_freq(&self, duration: Duration) -> Self::Return {
        <Self as DefaultGuardFormatter>::global_freq(&self, duration)
    }

    fn local_freq(&self, duration: Duration, sr: StreamReference) -> Self::Return {
        <Self as DefaultGuardFormatter>::local_freq(&self, duration, sr)
    }

    fn and(&self, lhs: Guard, rhs: Guard) -> Self::Return {
        let lhs = self.guard(lhs);
        let rhs = self.guard(rhs);
        format!("{lhs} ∧ {rhs}")
    }

    fn or(&self, lhs: Guard, rhs: Guard) -> Self::Return {
        let lhs = self.guard(lhs);
        let rhs = self.guard(rhs);
        format!("{lhs} ∨ {rhs}")
    }

    fn constant(&self, b: bool) -> Self::Return {
        <Self as DefaultGuardFormatter>::constant(&self, b)
    }
}
