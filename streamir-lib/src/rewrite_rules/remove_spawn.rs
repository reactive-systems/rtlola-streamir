use std::collections::HashMap;

use crate::ir::{
    memory::{Memory, StreamMemory},
    LivetimeEquivalences, Stmt, StreamReference,
};

use super::{ChangeSet, RewriteError, RewriteRule};

#[derive(Copy, Clone, Debug)]
/// Remove spawn statements when the stream lives for the whole runtime of the monitor
pub struct RemoveSpawn;

impl RewriteRule for RemoveSpawn {
    fn rewrite_stmt(
        &self,
        stmt: Stmt,
        memory: &HashMap<StreamReference, Memory>,
        _liveness_equivalences: &LivetimeEquivalences,
    ) -> Result<(Stmt, ChangeSet), RewriteError> {
        match stmt {
            Stmt::Spawn { sr, .. } => match &memory[&StreamReference::Out(sr)].buffer {
                StreamMemory::NoMemory | StreamMemory::Static(_) => {
                    Ok((Stmt::Skip, ChangeSet::local_change()))
                }
                StreamMemory::Dynamic {
                    buffer,
                    has_spawn,
                    has_close,
                } => todo!(),
                StreamMemory::Instances { buffer, parameter } => todo!(),
            },
            other => Ok((other, ChangeSet::default())),
        }
    }
}
