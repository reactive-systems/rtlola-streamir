use std::collections::HashSet;

use itertools::Itertools;

use crate::ir::{Guard, IfStmt, Stmt};

use super::{ChangeSet, RewriteError, RewriteRule};

pub struct CombineIf {}

impl CombineIf {
    fn apply(lhs: Stmt, rhs: Stmt) -> Result<Stmt, (Stmt, Stmt)> {
        match (lhs, rhs) {
            (
                Stmt::If(IfStmt {
                    guard: lhs_g,
                    cons: lhs_cons,
                    alt: lhs_alt,
                }),
                Stmt::If(IfStmt {
                    guard: rhs_g,
                    cons: rhs_cons,
                    alt: rhs_alt,
                }),
            ) if lhs_g.eq(&rhs_g) => Ok(Stmt::If(IfStmt {
                guard: lhs_g,
                cons: Box::new(Stmt::seq([*lhs_cons, *rhs_cons])),
                alt: Box::new(Stmt::seq([*lhs_alt, *rhs_alt])),
            })),
            (lhs, rhs) => Err((lhs, rhs)),
        }
    }
}

impl RewriteRule for CombineIf {
    fn rewrite_stmt(&self, stmt: Stmt) -> Result<(Stmt, ChangeSet), RewriteError> {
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
                let (guarded, unguarded): (Vec<_>, Vec<_>) =
                    inner.into_iter().partition_map(|stmt| match stmt {
                        Stmt::If(IfStmt { guard, cons, alt }) => {
                            itertools::Either::Left((guard, cons, alt))
                        }
                        stmt => itertools::Either::Right(stmt),
                    });
                let num_guarded = guarded.len();
                let guarded = guarded.into_iter().fold(
                    Vec::new(),
                    |mut guarded: Vec<(Guard, Vec<Stmt>, Vec<Stmt>)>, (guard, cons, alt)| {
                        if let Some((_, conss, alts)) =
                            guarded.iter_mut().find(|(g, _, _)| g.eq(&guard))
                        {
                            conss.push(*cons);
                            alts.push(*alt);
                        } else {
                            guarded.push((guard, vec![*cons], vec![*alt]));
                        }
                        guarded
                    },
                );
                let guarded: Vec<Stmt> = guarded
                    .into_iter()
                    .map(|(g, cons, alt)| {
                        Stmt::If(IfStmt {
                            guard: g,
                            cons: Box::new(Stmt::parallel(cons)),
                            alt: Box::new(Stmt::parallel(alt)),
                        })
                    })
                    .collect();
                let cs = if num_guarded == guarded.len() {
                    ChangeSet::default()
                } else {
                    ChangeSet::local_change()
                };
                Ok((Stmt::parallel(guarded.into_iter().chain(unguarded)), cs))
            }
            stmt => Ok((stmt, ChangeSet::default())),
        }
    }
}
