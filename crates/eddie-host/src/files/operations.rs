use crate::{
    atomic,
    boundary::{child, real_path, Identity},
    io,
    lifecycle::Grant,
    lock, opaque,
};
use eddie_core::{
    commands::{Fault, Result},
    trust::relative,
    workspace::Access,
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "action")]
pub enum Operation {
    Create {
        path: String,
        directory: bool,
    },
    Move {
        path: String,
        id: String,
        directory: bool,
        to: String,
    },
    Trash {
        path: String,
        id: String,
        directory: bool,
    },
}

pub struct Operations {
    trash: PathBuf,
    dirty: Mutex<HashMap<(String, String), PathBuf>>,
}
impl Operations {
    pub fn new(trash: PathBuf) -> Self {
        Self {
            trash,
            dirty: Mutex::default(),
        }
    }
    pub fn mark(&self, grant: &Grant, path: &str, dirty: bool) -> Result<()> {
        let _live = grant.guard(Access::Browse)?;
        self.mark_live(grant, path, dirty)
    }
    pub(crate) fn mark_live(&self, grant: &Grant, path: &str, dirty: bool) -> Result<()> {
        let (parent, name) = grant.boundary.parent(path)?;
        let mut files = lock(&self.dirty)?;
        let key = (grant.ticket.token.clone(), path.to_owned());
        if dirty {
            if files.len() >= 2048 && !files.contains_key(&key) {
                return Err(Fault::Limit);
            }
            files.insert(key, real_path(&parent)?.join(name));
        } else {
            files.remove(&key);
        }
        Ok(())
    }
    pub fn forget(&self, token: &str, path: &str) -> Result<()> {
        lock(&self.dirty)?.remove(&(token.to_owned(), path.to_owned()));
        Ok(())
    }
    pub fn release(&self, token: &str) -> Result<()> {
        lock(&self.dirty)?.retain(|(t, _), _| t != token);
        Ok(())
    }
    pub fn protected(&self, path: &Path) -> Result<bool> {
        Ok(lock(&self.dirty)?.values().any(|p| p.starts_with(path)))
    }
    pub fn apply(&self, grant: &Grant, op: Operation) -> Result<()> {
        let _live = grant.guard(Access::Edit)?;
        let b = &grant.boundary;
        if b.single().is_some() {
            return Err(Fault::Forbidden);
        }
        let dirty = lock(&self.dirty)?;
        let protected = |dir: &File, name: &str| -> Result<()> {
            let path = real_path(dir)?.join(name);
            if dirty.values().any(|p| p.starts_with(&path)) {
                return Err(Fault::Busy);
            }
            Ok(())
        };
        let path = match &op {
            Operation::Create { path, .. }
            | Operation::Move { path, .. }
            | Operation::Trash { path, .. } => path,
        };
        safe(path)?;
        let (dir, name) = b.parent(path)?;
        protected(&dir, name)?;
        match &op {
            Operation::Create { directory, .. } => {
                b.contains(&dir)?;
                if *directory {
                    atomic::mkdir(&dir, name)?;
                } else {
                    atomic::exclusive(&dir, name)?.sync_all().map_err(io)?;
                }
            }
            Operation::Move {
                id, directory, to, ..
            } => {
                safe(to)?;
                if to == path || to.starts_with(&format!("{path}/")) {
                    return Err(Fault::InvalidPath);
                }
                let (dest, leaf) = b.parent(to)?;
                protected(&dest, leaf)?;
                b.contains(&dest)?;
                b.contains(&dir)?;
                checked_move(&dir, name, &dest, leaf, id, *directory)?;
                dest.sync_all().map_err(|_| Fault::Incomplete)?;
            }
            Operation::Trash { id, directory, .. } => {
                let trash = OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                    .open(&self.trash)
                    .map_err(|_| Fault::Unavailable)?;
                if real_path(&trash)? != self.trash
                    || trash.metadata().map_err(io)?.dev() != dir.metadata().map_err(io)?.dev()
                {
                    return Err(Fault::Unavailable);
                }
                b.contains(&dir)?;
                match checked_move(&dir, name, &trash, name, id, *directory) {
                    Err(Fault::Changed) => {
                        let unique = format!("{}-{name}", opaque());
                        checked_move(&dir, name, &trash, &unique, id, *directory)?;
                    }
                    other => other?,
                }
                trash.sync_all().map_err(|_| Fault::Incomplete)?;
            }
        }
        dir.sync_all().map_err(|_| Fault::Incomplete)
    }
}
fn safe(path: &str) -> Result<()> {
    relative(path, false)?;
    if path.split('/').any(|p| p.eq_ignore_ascii_case(".git")) {
        return Err(Fault::Forbidden);
    }
    Ok(())
}
fn checked_move(
    dir: &File,
    name: &str,
    to: &File,
    leaf: &str,
    id: &str,
    directory: bool,
) -> Result<()> {
    let source = child(dir, name, directory)?;
    let meta = source.metadata().map_err(io)?;
    if Identity::from(&meta).key() != id {
        return Err(Fault::Stale);
    }
    if !directory && meta.nlink() != 1 {
        return Err(Fault::Denied);
    }
    atomic::rename(dir, name, to, leaf, libc::RENAME_EXCL)?;
    let after = child(to, leaf, directory).and_then(|file| file.metadata().map_err(io));
    if after.is_ok_and(|m| Identity::from(&m).key() == id) {
        return Ok(());
    }
    Err(Fault::Incomplete)
}
