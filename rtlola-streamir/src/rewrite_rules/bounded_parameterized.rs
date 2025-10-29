use crate::{
    ir::{memory::StreamMemory, StreamReference, Tags},
    rewrite_rules::{ChangeSet, RewriteError, RewriteRule},
};

#[derive(Debug, Clone, Copy)]
/// Make the memory of parameterized streams bounded, if there is a bound annotated
pub struct BoundedParameterized;

impl RewriteRule for BoundedParameterized {
    fn rewrite_memory(
        &self,
        _sr: StreamReference,
        memory: StreamMemory,
        tags: &Tags,
    ) -> Result<(StreamMemory, ChangeSet), RewriteError> {
        if let Some(bound) = tags.get("bounded") {
            let Some(bound) = bound else {
                return Err(RewriteError::Other(
                    "Stream was annotated with \"bounded\", but no bound was given".into(),
                ));
            };
            let bound: usize = bound.parse().map_err(|_| {
                RewriteError::Other("Bound could not be parsed as unsigned integer".into())
            })?;
            match memory {
                StreamMemory::Instances { buffer, parameter } => Ok((
                    StreamMemory::BoundedInstances {
                        buffer,
                        parameter,
                        bound,
                    },
                    ChangeSet::local_change(),
                )),
                StreamMemory::BoundedInstances { .. } => Ok((memory, ChangeSet::default())),
                _ => Err(RewriteError::Other(
                    "Stream was annotated as bounded, but not parameterized".into(),
                )),
            }
        } else {
            Ok((memory, ChangeSet::default()))
        }
    }
}
