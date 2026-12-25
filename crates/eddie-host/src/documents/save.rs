use super::{codec, disk, Documents};
use crate::{
    atomic,
    boundary::{real_path, Identity},
    files::operations::Operations,
    io,
    lifecycle::Grant,
    lock,
};
use eddie_core::{
    commands::{Fault, Result},
    documents::{Edit, Format, Revision, Saved},
    workspace::{Access, VERSION},
};
use std::fs::File;

pub fn persist(grant: &Grant, path: &str, expected: &Revision, bytes: &[u8]) -> Result<Revision> {
    persist_in(grant, path, expected, bytes, None)
}
pub(super) fn persist_in(
    grant: &Grant,
    path: &str,
    expected: &Revision,
    bytes: &[u8],
    directory: Option<Identity>,
) -> Result<Revision> {
    let b = &grant.boundary;
    let file = b.file(path)?;
    let before = Identity::from(&file.metadata().map_err(io)?);
    let _exclusive = exclusive(&file)?;
    let (original, revision) = disk::read(file.try_clone().map_err(io)?, disk::FULL)?;
    if revision != *expected {
        return Err(Fault::Changed);
    }
    let (parent, leaf) = b.parent(path)?;
    let id = atomic::replace(&parent, leaf, Some(&original), bytes, || {
        b.verify()?;
        b.contains(&parent)?;
        if let Some(directory) = directory {
            if Identity::from(&parent.metadata().map_err(io)?) != directory
                || Identity::from(&b.parent(path)?.0.metadata().map_err(io)?) != directory
            {
                return Err(Fault::Changed);
            }
        }
        if disk::stamp(&b.file(path)?)? != expected.stamp {
            return Err(Fault::Changed);
        }
        Ok(())
    })?;
    b.saved(before, id)?;
    let (actual, saved) = disk::read(b.file(path)?, disk::FULL)?;
    if saved.id != id.key() || actual != bytes {
        return Err(Fault::Incomplete);
    }
    Ok(saved)
}
fn exclusive(file: &File) -> Result<&File> {
    file.try_lock().map_err(|_| Fault::Busy)?;
    Ok(file)
}

impl Documents {
    pub fn save(&self, grant: &Grant, edit: &Edit) -> Result<Saved> {
        if edit.location.ticket != grant.ticket {
            return Err(Fault::Expired);
        }
        if edit.text.len() > disk::FULL as usize {
            return Err(Fault::Limit);
        }
        let encoded = codec::encode(&edit.text, edit.format)?;
        if encoded.len() > disk::FULL as usize {
            return Err(Fault::Limit);
        }
        let _live = grant.guard(Access::Edit)?;
        let mut writers = lock(&self.writers)?;
        let record = writers
            .get_mut(&edit.lease)
            .filter(|w| w.token == grant.ticket.token && w.path == edit.location.path)
            .ok_or(Fault::Expired)?;
        if edit.document_version < record.version {
            return Err(Fault::Stale);
        }
        if record.disk != edit.disk {
            return Err(Fault::Changed);
        }
        if real_path(&grant.boundary.file(&record.path)?)? != record.actual {
            return Err(Fault::Changed);
        }
        let disk = persist(grant, &record.path, &record.disk, &encoded)?;
        record.disk = disk.clone();
        record.version = edit.document_version;
        Ok(Saved {
            version: VERSION,
            disk,
            document_version: edit.document_version,
            format: Format {
                ending: codec::ending(&edit.text),
                ..edit.format
            },
        })
    }
    pub fn save_as(
        &self,
        grant: &Grant,
        path: &str,
        text: &str,
        format: Format,
        ops: &Operations,
    ) -> Result<()> {
        if text.len() > disk::FULL as usize {
            return Err(Fault::Limit);
        }
        let encoded = codec::encode(text, format)?;
        if encoded.len() > disk::FULL as usize {
            return Err(Fault::Limit);
        }
        let _live = grant.guard(Access::Edit)?;
        let (parent, leaf) = grant.boundary.parent(path)?;
        let actual = real_path(&parent)?.join(leaf);
        if lock(&self.writers)?.values().any(|w| w.actual == actual) || ops.protected(&actual)? {
            return Err(Fault::Busy);
        }
        atomic::replace(&parent, leaf, None, &encoded, || {
            grant.boundary.verify()?;
            grant.boundary.contains(&parent)
        })?;
        Ok(())
    }
}

/// A one-shot URL from NSSavePanel, never a path supplied by a WebView.
pub fn export_copy(destination: &std::path::Path, text: &str, format: Format) -> Result<()> {
    if text.len() > disk::FULL as usize {
        return Err(Fault::Limit);
    }
    let bytes = codec::encode(text, format)?;
    if bytes.len() > disk::FULL as usize {
        return Err(Fault::Limit);
    }
    let folder =
        crate::boundary::Boundary::select(destination.parent().ok_or(Fault::InvalidPath)?)?;
    let name = destination
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(Fault::InvalidPath)?;
    let dir = folder.dir("")?;
    atomic::replace(&dir, name, None, &bytes, || folder.verify())?;
    Ok(())
}
