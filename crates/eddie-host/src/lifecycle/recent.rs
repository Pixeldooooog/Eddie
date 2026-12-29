use super::{Roots, Session, Sessions};
use crate::{local, lock};
use eddie_core::{
    commands::{Fault, Result},
    workspace::Workspace,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    version: u8,
    entries: Vec<Entry>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub(super) id: String,
    roots: Vec<(String, PathBuf)>,
}
#[derive(Serialize)]
pub struct Recent {
    pub id: String,
    pub names: Vec<String>,
}

impl Entry {
    pub(super) fn from(s: &Session) -> Result<Self> {
        let mut roots = Vec::new();
        for r in &s.state.roots {
            let key = &r.ticket.root;
            let path = s.roots.get(key).ok_or(Fault::Expired)?.path();
            roots.push((key.clone(), path));
        }
        Ok(Self {
            id: s.state.id.clone(),
            roots,
        })
    }
    pub(super) fn verify(&self, grants: &Roots) -> Result<()> {
        if self.roots.len() != grants.len()
            || self
                .roots
                .iter()
                .any(|(id, path)| grants.get(id).is_none_or(|b| b.path() != *path))
        {
            return Err(Fault::Changed);
        }
        Ok(())
    }
}
impl Sessions {
    fn history(&self) -> Result<History> {
        let file = self.data.join("recent.json");
        let h = local::load::<History>(&file, 1024 * 1024)?.unwrap_or(History {
            version: 1,
            entries: vec![],
        });
        if h.version != 1
            || h.entries.len() > 20
            || h.entries.iter().any(|e| {
                e.roots.len() > 32
                    || e.id.len() != 32
                    || !e.id.bytes().all(|b| b.is_ascii_hexdigit())
            })
        {
            return Err(Fault::Unsupported);
        }
        Ok(h)
    }
    pub(super) fn remember(&self, entry: Entry) -> Result<()> {
        let _guard = lock(&self.history)?;
        let mut h = self.history()?;
        h.entries
            .retain(|r| r.roots != entry.roots && r.id != entry.id);
        h.entries.insert(0, entry);
        h.entries.truncate(20);
        local::store(&self.data.join("recent.json"), &h)
    }
    pub fn known_roots(&self) -> Result<Vec<serde_json::Value>> {
        let _guard = lock(&self.history)?;
        let mut entries = Vec::new();
        for entry in self.history()?.entries {
            for (root, path) in entry.roots {
                entries.push(serde_json::json!({"root":root,"id":entry.id,"name":path.file_name().and_then(|s|s.to_str()).unwrap_or("…")}));
            }
        }
        Ok(entries)
    }
    pub fn forget_recent(&self, id: &str, root: &str) -> Result<()> {
        let _guard = lock(&self.history)?;
        let mut h = self.history()?;
        let entry = h
            .entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(Fault::Stale)?;
        if !entry.roots.iter().any(|(k, _)| k == root) {
            return Err(Fault::Stale);
        }
        entry.roots.retain(|(k, _)| k != root);
        h.entries.retain(|e| !e.roots.is_empty());
        local::store(&self.data.join("recent.json"), &h)
    }
    pub fn recent(&self) -> Result<Vec<Recent>> {
        let _guard = lock(&self.history)?;
        Ok(self
            .history()?
            .entries
            .into_iter()
            .map(|r| Recent {
                id: r.id,
                names: r
                    .roots
                    .iter()
                    .map(|(_, p)| {
                        let parent = p
                            .parent()
                            .and_then(|p| p.file_name())
                            .and_then(|s| s.to_str())
                            .unwrap_or("…");
                        format!(
                            "{parent}/{}",
                            p.file_name().and_then(|s| s.to_str()).unwrap_or("?")
                        )
                    })
                    .collect(),
            })
            .collect())
    }
    pub fn reopen(&self, window: &str, generation: u32, id: &str) -> Result<Workspace> {
        let entry = {
            let _guard = lock(&self.history)?;
            self.history()?
                .entries
                .into_iter()
                .find(|r| r.id == id)
                .ok_or(Fault::Missing)?
        };
        let paths = entry.roots.iter().map(|(_, p)| p.clone()).collect();
        self.select(window, generation, paths, false, Some(&entry))
    }
}
