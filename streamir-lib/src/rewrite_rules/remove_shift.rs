use crate::ir::{
    memory::{StreamBuffer, StreamMemory},
    LivetimeEquivalences, Stmt,
};

use super::{ChangeSet, RewriteRule};

#[derive(Debug)]
pub struct RemoveShift {}

impl RewriteRule for RemoveShift {
    fn rewrite_stmt(
        &self,
        stmt: crate::ir::Stmt,
        memory: &std::collections::HashMap<crate::ir::StreamReference, crate::ir::memory::Memory>,
        _liveness_equivalences: &LivetimeEquivalences,
    ) -> Result<(crate::ir::Stmt, super::ChangeSet), super::RewriteError> {
        match stmt {
            Stmt::Shift(sr) => {
                let can_be_removed = match &memory.get(&sr).unwrap().buffer.buffer() {
                    None | Some(StreamBuffer::SingleValue) => true,
                    Some(StreamBuffer::Bounded(_) | StreamBuffer::UnBounded) => false,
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
