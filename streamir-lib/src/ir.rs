use std::{collections::HashMap, time::Duration};

use expressions::Expr;
use memory::Memory;
use windows::Window;
pub mod expressions;
mod lowering;
mod memory;
mod print;
mod windows;

#[derive(Debug, Clone)]
pub struct StreamIr {
    stmt: Stmt,
    sr2memory: HashMap<StreamReference, Memory>,
    wref2window: HashMap<WindowReference, Window>,
}

impl StreamIr {
    fn stream_memory(&self, sr: StreamReference) -> &Memory {
        &self.sr2memory[&sr]
    }

    fn name(&self, sr: StreamReference) -> &str {
        &self.stream_memory(sr).name
    }
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Skip,
    Seq(Vec<Stmt>),
    Parallel(Vec<Stmt>),
    Shift(StreamReference),
    Input(StreamReference),
    Spawn {
        sr: StreamReference,
        with: Option<Expr>,
    },
    Eval {
        sr: StreamReference,
        with: Expr,
    },
    Close(StreamReference),
    If(IfStmt),
    Iterate {
        sr: StreamReference,
        stmt: Box<Stmt>,
    },
    Assign {
        parameter_expr: Expr,
        sr: StreamReference,
        stmt: Box<Stmt>,
    },
}

#[derive(Debug, Clone)]
pub struct IfStmt {
    guard: Guard,
    cons: Box<Stmt>,
    alt: Box<Stmt>,
}

impl IfStmt {
    pub(crate) fn guard(&self) -> &Guard {
        &self.guard
    }

    pub(crate) fn cons(&self) -> &Stmt {
        &self.cons
    }

    pub(crate) fn alt(&self) -> Option<&Stmt> {
        (!matches!(*self.alt, Stmt::Skip)).then_some(self.alt.as_ref())
    }

    pub fn destruct(self) -> (Guard, Stmt, Option<Stmt>) {
        let IfStmt { guard, cons, alt } = self;
        (guard, *cons, (!matches!(*alt, Stmt::Skip)).then_some(*alt))
    }
}

#[derive(Debug, Clone)]
pub enum Guard {
    Stream(StreamReference),
    Alive(StreamReference),
    Dynamic(Expr),
    GlobalFreq(Duration),
    LocalFreq { dur: Duration, sr: StreamReference },
    And { lhs: Box<Guard>, rhs: Box<Guard> },
    Or { lhs: Box<Guard>, rhs: Box<Guard> },
    Constant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamReference {
    In(usize),
    Out(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowReference {
    Sliding(usize),
    Discrete(usize),
    Instance(usize),
}

/// Represents the type of a stream
#[derive(Clone, Debug, Hash, Eq, PartialEq, PartialOrd, Ord)]
pub enum Type {
    /// An signed integer with a specific number of bits
    Int(u16),
    /// An unsigned integer with a specific number of bits
    UInt(u16),
    /// A boolean
    Bool,
    /// A string
    String,
    /// A 32 bit floating point number
    Float32,
    /// A 64 bit floating point number
    Float64,
    /// An optional type
    Option(Box<Type>),
    /// A tuple type
    Tuple(Vec<Type>),
}
