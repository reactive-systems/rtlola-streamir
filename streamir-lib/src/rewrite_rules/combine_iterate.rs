use std::collections::{HashMap, HashSet};

use itertools::Itertools;

use crate::ir::{
    expressions::Expr, memory::Memory, Guard, IfStmt, OutputReference, Stmt, StreamReference,
};

use super::{ChangeSet, RewriteError, RewriteRule};

#[derive(Debug)]
pub struct CombineIterate {}

impl CombineIterate {
    fn apply(lhs: Stmt, rhs: Stmt) -> Result<Stmt, (Stmt, Stmt)> {
        match (lhs, rhs) {
            (
                Stmt::Iterate {
                    sr: sr1,
                    stmt: stmt1,
                },
                Stmt::Iterate {
                    sr: sr2,
                    stmt: stmt2,
                },
            ) if sr1.eq(&sr2) => Ok(Stmt::Iterate {
                sr: sr1,
                stmt: Box::new(Stmt::seq([*stmt1, *stmt2])),
            }),
            (
                Stmt::Assign {
                    sr: sr1,
                    parameter_expr: exp1,
                    stmt: stmt1,
                },
                Stmt::Assign {
                    sr: _,
                    parameter_expr: exp2,
                    stmt: stmt2,
                },
            ) if exp1.eq(&exp2) => Ok(Stmt::Assign {
                sr: sr1,
                parameter_expr: exp1,
                stmt: Box::new(Stmt::seq([*stmt1, *stmt2])),
            }),
            (lhs, rhs) => Err((lhs, rhs)),
        }
    }
}

impl RewriteRule for CombineIterate {
    fn rewrite_stmt(
        &self,
        stmt: Stmt,
        _memory: &HashMap<StreamReference, Memory>,
    ) -> Result<(Stmt, ChangeSet), RewriteError> {
        match stmt {
            Stmt::Seq(inner) => {
                let old_length = inner.len();
                let inner: Vec<Stmt> = inner.into_iter().coalesce(Self::apply).collect();
                let cs = if old_length == inner.len() {
                    ChangeSet::default()
                } else {
                    ChangeSet::local_change()
                };
                Ok((Stmt::seq(inner), cs))
            }
            Stmt::Parallel(inner) => {
                let (iterated, assigned, other) = inner.into_iter().fold(
                    (Vec::new(), Vec::new(), Vec::new()),
                    |(mut iterated, mut assigned, mut other), stmt| {
                        match stmt {
                            Stmt::Iterate { sr, stmt } => {
                                iterated.push((sr, stmt));
                            }
                            Stmt::Assign {
                                sr,
                                parameter_expr,
                                stmt,
                            } => {
                                assigned.push((sr, parameter_expr, stmt));
                            }
                            stmt => other.push(stmt),
                        }
                        (iterated, assigned, other)
                    },
                );
                let num_iterated = iterated.len();
                let num_assigned = assigned.len();
                let iterated = iterated.into_iter().fold(
                    Vec::new(),
                    |mut iterated: Vec<(OutputReference, Vec<Stmt>)>, (sr, stmt)| {
                        if let Some((_, stmt2)) = iterated.iter_mut().find(|(sr1, _)| sr.eq(&sr1)) {
                            stmt2.push(*stmt);
                        } else {
                            iterated.push((sr, vec![*stmt]));
                        }
                        iterated
                    },
                );
                let assigned = assigned.into_iter().fold(
                    Vec::new(),
                    |mut assigned: Vec<(OutputReference, Vec<Expr>, Vec<Stmt>)>,
                     (sr, expr, stmt)| {
                        if let Some((_, _, stmt2)) = assigned.iter_mut().find(|(_, expr1, _)| {
                            expr.iter().zip(expr1.iter()).all(|(e1, e2)| e1.eq(e2))
                        }) {
                            stmt2.push(*stmt);
                        } else {
                            assigned.push((sr, expr, vec![*stmt]));
                        }
                        assigned
                    },
                );
                let iterated: Vec<Stmt> = iterated
                    .into_iter()
                    .map(|(sr, stmt)| {
                        let stmt = match stmt.len() {
                            0 => unreachable!(),
                            1 => stmt.into_iter().next().unwrap(),
                            2.. => Stmt::parallel(stmt),
                        };
                        Stmt::Iterate {
                            sr,
                            stmt: Box::new(stmt),
                        }
                    })
                    .collect();
                let assigned: Vec<Stmt> = assigned
                    .into_iter()
                    .map(|(sr, parameter_expr, stmt)| {
                        let stmt = match stmt.len() {
                            0 => unreachable!(),
                            1 => stmt.into_iter().next().unwrap(),
                            2.. => Stmt::parallel(stmt),
                        };
                        Stmt::Assign {
                            sr,
                            parameter_expr,
                            stmt: Box::new(stmt),
                        }
                    })
                    .collect();
                let cs = if num_iterated == iterated.len() && num_assigned == assigned.len() {
                    ChangeSet::default()
                } else {
                    ChangeSet::local_change()
                };
                let stmts = iterated
                    .into_iter()
                    .chain(assigned)
                    .chain(other)
                    .collect::<Vec<_>>();
                let stmt = match stmts.len() {
                    0 => unreachable!(),
                    1 => stmts.into_iter().next().unwrap(),
                    2.. => Stmt::parallel(stmts),
                };
                Ok((stmt, cs))
            }
            stmt => Ok((stmt, ChangeSet::default())),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        ir::parse::parse_ir,
        rewrite_rules::{
            combine_if::CombineIf, combine_iterate::CombineIterate, combine_seq::CombineSeq,
            skip::RemoveSkip, Rewriter,
        },
    };

    #[test]
    fn seq() {
        let ir = parse_ir(
            "seq {
                iterate 0
                    input 0;
                iterate 0
                    input 1
        }",
        );
        let reference = parse_ir(
            "iterate 0
                seq {
                    input 0;
                    input 1
                }
            fi
        ",
        );
        let rewriter = Rewriter::new(vec![
            Box::new(CombineIterate {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
        ]);
        let (res, changed) = rewriter.apply(ir).unwrap();
        assert!(changed);
        assert!(res.stmt.eq(&reference.stmt));
    }

    #[test]
    fn alive() {
        let ir = parse_ir(
            "seq {
                iterate 0
                    input 0;
                iterate 0
                    input 1
        }",
        );
        let reference = parse_ir(
            "iterate 0
                seq {
                    input 0;
                    input 1
                }
        ",
        );
        let rewriter = Rewriter::new(vec![
            Box::new(CombineIterate {}),
            Box::new(RemoveSkip {}),
            Box::new(CombineSeq {}),
        ]);
        let (res, changed) = rewriter.apply(ir).unwrap();
        assert!(changed);
        assert!(res.stmt.eq(&reference.stmt));
    }
}
