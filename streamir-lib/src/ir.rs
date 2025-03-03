use std::{collections::HashMap, time::Duration};

use memory::Memory;
use windows::Window;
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
}

#[derive(Debug, Clone)]
pub struct Expr {
    ty: Type,
    kind: ExprKind,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Constant,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamReference {
    In(usize),
    Out(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowReference {}

#[derive(Debug, Clone, Copy)]
pub enum Type {}
