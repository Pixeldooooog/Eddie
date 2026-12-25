use super::now;
use crate::{
    boundary::Identity,
    documents::{codec, disk, Documents},
    files::operations::Operations,
    io,
    lifecycle::Grant,
    opaque,
    sensitivity::SENSITIVE,
};
use eddie_core::{
    changes::{Before, Binding, Intent, Journal, JournalEntry, Phase, Receipt},
    commands::{Fault, Result},
    trust::relative,
    workspace::{Access, Ticket, VERSION},
};
use std::collections::HashSet;

pub(crate) struct Target {
    pub path: String,
    pub before: Before,
    pub bytes: Vec<u8>,
    pub parent: Identity,
}
pub struct Batch {
    pub(super) targets: Vec<Target>,
    pub(super) ticket: Ticket,
    pub(super) undo: Option<String>,
}
pub(super) fn allowed(path: &str) -> Result<()> {
    relative(path, false)?;
    if SENSITIVE.is_match(path) || path.split('/').any(|p| p.eq_ignore_ascii_case(".git")) {
        return Err(Fault::Denied);
    }
    Ok(())
}
impl Batch {
    pub fn prepare(g: &Grant, intents: Vec<Intent>) -> Result<Self> {
        drop(g.guard(Access::Edit)?);
        if intents.is_empty() || intents.len() > 200 {
            return Err(Fault::Limit);
        }
        let mut seen = HashSet::new();
        let mut targets = Vec::new();
        let mut bytes = 0usize;
        for intent in intents {
            let Intent {
                path,
                disk: expected,
                text,
                format,
            } = intent;
            allowed(&path)?;
            if !seen.insert(expected.id.clone()) {
                return Err(Fault::Conflict);
            }
            if text.len() > disk::LIMIT as usize {
                return Err(Fault::Limit);
            }
            if SENSITIVE.is_match(&text) {
                return Err(Fault::Denied);
            }
            let (parent, _) = g.boundary.parent(&path)?;
            let parent = Identity::from(&parent.metadata().map_err(io)?);
            let (raw, disk) = disk::read(g.boundary.file(&path)?, disk::LIMIT)?;
            if expected != disk {
                return Err(Fault::Conflict);
            }
            let (content, original) = codec::decode(&raw, Some(format.encoding))?;
            if SENSITIVE.is_match(&content) || original.bom != format.bom {
                return Err(Fault::Denied);
            }
            let data = codec::encode(&text, format)?;
            if data == raw {
                return Err(Fault::Invalid);
            }
            bytes += content.len() + data.len();
            if bytes > disk::LIMIT as usize {
                return Err(Fault::Limit);
            }
            let before = Before::Text {
                content,
                format: original,
                disk,
            };
            targets.push(Target {
                path,
                before,
                bytes: data,
                parent,
            });
        }
        Ok(Self {
            targets,
            ticket: g.ticket.clone(),
            undo: None,
        })
    }
    pub fn undo(g: &Grant, history: &Journal, paths: &[String]) -> Result<Self> {
        if history.root != g.ticket.root || history.version != VERSION {
            return Err(Fault::Expired);
        }
        if paths.is_empty() || paths.len() > 200 {
            return Err(Fault::Limit);
        }
        let intents = paths
            .iter()
            .map(|path| {
                let e = history
                    .entries
                    .iter()
                    .find(|e| {
                        &e.path == path && matches!(e.phase, Phase::Applied | Phase::Reverted)
                    })
                    .ok_or(Fault::NoPreimage)?;
                let Before::Text {
                    content, format, ..
                } = &e.before
                else {
                    return Err(Fault::NoPreimage);
                };
                Ok(Intent {
                    path: path.clone(),
                    disk: e.saved.clone().ok_or(Fault::NoPreimage)?,
                    text: content.clone(),
                    format: *format,
                })
            })
            .collect::<Result<_>>()?;
        let mut batch = Self::prepare(g, intents)?;
        batch.undo = Some(history.id.clone());
        Ok(batch)
    }
    fn journal(&self) -> Result<Journal> {
        let entries = self
            .targets
            .iter()
            .map(|t| JournalEntry {
                path: t.path.clone(),
                before: t.before.clone(),
                digest: disk::digest(&t.bytes),
                saved: None,
                phase: Phase::Pending,
            })
            .collect();
        Ok(Journal {
            version: VERSION,
            id: opaque(),
            root: self.ticket.root.clone(),
            at: now()?,
            undo: self.undo.clone(),
            entries,
        })
    }
    pub fn apply(
        self,
        g: &Grant,
        docs: &Documents,
        ops: &Operations,
        bindings: &[Binding],
        mut persist: impl FnMut(&Journal) -> Result<()>,
    ) -> Result<Receipt> {
        if self.ticket != g.ticket {
            return Err(Fault::Expired);
        }
        if bindings.len() > self.targets.len()
            || bindings
                .iter()
                .any(|b| !self.targets.iter().any(|t| b.path == t.path))
            || bindings
                .iter()
                .map(|b| &b.path)
                .collect::<HashSet<_>>()
                .len()
                != bindings.len()
        {
            return Err(Fault::Invalid);
        }
        let visit = |target: &Target, commit| {
            docs.visit(
                g,
                ops,
                target,
                bindings.iter().find(|b| b.path == target.path),
                commit,
            )
        };
        // Even the last stale item must prevent the first write.
        for target in &self.targets {
            visit(target, false).map_err(|e| match e {
                Fault::Changed | Fault::Missing | Fault::Busy => Fault::Conflict,
                _ => e,
            })?;
        }
        let mut journal = self.journal()?;
        persist(&journal)?;
        for (i, target) in self.targets.iter().enumerate() {
            journal.entries[i].phase = Phase::Writing;
            if persist(&journal).is_err() {
                journal.entries[i].phase = Phase::Failed;
                break;
            }
            let e = &mut journal.entries[i];
            let result = visit(target, true);
            e.phase = match result {
                Ok(Some(saved)) => {
                    e.saved = Some(saved);
                    if self.undo.is_some() {
                        Phase::Reverted
                    } else {
                        Phase::Applied
                    }
                }
                Err(
                    Fault::Changed | Fault::Missing | Fault::Conflict | Fault::Stale | Fault::Busy,
                ) => Phase::Conflict,
                Err(Fault::Incomplete) | Ok(None) => Phase::Uncertain,
                Err(_) => Phase::Failed,
            };
            let success = matches!(e.phase, Phase::Applied | Phase::Reverted);
            if persist(&journal).is_err() {
                journal.entries[i].phase = Phase::Uncertain;
                break;
            }
            if !success {
                break;
            }
        }
        Ok(journal.receipt())
    }
}
