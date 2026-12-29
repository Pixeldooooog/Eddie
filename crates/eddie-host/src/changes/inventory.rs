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
impl Service {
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
