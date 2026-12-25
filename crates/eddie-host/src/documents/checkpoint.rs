use super::Documents;
use crate::{
    lifecycle::Grant,
    lock,
    recovery::{Store, Summary},
};
use eddie_core::{
    commands::{Fault, Result},
    documents::{Edit, Recovery},
    workspace::{Access, VERSION},
};
use std::time::{SystemTime, UNIX_EPOCH};

impl Documents {
    pub fn checkpoint(&self, g: &Grant, store: &Store, edit: Edit) -> Result<Summary> {
        if g.ticket != edit.location.ticket {
            return Err(Fault::Expired);
        }
        let _live = g.guard(Access::Edit)?;
        let writers = lock(&self.writers)?;
        let w = writers
            .get(&edit.lease)
            .filter(|w| w.path == edit.location.path && w.token == g.ticket.token)
            .ok_or(Fault::Expired)?;
        if edit.document_version < w.version || edit.disk != w.disk {
            return Err(Fault::Stale);
        }
        let meta = store.put(Recovery {
            id: w.recovery.clone(),
            version: VERSION,
            root: g.ticket.root.clone(),
            path: edit.location.path,
            at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Fault::Unavailable)?
                .as_millis() as u64,
            disk: edit.disk,
            document_version: edit.document_version,
            format: edit.format,
            text: edit.text,
        })?;
        Ok(meta)
    }
    pub fn clear_checkpoint(
        &self,
        g: &Grant,
        store: &Store,
        lease: &str,
        version: u32,
    ) -> Result<()> {
        let _live = g.guard(Access::Edit)?;
        let mut writers = lock(&self.writers)?;
        let w = writers
            .get_mut(lease)
            .filter(|w| w.token == g.ticket.token)
            .ok_or(Fault::Expired)?;
        if version < w.version {
            return Err(Fault::Stale);
        }
        store.remove(&g.ticket.root, &w.recovery, version, false)?;
        w.version = version;
        Ok(())
    }
    pub fn check_inactive(&self, id: &str) -> Result<()> {
        if lock(&self.writers)?.values().any(|w| w.recovery == id) {
            return Err(Fault::Busy);
        }
        Ok(())
    }
    pub fn hide_live(&self, list: &mut Vec<Summary>) -> Result<()> {
        let writers = lock(&self.writers)?;
        list.retain(|item| !writers.values().any(|w| w.recovery == item.id));
        Ok(())
    }
}

#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Discard {
    lease: String,
    version: u32,
}

impl Documents {
    /// Only after a successful session change. A cancelled native picker keeps every checkpoint.
    pub fn retire(
        &self,
        store: &Store,
        ticket: &eddie_core::workspace::Ticket,
        discard: &[Discard],
    ) -> Result<()> {
        let writers = lock(&self.writers)?;
        for d in discard {
            if let Some(w) = writers
                .get(&d.lease)
                .filter(|w| w.token == ticket.token && w.version <= d.version)
            {
                store.remove(&ticket.root, &w.recovery, d.version, false)?;
            }
        }
        Ok(())
    }
}
