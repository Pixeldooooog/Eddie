use crate::{boundary::child, io, lifecycle::Grant, lock};
use eddie_core::{
    commands::{Fault, Result},
    files::{Events, Observe},
};
use std::{collections::HashMap, fs::File, os::unix::fs::MetadataExt, sync::Mutex};

fn stamp(file: &File) -> Result<String> {
    let m = file.metadata().map_err(io)?;
    Ok(format!(
        "{:x}.{:x}.{:x}.{:x}.{:x}.{:x}",
        m.dev(),
        m.ino(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec()
    ))
}
pub fn revision(file: &File) -> Result<String> {
    let base = stamp(file)?;
    Ok(if let Ok(ignore) = child(file, ".gitignore", false) {
        format!("{}-{}", base, stamp(&ignore)?)
    } else {
        base
    })
}

#[derive(Default)]
pub struct Watch {
    sequences: Mutex<HashMap<String, u32>>,
}
impl Watch {
    pub fn poll(&self, grant: &Grant, known: &[Observe], last: u32) -> Result<Events> {
        if known.len() > 128 {
            return Err(Fault::Limit);
        }
        grant.check()?;
        let mut changed = vec![];
        for entry in known {
            if grant.cancelled() {
                return Err(Fault::Expired);
            }
            let now = grant
                .boundary
                .dir(&entry.path)
                .and_then(|dir| revision(&dir));
            if now.as_ref().ok() != Some(&entry.revision) {
                changed.push(entry.path.clone())
            }
        }
        let mut sequences = lock(&self.sequences)?;
        if sequences.len() > 128 {
            sequences.clear();
        }
        let next = sequences.entry(grant.ticket.token.clone()).or_default();
        let overflow = *next != last || *next == u32::MAX;
        *next = next.wrapping_add(1);
        Ok(Events {
            sequence: *next,
            changed,
            overflow,
        })
    }
}
