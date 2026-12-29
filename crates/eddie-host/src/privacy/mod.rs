//! A deletion names one version of one local record. Never accept a filesystem path.
use crate::{changes::Service, documents::Documents, lifecycle::Sessions, recovery::Store};
use eddie_core::commands::{Fault, Result};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Delete {
    Draft {
        root: String,
        id: String,
        version: u32,
    },
    Recent {
        root: String,
        id: String,
    },
    History {
        root: String,
        id: String,
        revision: String,
        baseline: bool,
    },
}
impl Delete {
    pub fn apply(
        self,
        s: &Sessions,
        docs: &Documents,
        drafts: &Store,
        changes: &Service,
    ) -> Result<bool> {
        match self {
            Self::Draft { root, id, version } => {
                docs.check_inactive(&id)?;
                let d = drafts.get(&id)?;
                if d.root != root || d.document_version != version {
                    return Err(Fault::Stale);
                }
                drafts.remove(&root, &id, version, true)?;
            }
            Self::Recent { root, id } => s.forget_recent(&id, &root)?,
            Self::History {
                root,
                id,
                revision,
                baseline,
            } => changes.forget_record(&root, &id, &revision, baseline)?,
        }
        Ok(true)
    }
}
