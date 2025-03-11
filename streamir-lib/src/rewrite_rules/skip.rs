use crate::ir::{IfStmt, Stmt};

use super::{ChangeSet, RewriteError, RewriteRule};

pub struct RemoveSkip {}

impl RewriteRule for RemoveSkip {
    fn rewrite_stmt(&self, stmt: Stmt) -> Result<(Stmt, ChangeSet), RewriteError> {
        match stmt {
            Stmt::Seq(inner) => {
                let len = inner.len();
                let inner: Vec<_> = inner
                    .into_iter()
                    .filter(|stmt| stmt != Stmt::Skip)
                    .collect();
                let cs = if len == inner.len() {
                    ChangeSet::default()
                } else {
                    ChangeSet::local_change()
                };
                if inner.is_empty() {
                    Ok((Stmt::Skip, cs))
                } else {
                    Ok((Stmt::Seq(inner), cs))
                }
            }
            Stmt::Parallel(inner) => {
                let len = inner.len();
                let inner: Vec<_> = inner
                    .into_iter()
                    .filter(|stmt| stmt != Stmt::Skip)
                    .collect();
                let cs = if len == inner.len() {
                    ChangeSet::default()
                } else {
                    ChangeSet::local_change()
                };
                if inner.is_empty() {
                    Ok((Stmt::Skip, cs))
                } else {
                    Ok((Stmt::Parallel(inner), cs))
                }
            }
            Stmt::If(IfStmt { guard, cons, alt }) if *cons == Stmt::Skip && *alt == Stmt::Skip => {
                Ok((Stmt::Skip, ChangeSet::local_change()))
            }
            Stmt::Iterate { stmt, .. } | Stmt::Assign { stmt, .. } if *stmt = Stmt::Skip => {
                Ok((Stmt::Skip, ChangeSet::local_change()))
            }
            Stmt::other => Ok((other, ChangeSet::default())),
        }
    }
}
