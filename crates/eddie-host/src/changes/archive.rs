//! Immutable before-images, small durable receipts. A lost receipt is never
//! inferred from a matching file on disk or replayed at startup.
use super::now;
use crate::{io, local};
use eddie_core::{
    changes::{Baseline, Journal, Phase, Receipt},
    commands::{Fault, Result},
    workspace::VERSION,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX: u64 = 100 * 1024 * 1024;
const QUOTA: u64 = 256 * 1024 * 1024;
const DAY: u64 = 86_400_000;
const LIST: u64 = 4 * 1024 * 1024;

pub(super) struct Archive(pub PathBuf);
fn validate(id: &str) -> Result<()> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Fault::Invalid);
    }
    Ok(())
}
fn required<T: serde::de::DeserializeOwned>(path: &Path, limit: u64) -> Result<T> {
    local::load(path, limit)?.ok_or(Fault::NoPreimage)
}
impl Archive {
    fn path(&self, id: &str, ext: &str) -> Result<PathBuf> {
        validate(id)?;
        local::private(&self.0)?;
        Ok(self.0.join(format!("{id}.{ext}")))
    }
    fn reserve(&self, extra: u64, is_base: bool) -> Result<()> {
        local::private(&self.0)?;
        let time = now()?;
        let mut count = 0;
        let mut size = extra;
        for (i, item) in fs::read_dir(&self.0).map_err(io)?.enumerate() {
            if i >= 4096 {
                return Err(Fault::Limit);
            }
            let item = item.map_err(io)?;
            let p = item.path();
            let Some(id) = p
                .file_stem()
                .and_then(|v| v.to_str())
                .filter(|s| validate(s).is_ok())
            else {
                continue;
            };
            let ext = p.extension().and_then(|v| v.to_str()).unwrap_or_default();
            let meta = match fs::symlink_metadata(&p) {
                Ok(meta) => meta,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(io(e)),
            };
            if !meta.is_file() {
                return Err(Fault::Unsupported);
            }
            let old = meta
                .modified()
                .ok()
                .and_then(|m| m.elapsed().ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            // Never evict unresolved journals just to accommodate a new one.
            if ext == "base" && old > DAY && self.baseline(id).is_ok() {
                fs::remove_file(&p).map_err(io)?;
                continue;
            }
            if ext == "plan"
                && old > 7 * DAY
                && self
                    .history(id)
                    .is_ok_and(|j| j.at.saturating_add(7 * DAY) < time && j.receipt().complete)
            {
                fs::remove_file(&p).map_err(io)?;
                let _ = fs::remove_file(p.with_extension("state"));
                continue;
            }
            if (is_base && ext == "base") || (!is_base && ext == "plan") {
                count += 1
            }
            size = size.saturating_add(meta.len());
        }
        if extra > MAX || size > QUOTA || count >= if is_base { 64 } else { 128 } {
            return Err(Fault::Limit);
        }
        Ok(())
    }
    pub fn save(&self, base: &Baseline) -> Result<()> {
        self.reserve(
            serde_json::to_vec(base).map_err(|_| Fault::Invalid)?.len() as u64,
            true,
        )?;
        local::store(&self.path(&base.id, "base")?, base)
    }
    pub fn baseline(&self, id: &str) -> Result<Baseline> {
        let v: Baseline = required(&self.path(id, "base")?, MAX)?;
        if v.version != VERSION || v.id != id {
            return Err(Fault::Unsupported);
        }
        Ok(v)
    }
    pub fn forget(&self, id: &str) -> Result<()> {
        self.baseline(id)?;
        fs::remove_file(self.path(id, "base")?).map_err(io)
    }
    pub fn record(&self, j: &Journal) -> Result<()> {
        if j.entries.iter().all(|e| e.phase == Phase::Pending) {
            self.reserve(
                serde_json::to_vec(j).map_err(|_| Fault::Invalid)?.len() as u64 + LIST,
                false,
            )?;
            local::store(&self.path(&j.id, "plan")?, j)?;
        }
        local::store(&self.path(&j.id, "state")?, &j.receipt())
    }
    pub fn history(&self, id: &str) -> Result<Journal> {
        let mut j: Journal = required(&self.path(id, "plan")?, MAX)?;
        if j.id != id || j.version != VERSION || j.entries.is_empty() || j.entries.len() > 200 {
            return Err(Fault::Unsupported);
        }
        let Some(state) = local::load::<Receipt>(&self.path(id, "state")?, LIST)? else {
            return Ok(j);
        };
        if state.id != id
            || state.at != j.at
            || state.version != VERSION
            || state.entries.len() != j.entries.len()
        {
            return Err(Fault::Unsupported);
        }
        for (entry, outcome) in j.entries.iter_mut().zip(state.entries) {
            if entry.path != outcome.path
                || (matches!(outcome.phase, Phase::Applied | Phase::Reverted)
                    && outcome
                        .saved
                        .as_ref()
                        .is_none_or(|s| s.digest != entry.digest))
            {
                return Err(Fault::Unsupported);
            }
            entry.phase = outcome.phase;
            entry.saved = outcome.saved;
        }
        if state.complete != j.receipt().complete {
            return Err(Fault::Unsupported);
        }
        Ok(j)
    }
    pub fn receipts(&self, root: Option<&str>) -> Result<Vec<Receipt>> {
        local::private(&self.0)?;
        let mut list = vec![];
        for entry in fs::read_dir(&self.0).map_err(io)?.take(4097) {
            let path = entry.map_err(io)?.path();
            if path.extension().is_some_and(|s| s == "plan") {
                let id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or(Fault::Invalid)?;
                let j = self.history(id)?;
                if root.is_none_or(|r| r == j.root) {
                    list.push(j.receipt())
                }
                if list.len() > 128 {
                    return Err(Fault::Limit);
                }
            }
        }
        list.sort_by_key(|r| std::cmp::Reverse(r.at));
        Ok(list)
    }
}
