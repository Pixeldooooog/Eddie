use super::{archive::Archive, Service};
use crate::{documents::disk, io, lifecycle::Grant, lock};
use eddie_core::{
    changes::Before,
    commands::{Fault, Result},
};
use serde::Serialize;
use std::fs;

#[derive(Serialize)]
pub struct Record {
    pub root: String,
    pub revision: String,
    pub id: String,
    pub at: u64,
    pub complete: bool,
    pub count: usize,
    pub baseline: bool,
}
impl Archive {
    pub(super) fn records(&self) -> Result<Vec<Record>> {
        crate::local::private(&self.0)?;
        let mut out = Vec::new();
        for (i, entry) in fs::read_dir(&self.0).map_err(io)?.enumerate() {
            if i >= 4096 {
                return Err(Fault::Limit);
            }
            let path = entry.map_err(io)?.path();
            let Some(ext @ ("base" | "plan")) = path.extension().and_then(|s| s.to_str()) else {
                continue;
            };
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or(Fault::Unsupported)?;
            let item = if ext == "base" {
                let b = self.baseline(id)?;
                Record {
                    revision: b.id.clone(),
                    root: b.root,
                    id: b.id,
                    at: b.at,
                    complete: true,
                    count: b.seeds.len(),
                    baseline: true,
                }
            } else {
                let j = self.history(id)?;
                Record {
                    revision: digest(&j)?,
                    complete: j.receipt().complete,
                    root: j.root,
                    id: j.id,
                    at: j.at,
                    count: j.entries.len(),
                    baseline: false,
                }
            };
            out.push(item);
            if out.len() > 192 {
                return Err(Fault::Limit);
            }
        }
        out.sort_by_key(|r| std::cmp::Reverse(r.at));
        Ok(out)
    }
}
#[derive(Serialize)]
pub struct Check {
    pub path: String,
    pub phase: eddie_core::changes::Phase,
    pub observed: &'static str,
}
fn digest(j: &eddie_core::changes::Journal) -> Result<String> {
    Ok(disk::digest(
        &serde_json::to_vec(&j.receipt()).map_err(|_| Fault::Invalid)?,
    ))
}
impl Service {
    pub fn forget_record(
        &self,
        root: &str,
        id: &str,
        revision: &str,
        baseline: bool,
    ) -> Result<()> {
        let _write = lock(&self.writes)?;
        let mut book = lock(&self.book)?;
        if baseline {
            if self.archive.baseline(id)?.root != root || revision != id {
                return Err(Fault::Stale);
            }
            if book.active.get(id).is_some_and(|s| s.ended.is_none()) {
                return Err(Fault::Busy);
            }
            self.archive.forget(id)?;
            book.active.remove(id);
            book.previews.retain(|_, p| p.source.as_deref() != Some(id));
        } else {
            let j = self.archive.history(id)?;
            if j.root != root || digest(&j)? != revision {
                return Err(Fault::Stale);
            }
            let path = self.archive.0.join(format!("{id}.plan"));
            fs::remove_file(&path).map_err(io)?;
            if let Err(e) = fs::remove_file(path.with_extension("state")) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(Fault::Partial);
                }
            }
            book.previews
                .retain(|_, q| q.batch.undo.as_deref() != Some(id));
        }
        Ok(())
    }
    pub fn inventory(&self) -> Result<Vec<Record>> {
        let _lock = lock(&self.writes)?;
        self.archive.records()
    }
    pub fn reconcile(&self, g: &Grant, id: &str) -> Result<Vec<Check>> {
        let _lock = lock(&self.writes)?;
        let j = self.archive.history(id)?;
        if j.root != g.ticket.root {
            return Err(Fault::Forbidden);
        }
        let mut checks = Vec::new();
        for e in j.entries {
            g.check()?;
            let observed = match g
                .boundary
                .file(&e.path)
                .and_then(|f| disk::read(f, disk::LIMIT))
            {
                Ok((_, r)) if r.digest == e.digest => "target",
                Ok((_, r)) if matches!(e.before,Before::Text{ref disk,..} if disk.digest==r.digest) => {
                    "original"
                }
                Ok(_) => "different",
                Err(Fault::Missing) => "missing",
                Err(_) => "unknown",
            };
            checks.push(Check {
                path: e.path,
                phase: e.phase,
                observed,
            });
        }
        g.check()?;
        Ok(checks)
    }
}
