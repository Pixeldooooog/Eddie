//! Project-local session snapshots and checked edits. All text written to disk
//! is recomputed from a one-shot preview owned by the current window.
mod archive;
mod inventory;
pub use inventory::Record;
mod baseline;
mod compare;
mod preview;
mod replace;
mod transaction;
pub use preview::Pick;
pub use transaction::Batch;
pub(crate) use transaction::Target;

use crate::{
    documents::Documents,
    files::operations::Operations,
    lifecycle::{Grant, Sessions},
    lock,
};
use archive::Archive;
use compare::Review;
use eddie_core::{
    changes::{Baseline, Binding, Comparison, Intent},
    commands::{Fault, Result},
    workspace::{Access, Ticket},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Mutex,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Fault::Unavailable)?
        .as_millis() as u64)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub ticket: Ticket,
    pub query: Action,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Begin {
        open: Vec<String>,
    },
    End {
        id: String,
    },
    Drop {
        id: String,
    },
    Overview {
        id: String,
    },
    Compare {
        id: String,
        path: String,
    },
    Revert {
        id: String,
        sample: Comparison,
        blocks: Vec<usize>,
    },
    Replace {
        query: crate::search::Query,
        hits: Vec<eddie_core::files::Hit>,
        replacement: String,
    },
    Preview {
        intents: Vec<Intent>,
    },
    Apply {
        id: String,
        bindings: Vec<Binding>,
        picks: Vec<Pick>,
    },
    Cancel {
        id: String,
    },
    Undo {
        id: String,
        paths: Vec<String>,
    },
    History,
}
type Snapshot = (Baseline, bool, Option<HashMap<String, String>>);
struct Session {
    ticket: Ticket,
    overlap: bool,
    ended: Option<HashMap<String, String>>,
}
struct Queued {
    start: Instant,
    batch: Batch,
    source: Option<String>,
}
#[derive(Default)]
struct Book {
    active: HashMap<String, Session>,
    previews: HashMap<String, Queued>,
}
pub struct Service {
    archive: Archive,
    book: Mutex<Book>,
    writes: Mutex<()>,
}
impl Service {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            archive: Archive(dir),
            book: Mutex::default(),
            writes: Mutex::new(()),
        }
    }
    pub fn release(&self, token: &str) -> Result<()> {
        let mut book = lock(&self.book)?;
        book.active.retain(|_, a| a.ticket.token != token);
        book.previews.retain(|_, q| q.batch.ticket.token != token);
        Ok(())
    }
    fn begin(&self, g: &Grant, open: Vec<String>) -> Result<Value> {
        let base = baseline::capture(g, &open)?;
        let _write = lock(&self.writes)?;
        let mut book = lock(&self.book)?;
        if book.active.len() >= 48 {
            return Err(Fault::Limit);
        }
        self.archive.save(&base)?;
        g.check()?;
        let mut overlap = false;
        for entry in book
            .active
            .values_mut()
            .filter(|e| e.ticket.root == g.ticket.root && e.ended.is_none())
        {
            entry.overlap = true;
            overlap = true;
        }
        book.active.insert(
            base.id.clone(),
            Session {
                ticket: g.ticket.clone(),
                overlap,
                ended: None,
            },
        );
        Ok(
            json!({"id":base.id,"at":base.at,"skipped":base.skipped,"git":base.git,"overlap":overlap}),
        )
    }
    fn base(&self, g: &Grant, id: &str) -> Result<Snapshot> {
        let book = lock(&self.book)?;
        let session = book
            .active
            .get(id)
            .filter(|s| s.ticket == g.ticket)
            .ok_or(Fault::Expired)?;
        let base = self.archive.baseline(id)?;
        if base.root != g.ticket.root || now()?.saturating_sub(base.at) > 86_400_000 {
            return Err(Fault::Expired);
        }
        Ok((base, session.overlap, session.ended.clone()))
    }
    pub(crate) fn offer(&self, g: &Grant, intents: Vec<Intent>) -> Result<Value> {
        self.queue(Batch::prepare(g, intents)?, None)
    }
    fn queue(&self, batch: Batch, source: Option<String>) -> Result<Value> {
        let preview = batch.preview()?;
        let mut book = lock(&self.book)?;
        book.previews
            .retain(|_, p| p.start.elapsed().as_secs() < 300);
        if book.previews.len() >= 6 {
            return Err(Fault::Busy);
        }
        book.previews.insert(
            preview.id.clone(),
            Queued {
                start: Instant::now(),
                batch,
                source,
            },
        );
        Ok(json!(preview))
    }
    fn take(&self, id: &str, g: &Grant) -> Result<Queued> {
        let mut book = lock(&self.book)?;
        if book
            .previews
            .get(id)
            .is_none_or(|p| p.batch.ticket != g.ticket)
        {
            return Err(Fault::Stale);
        }
        let q = book.previews.remove(id).ok_or(Fault::Stale)?;
        if q.start.elapsed().as_secs() >= 300 {
            return Err(Fault::Stale);
        }
        Ok(q)
    }
    pub fn run(
        &self,
        s: &Sessions,
        label: &str,
        docs: &Documents,
        ops: &Operations,
        request: Request,
    ) -> Result<Value> {
        self.run_observed(s, label, docs, ops, request, |_| {})
    }
    pub fn run_observed(
        &self,
        s: &Sessions,
        label: &str,
        docs: &Documents,
        ops: &Operations,
        request: Request,
        mut progress: impl FnMut(&eddie_core::changes::Receipt),
    ) -> Result<Value> {
        let g = s.grant(label, &request.ticket, Access::Execute)?;
        let edit = || s.grant(label, &request.ticket, Access::Edit);
        let result = match request.query {
            Action::Begin { open } => self.begin(&g, open)?,
            Action::Drop { id } => {
                let mut book = lock(&self.book)?;
                if book.active.get(&id).is_none_or(|e| e.ticket != g.ticket) {
                    return Err(Fault::Expired);
                }
                book.active.remove(&id);
                book.previews.retain(|_, p| p.source.as_ref() != Some(&id));
                self.archive.forget(&id)?;
                Value::Bool(true)
            }
            Action::End { id } => {
                let (base, overlap, _) = self.base(&g, &id)?;
                let end = Review::open(&g, &base, overlap, None)
                    .and_then(|v| v.freeze())
                    .unwrap_or_default();
                let mut book = lock(&self.book)?;
                book.active
                    .get_mut(&id)
                    .ok_or(Fault::Expired)?
                    .ended
                    .get_or_insert(end);
                Value::Bool(true)
            }
            Action::Overview { id } => {
                let (base, overlap, end) = self.base(&g, &id)?;
                json!(Review::open(&g, &base, overlap, end.as_ref())?.overview()?)
            }
            Action::Compare { id, path } => {
                let (base, overlap, end) = self.base(&g, &id)?;
                json!(Review::open(&g, &base, overlap, end.as_ref())?
                    .detail(&path)?
                    .compare(&g)?)
            }
            Action::Revert { id, sample, blocks } => {
                let (base, overlap, end) = self.base(&g, &id)?;
                let view = Review::open(&g, &base, overlap, end.as_ref())?;
                let detail = view.detail(&sample.path)?;
                self.queue(
                    preview::revert(&edit()?, detail, sample, &blocks)?,
                    Some(id),
                )?
            }
            Action::Replace {
                query,
                hits,
                replacement,
            } => {
                let editor = edit()?;
                let (intents, skipped) = replace::matches(&editor, &query, hits, &replacement)?;
                let plan = if intents.is_empty() {
                    Value::Null
                } else {
                    self.queue(Batch::prepare(&editor, intents)?, None)?
                };
                json!({"plan":plan,"skipped":skipped})
            }
            Action::Preview { intents } => self.offer(&edit()?, intents)?,
            Action::History => json!(self.archive.receipts(Some(&g.ticket.root))?),
            Action::Undo { id, paths } => {
                let history = self.archive.history(&id)?;
                self.queue(Batch::undo(&edit()?, &history, &paths)?, None)?
            }
            Action::Cancel { id } => {
                self.take(&id, &g)?;
                Value::Bool(true)
            }
            Action::Apply {
                id,
                bindings,
                picks,
            } => {
                let mut q = self.take(&id, &g)?;
                q.batch.choose(&picks)?;
                let editor = edit()?;
                let _write = lock(&self.writes)?;
                if let Some(source) = &q.source {
                    let (base, overlap, end) = self.base(&g, source)?;
                    let review = Review::open(&g, &base, overlap, end.as_ref())?;
                    for t in &q.batch.targets {
                        if !review.detail(&t.path)?.compare(&g)?.reversible {
                            return Err(Fault::Conflict);
                        }
                    }
                }
                let receipt = q.batch.apply(&editor, docs, ops, &bindings, |j| {
                    self.archive.record(j)?;
                    progress(&j.receipt());
                    Ok(())
                })?;
                let code = (!receipt.complete).then_some(Fault::Partial);
                return Ok(json!({"code":code,"receipt":receipt}));
            }
        };
        g.check()?;
        Ok(result)
    }
}
