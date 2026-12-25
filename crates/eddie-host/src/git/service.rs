//! Short-lived one-use approvals. Retain only an action and a fingerprint,
//! never a second copy of the diff or working file.
use super::{index::Index, stage::Pick, Repo};
use crate::{documents::disk, files::operations::Operations, lifecycle::Grant, lock, opaque};
use eddie_core::{
    commands::{Fault, Result},
    workspace::Ticket,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub ticket: Ticket,
    pub repo: String,
    pub query: Action,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Stage {
        path: String,
        unstage: bool,
    },
    Commit {
        message: String,
        name: String,
        email: String,
    },
    Switch {
        name: String,
    },
    Apply {
        id: String,
        chosen: Vec<usize>,
    },
    Cancel {
        id: String,
    },
}
struct Approval {
    token: String,
    repo: String,
    action: Action,
    fingerprint: String,
    expires: Instant,
}
#[derive(Default)]
pub struct Service {
    pending: Mutex<HashMap<String, Approval>>,
    serial: Mutex<()>,
}
struct Preview {
    data: Value,
    pick: Option<Pick>,
    index: String,
    fingerprint: String,
}
impl Repo {
    fn preview(&self, ops: &Operations, action: &Action) -> Result<Preview> {
        self.writable(
            matches!(action, Action::Commit { .. }),
            matches!(action, Action::Switch { .. }),
        )?;
        let index = self.index_digest()?;
        let mut pick = None;
        let status = self.status()?;
        let view = match action {
            Action::Stage { path, unstage } => {
                let item = self.pick(ops, path, *unstage)?;
                let data = serde_json::to_value(&item.view);
                pick = Some(item);
                data
            }
            Action::Commit {
                message,
                name,
                email,
            } => serde_json::to_value(self.prepare_commit(message, name, email)?),
            Action::Switch { name } => serde_json::to_value(self.prepare_switch(ops, name)?),
            _ => return Err(Fault::Invalid),
        }
        .map_err(|_| Fault::Invalid)?;
        let stamp = pick.as_ref().map(|v| v.stamp.as_str());
        let fingerprint = disk::digest(
            &serde_json::to_vec(&(&view, &index, stamp, status.head, status.branch))
                .map_err(|_| Fault::Invalid)?,
        );
        Ok(Preview {
            data: view,
            pick,
            index,
            fingerprint,
        })
    }
}
impl Service {
    pub fn release(&self, token: &str) -> Result<()> {
        lock(&self.pending)?.retain(|_, p| p.token != token);
        Ok(())
    }
    fn take(&self, id: &str, grant: &Grant, repo: &str) -> Result<Approval> {
        let mut pending = lock(&self.pending)?;
        let ticket = pending.get(id).ok_or(Fault::Stale)?;
        if ticket.token != grant.ticket.token
            || ticket.repo != repo
            || Instant::now() > ticket.expires
        {
            return Err(Fault::Stale);
        }
        pending.remove(id).ok_or(Fault::Stale)
    }
    pub fn run(&self, g: &Grant, ops: &Operations, q: Edit) -> Result<Value> {
        if g.ticket != q.ticket {
            return Err(Fault::Expired);
        }
        let _serial = self.serial.try_lock().map_err(|_| Fault::Busy)?;
        if let Action::Cancel { id } = q.query {
            self.take(&id, g, &q.repo)?;
            return Ok(Value::Bool(true));
        }
        let repo = Repo::find(g, &q.repo)?.ok_or(Fault::Missing)?;
        if let Action::Apply { id, chosen } = q.query {
            let approved = self.take(&id, g, &q.repo)?;
            if chosen.len() > 4096
                || !chosen.is_empty() && !matches!(approved.action, Action::Stage { .. })
            {
                return Err(Fault::Invalid);
            }
            let now = repo.preview(ops, &approved.action)?;
            if now.fingerprint != approved.fingerprint {
                return Err(Fault::Changed);
            }
            if let Action::Switch { name } = approved.action {
                return Ok(Value::String(repo.switch(ops, &name)?));
            }
            let index = Index::acquire(&repo, &now.index)?;
            // Recheck HEAD, index and repository state under the real index lock.
            if repo.preview(ops, &approved.action)?.fingerprint != now.fingerprint {
                return Err(Fault::Changed);
            }
            return match approved.action {
                Action::Stage { .. } => {
                    repo.stage(now.pick.ok_or(Fault::Invalid)?, &chosen, index)?;
                    Ok(Value::String("index".into()))
                }
                Action::Commit {
                    message,
                    name,
                    email,
                } => Ok(Value::String(repo.commit(message, name, email, index)?)),
                _ => Err(Fault::Invalid),
            };
        }
        let mut preview = repo.preview(ops, &q.query)?;
        let id = opaque();
        preview.data["id"] = Value::String(id.clone());
        let mut pending = lock(&self.pending)?;
        pending.retain(|_, p| p.expires > Instant::now() && p.token != q.ticket.token);
        if pending.len() >= 32 {
            return Err(Fault::Limit);
        }
        pending.insert(
            id,
            Approval {
                token: q.ticket.token,
                repo: q.repo,
                action: q.query,
                fingerprint: preview.fingerprint,
                expires: Instant::now() + Duration::from_secs(180),
            },
        );
        Ok(preview.data)
    }
}
