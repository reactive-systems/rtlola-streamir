use std::{collections::HashMap, time::Duration};

use expressions::Expr;
pub use lowering::livetime_equivalences::LivetimeEquivalences;
use memory::Memory;
use rtlola_frontend::mir;
use windows::Window;
mod display;
pub mod expressions;
mod lowering;
pub mod memory;
pub(crate) mod parse;
mod print;
pub mod windows;
pub use lowering::LoweringError;
pub use print::DebugFormatter;

#[derive(Debug, Clone)]
pub struct StreamIr {
    pub stmt: Stmt,
    pub sr2memory: HashMap<StreamReference, Memory>,
    pub wref2window: HashMap<WindowReference, Window>,
    pub lref2lfreq: HashMap<LocalFreqRef, LocalFreq>,
    pub livetime_equivalences: LivetimeEquivalences,
}

impl StreamIr {
    fn stream_memory(&self, sr: StreamReference) -> &Memory {
        &self.sr2memory[&sr]
    }

    fn name(&self, sr: StreamReference) -> &str {
        &self.stream_memory(sr).name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Skip,
    Seq(Vec<Stmt>),
    Parallel(Vec<Stmt>),
    Shift(StreamReference),
    Input(InputReference),
    Spawn {
        sr: OutputReference,
        with: Option<Expr>,
        local_frequencies: Vec<LocalFreqRef>,
        windows: Vec<WindowReference>,
    },
    Eval {
        sr: OutputReference,
        with: Expr,
    },
    Close {
        sr: OutputReference,
        local_frequencies: Vec<LocalFreqRef>,
        windows: Vec<WindowReference>,
    },
    If(IfStmt),
    Iterate {
        sr: OutputReference,
        stmt: Box<Stmt>,
    },
    Assign {
        parameter_expr: Vec<Expr>,
        sr: OutputReference,
        stmt: Box<Stmt>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IfStmt {
    pub(crate) guard: Guard,
    pub(crate) cons: Box<Stmt>,
    pub(crate) alt: Box<Stmt>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guard {
    Stream(StreamReference),
    Alive(StreamReference),
    Dynamic(Expr),
    GlobalFreq(Duration),
    LocalFreq(LocalFreqRef),
    And { lhs: Box<Guard>, rhs: Box<Guard> },
    Or { lhs: Box<Guard>, rhs: Box<Guard> },
    Constant(bool),
    FastAnd(Vec<StreamReference>),
    FastOr(Vec<StreamReference>),
}

impl Guard {
    pub fn eq_liveness(&self, other: &Self, livetime_equivalences: &LivetimeEquivalences) -> bool {
        match (self, other) {
            (Self::Stream(l0), Self::Stream(r0)) => l0 == r0,
            (Self::Alive(l0), Self::Alive(r0)) => livetime_equivalences.is_equivalent(*l0, *r0),
            (Self::Dynamic(l0), Self::Dynamic(r0)) => l0 == r0,
            (Self::GlobalFreq(l0), Self::GlobalFreq(r0)) => l0 == r0,
            (Self::LocalFreq(l0), Self::LocalFreq(r0)) => l0 == r0,
            (
                Self::And {
                    lhs: l_lhs,
                    rhs: l_rhs,
                },
                Self::And {
                    lhs: r_lhs,
                    rhs: r_rhs,
                },
            ) => {
                l_lhs.eq_liveness(r_lhs, livetime_equivalences)
                    && l_rhs.eq_liveness(r_rhs, livetime_equivalences)
            }
            (
                Self::Or {
                    lhs: l_lhs,
                    rhs: l_rhs,
                },
                Self::Or {
                    lhs: r_lhs,
                    rhs: r_rhs,
                },
            ) => {
                l_lhs.eq_liveness(r_lhs, livetime_equivalences)
                    && l_rhs.eq_liveness(r_rhs, livetime_equivalences)
            }
            (Self::Constant(l0), Self::Constant(r0)) => l0 == r0,
            _ => false,
        }
    }
}

pub type LocalFreqRef = usize;

#[derive(Debug, Clone, Copy)]
pub struct LocalFreq {
    pub dur: Duration,
    pub sr: StreamReference,
    pub reference: LocalFreqRef,
}

impl PartialEq for LocalFreq {
    fn eq(&self, other: &Self) -> bool {
        self.dur == other.dur && self.sr == other.sr
    }
}

impl Eq for LocalFreq {}

/// Allows for referencing an input stream within the specification.
pub type InputReference = usize;
/// Allows for referencing an output stream within the specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum OutputReference {
    Unparameterized(usize),
    Parameterized(usize),
}

impl OutputReference {
    pub fn unparameterized_idx(self) -> usize {
        match self {
            OutputReference::Parameterized(_) => unreachable!(),
            OutputReference::Unparameterized(i) => i,
        }
    }

    pub fn parameterized_idx(self) -> usize {
        match self {
            OutputReference::Unparameterized(_) => unreachable!(),
            OutputReference::Parameterized(i) => i,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum StreamReference {
    In(InputReference),
    Out(OutputReference),
}

impl StreamReference {
    /// Returns the [InputReference] from a Streamreference
    pub fn in_idx(self) -> InputReference {
        match self {
            StreamReference::In(i) => i,
            StreamReference::Out(_) => unreachable!("Called in_idx on an Outputstream"),
        }
    }

    /// Returns the [OutputReference] from a Streamreference
    pub fn out_idx(self) -> OutputReference {
        match self {
            StreamReference::In(_) => unreachable!("Called out_idx on an Inputstream"),
            StreamReference::Out(o) => o,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    Spawn,
    EvalWhen(usize),
    EvalWith(usize),
    Close,
}

impl From<mir::Origin> for Origin {
    fn from(value: mir::Origin) -> Self {
        match value {
            mir::Origin::Spawn => Origin::Spawn,
            mir::Origin::Filter(clause) => Origin::EvalWhen(clause),
            mir::Origin::Eval(clause) => Origin::EvalWith(clause),
            mir::Origin::Close => todo!(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WindowReference {
    Sliding(usize),
    Discrete(usize),
    Instance(usize),
}

impl WindowReference {
    pub fn idx(self) -> usize {
        match self {
            WindowReference::Sliding(i)
            | WindowReference::Discrete(i)
            | WindowReference::Instance(i) => i,
        }
    }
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

impl Type {
    /// Returns the type inside an Option, or the type itself, if not an option
    pub fn inner_ty(&self) -> &Type {
        if let Type::Option(inner) = self {
            inner
        } else {
            self
        }
    }
}
