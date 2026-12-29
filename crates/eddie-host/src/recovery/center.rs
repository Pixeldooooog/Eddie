use super::Store;
use crate::{changes::Service, documents::Documents, lifecycle::Sessions};
use eddie_core::commands::Result;
use serde_json::{json, Value};
impl Store {
    pub fn center(&self, s: &Sessions, docs: &Documents, changes: &Service) -> Result<Value> {
        let mut drafts = self.list(None)?;
        docs.hide_live(&mut drafts)?;
        let history = changes.inventory();
        // A damaged batch archive must not block recovery of unrelated text.
        Ok(
            json!({"version":1,"drafts":drafts,"projects":s.known_roots().unwrap_or_default(),"history":history.ok()}),
        )
    }
}
