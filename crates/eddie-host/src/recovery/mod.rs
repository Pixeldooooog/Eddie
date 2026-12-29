//! Unsent editor content. No runtime tickets, executable settings or credentials.
mod center;
mod store;
use crate::{documents::Documents, lifecycle::Sessions};
use eddie_core::{
    commands::{Fault, Result},
    documents::{Edit, Recovery},
    workspace::{Access, Ticket},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use store::Store;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Summary {
    pub id: String,
    pub root: String,
    pub path: String,
    pub at: u64,
    pub document_version: u32,
    pub size: u64,
}
impl From<&Recovery> for Summary {
    fn from(r: &Recovery) -> Self {
        Self {
            id: r.id.clone(),
            root: r.root.clone(),
            path: r.path.clone(),
            at: r.at,
            document_version: r.document_version,
            size: r.text.len() as u64,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Checkpoint {
        edit: Edit,
    },
    List {
        ticket: Ticket,
    },
    Fetch {
        ticket: Ticket,
        id: String,
    },
    Clear {
        ticket: Ticket,
        lease: String,
        version: u32,
    },
    Discard {
        ticket: Ticket,
        id: String,
        version: u32,
    },
}
impl Store {
    pub fn run(
        &self,
        sessions: &Sessions,
        docs: &Documents,
        window: &str,
        action: Action,
    ) -> Result<Value> {
        let ticket = match &action {
            Action::Checkpoint { edit } => &edit.location.ticket,
            Action::List { ticket }
            | Action::Fetch { ticket, .. }
            | Action::Clear { ticket, .. }
            | Action::Discard { ticket, .. } => ticket,
        };
        let access = if matches!(action, Action::Checkpoint { .. } | Action::Clear { .. }) {
            Access::Edit
        } else {
            Access::Browse
        };
        let grant = sessions.grant(window, ticket, access)?;
        let root = &grant.ticket.root;
        let value = match action {
            Action::Checkpoint { edit } => {
                serde_json::to_value(docs.checkpoint(&grant, self, edit)?)
            }
            Action::List { .. } => {
                let mut rows = self.list(Some(root))?;
                docs.hide_live(&mut rows)?;
                serde_json::to_value(rows)
            }
            Action::Fetch { id, .. } => {
                docs.check_inactive(&id)?;
                let record = self.get(&id)?;
                if &record.root != root {
                    return Err(Fault::Forbidden);
                }
                serde_json::to_value(record)
            }
            Action::Clear { lease, version, .. } => {
                docs.clear_checkpoint(&grant, self, &lease, version)?;
                Ok(Value::Bool(true))
            }
            Action::Discard { id, version, .. } => {
                let _live = grant.guard(Access::Browse)?;
                docs.check_inactive(&id)?;
                self.remove(root, &id, version, true)?;
                Ok(Value::Bool(true))
            }
        };
        value.map_err(|_| Fault::Invalid)
    }
}
