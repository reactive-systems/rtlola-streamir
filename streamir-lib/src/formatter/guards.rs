use std::time::Duration;

use crate::ir::{expressions::Expr, Guard, LocalFreqRef, StreamReference};

pub trait GuardFormatter {
    type Return;
    fn stream(&self, sr: StreamReference) -> Self::Return;
    fn alive(&self, sr: StreamReference) -> Self::Return;
    fn dynamic(&self, expr: Expr) -> Self::Return;
    fn global_freq(&self, duration: Duration) -> Self::Return;
    fn local_freq(&self, freq_ref: LocalFreqRef) -> Self::Return;
    fn and(&self, lhs: Guard, rhs: Guard) -> Self::Return;
    fn or(&self, lhs: Guard, rhs: Guard) -> Self::Return;
    fn constant(&self, b: bool) -> Self::Return;
    fn fast_and(&self, inner: Vec<StreamReference>) -> Self::Return;
    fn fast_or(&self, inner: Vec<StreamReference>) -> Self::Return;

    fn guard(&self, g: Guard) -> Self::Return {
        match g {
            Guard::Stream(sr) => self.stream(sr),
            Guard::Alive(sr) => self.alive(sr),
            Guard::Dynamic(expr) => self.dynamic(expr),
            Guard::GlobalFreq(duration) => self.global_freq(duration),
            Guard::LocalFreq(freq_ref) => self.local_freq(freq_ref),
            Guard::And { lhs, rhs } => self.and(*lhs, *rhs),
            Guard::Or { lhs, rhs } => self.or(*lhs, *rhs),
            Guard::Constant(b) => self.constant(b),
            Guard::FastAnd(inner) => self.fast_and(inner),
            Guard::FastOr(inner) => self.fast_or(inner),
        }
    }
}

pub trait DefaultGuardFormatter {
    fn stream(&self, sr: StreamReference) -> String;
    fn alive(&self, sr: StreamReference) -> String;
    fn dynamic(&self, expr: Expr) -> String;
    fn global_freq(&self, duration: Duration) -> String;
    fn local_freq(&self, freq_ref: LocalFreqRef) -> String;
    fn constant(&self, b: bool) -> String;
    fn fast_and(&self, inner: Vec<StreamReference>) -> String;
    fn fast_or(&self, inner: Vec<StreamReference>) -> String;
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

    fn local_freq(&self, freq_ref: LocalFreqRef) -> Self::Return {
        <Self as DefaultGuardFormatter>::local_freq(&self, freq_ref)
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

    fn fast_and(&self, inner: Vec<StreamReference>) -> Self::Return {
        <Self as DefaultGuardFormatter>::fast_and(&self, inner)
    }

    fn fast_or(&self, inner: Vec<StreamReference>) -> Self::Return {
        <Self as DefaultGuardFormatter>::fast_or(&self, inner)
    }
}
