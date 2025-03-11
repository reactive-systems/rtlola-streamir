use crate::ir::Stmt;

use super::{ChangeSet, RewriteError, RewriteRule};

pub struct CombineSeq {}

impl RewriteRule for CombineSeq {
    fn rewrite_stmt(&self, stmt: Stmt) -> Result<(Stmt, ChangeSet), RewriteError> {
        match stmt {
            Stmt::Seq(inner) => {
                let len = inner.len();
                let inner: Vec<_> = inner
                    .into_iter()
                    .map(|stmt| match stmt {
                        Stmt::Seq(inner) => inner,
                        stmt => vec![stmt],
                    })
                    .flatten()
                    .collect();
                let cs = if len == inner.len() {
                    ChangeSet::default()
                } else {
                    ChangeSet::local_change()
                };
                Ok((Stmt::Seq(inner), cs))
            }
            stmt => Ok((stmt, ChangeSet::default())),
        }
    }
}
