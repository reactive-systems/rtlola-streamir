use std::collections::{HashMap, HashSet};

use itertools::Itertools;

use crate::ir::{memory::Memory, Guard, IfStmt, OutputReference, Stmt, StreamReference};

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
                let (iterated, uniterated): (Vec<_>, Vec<_>) =
                    inner.into_iter().partition_map(|stmt| match stmt {
                        Stmt::Iterate { sr, stmt } => itertools::Either::Left((sr, stmt)),
                        stmt => itertools::Either::Right(stmt),
                    });
                let num_iterated = iterated.len();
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
                let iterated: Vec<Stmt> = iterated
                    .into_iter()
                    .map(|(sr, stmt)| Stmt::Iterate {
                        sr,
                        stmt: Box::new(Stmt::parallel(stmt)),
                    })
                    .collect();
                let cs = if num_iterated == iterated.len() {
                    ChangeSet::default()
                } else {
                    ChangeSet::local_change()
                };
                Ok((Stmt::parallel(iterated.into_iter().chain(uniterated)), cs))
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
