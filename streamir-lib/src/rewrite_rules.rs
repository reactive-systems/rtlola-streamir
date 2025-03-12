use std::{
    collections::HashSet,
    ops::{Add, AddAssign},
};

use crate::ir::{memory::Memory, IfStmt, Stmt, StreamIr, StreamReference};
mod assign;
pub mod combine_if;
pub mod combine_seq;
mod skip;

#[derive(Debug, Clone)]
enum LocalChangeInstruction {
    ReplaceStmt(Stmt),
}

impl LocalChangeInstruction {
    fn apply(self) -> Stmt {
        match self {
            LocalChangeInstruction::ReplaceStmt(stmt) => stmt,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum GlobalChangeInstruction {
    ReplaceMemory(StreamReference, Memory),
}

impl GlobalChangeInstruction {
    fn apply(self, ir: &mut StreamIr) {
        match self {
            GlobalChangeInstruction::ReplaceMemory(sr, memory) => {
                *ir.sr2memory.get_mut(&sr).unwrap() = memory
            }
        }
    }
}

type GlobalChangeSet = HashSet<GlobalChangeInstruction>;

#[derive(Debug, Clone, Default)]
pub struct ChangeSet {
    local_change: bool,
    global_instructions: GlobalChangeSet,
}

impl ChangeSet {
    fn local_change() -> ChangeSet {
        ChangeSet {
            local_change: true,
            global_instructions: HashSet::new(),
        }
    }
}

impl Add<ChangeSet> for ChangeSet {
    type Output = ChangeSet;

    fn add(self, rhs: ChangeSet) -> Self::Output {
        let global_instructions = self
            .global_instructions
            .union(&rhs.global_instructions)
            .cloned()
            .collect();
        Self {
            local_change: self.local_change || rhs.local_change,
            global_instructions,
        }
    }
}

impl AddAssign for ChangeSet {
    fn add_assign(&mut self, rhs: Self) {
        let ChangeSet {
            local_change,
            global_instructions,
        } = rhs;
        self.global_instructions.extend(global_instructions);
        self.local_change |= local_change;
    }
}

pub enum RewriteError {}

pub trait RewriteRule {
    fn rewrite_stmt(&self, stmt: Stmt) -> Result<(Stmt, ChangeSet), RewriteError> {
        Ok((stmt, ChangeSet::default()))
    }
}

pub struct Rewriter {
    rules: Vec<Box<dyn RewriteRule>>,
}

impl Rewriter {
    pub fn all() -> Self {
        let all = vec![];
        Self { rules: all }
    }

    pub fn run(&self, mut ir: StreamIr) -> Result<StreamIr, RewriteError> {
        let mut changed = true;
        while changed {
            (ir, changed) = self.apply(ir)?;
        }
        Ok(ir)
    }

    fn apply(&self, ir: StreamIr) -> Result<(StreamIr, bool), RewriteError> {
        let StreamIr {
            stmt,
            sr2memory,
            wref2window,
            lref2lfreq,
        } = ir;
        let (stmt, cs) = self.apply_stmt(stmt)?;
        let mut new_ir = StreamIr {
            stmt,
            sr2memory,
            wref2window,
            lref2lfreq,
        };
        let ChangeSet {
            local_change,
            global_instructions,
        } = cs;
        let changed = local_change || !global_instructions.is_empty();
        for i in global_instructions {
            i.apply(&mut new_ir);
        }
        Ok((new_ir, changed))
    }

    fn apply_stmt(&self, mut stmt: Stmt) -> Result<(Stmt, ChangeSet), RewriteError> {
        let mut cs = ChangeSet::default();
        for rule in &self.rules {
            stmt = match stmt {
                old @ (Stmt::Skip
                | Stmt::Input(_)
                | Stmt::Shift(_)
                | Stmt::Spawn { .. }
                | Stmt::Eval { .. }
                | Stmt::Close(_)) => old,
                Stmt::Seq(stmts) => {
                    let inner = stmts
                        .into_iter()
                        .map(|stmt| {
                            let (stmt, c) = self.apply_stmt(stmt)?;
                            cs += c;
                            Ok(stmt)
                        })
                        .collect::<Result<_, _>>()?;
                    Stmt::Seq(inner)
                }
                Stmt::Parallel(stmts) => {
                    let inner = stmts
                        .into_iter()
                        .map(|stmt| {
                            let (stmt, c) = self.apply_stmt(stmt)?;
                            cs += c;
                            Ok(stmt)
                        })
                        .collect::<Result<_, _>>()?;
                    Stmt::Parallel(inner)
                }
                Stmt::If(IfStmt { guard, cons, alt }) => {
                    let (cons, cons_cs) = self.apply_stmt(*cons)?;
                    let (alt, alt_cs) = self.apply_stmt(*alt)?;
                    cs += cons_cs + alt_cs;
                    Stmt::If(IfStmt {
                        guard,
                        cons: Box::new(cons),
                        alt: Box::new(alt),
                    })
                }
                Stmt::Iterate { sr, stmt } => {
                    let (stmt, c) = self.apply_stmt(*stmt)?;
                    cs += c;
                    Stmt::Iterate {
                        sr,
                        stmt: Box::new(stmt),
                    }
                }
                Stmt::Assign {
                    parameter_expr,
                    sr,
                    stmt,
                } => {
                    let (stmt, c) = self.apply_stmt(*stmt)?;
                    cs += c;
                    Stmt::Assign {
                        parameter_expr,
                        sr,
                        stmt: Box::new(stmt),
                    }
                }
            };
            let (new_stmt, cur_cs) = rule.rewrite_stmt(stmt)?;
            stmt = new_stmt;
            cs += cur_cs
        }
        Ok((stmt, cs))
    }
}
