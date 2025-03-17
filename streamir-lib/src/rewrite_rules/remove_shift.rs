use crate::ir::{
    memory::{StreamBuffer, StreamMemory},
    Stmt,
};

use super::{ChangeSet, RewriteRule};

#[derive(Debug)]
pub struct RemoveShift {}

impl RewriteRule for RemoveShift {
    fn rewrite_stmt(
        &self,
        stmt: crate::ir::Stmt,
        memory: &std::collections::HashMap<crate::ir::StreamReference, crate::ir::memory::Memory>,
    ) -> Result<(crate::ir::Stmt, super::ChangeSet), super::RewriteError> {
        match stmt {
            Stmt::Shift(sr) => {
                let can_be_removed = match &memory.get(&sr).unwrap().buffer {
                    StreamMemory::NoMemory | StreamMemory::Static(StreamBuffer::SingleValue) => {
                        true
                    }
                    StreamMemory::Static(_)
                    | StreamMemory::Dynamic { .. }
                    | StreamMemory::Instances { .. } => false,
                };
                if can_be_removed {
                    Ok((Stmt::Skip, ChangeSet::local_change()))
                } else {
                    Ok((Stmt::Shift(sr), ChangeSet::default()))
                }
            }
            other => Ok((other, ChangeSet::default())),
        }
    }
}
