mod checkpoint;
pub use checkpoint::Discard;
mod batch;
pub(crate) mod codec;
pub mod disk;
mod save;
use crate::{boundary::real_path, files::operations::Operations, lifecycle::Grant, lock, opaque};
use eddie_core::{
    commands::{Fault, Result},
    documents::{Document, Mode, Opened, Revision},
    workspace::{Access, VERSION},
};
use std::{collections::HashMap, path::PathBuf, sync::Mutex};

struct Writer {
    recovery: String,
    token: String,
    window: String,
    path: String,
    actual: PathBuf,
    disk: Revision,
    version: u32,
    refs: usize,
}
#[derive(Default)]
pub struct Documents {
    writers: Mutex<HashMap<String, Writer>>,
}
impl Documents {
    pub fn open(&self, grant: &Grant, path: &str, mode: Mode) -> Result<Opened> {
        self.read_as(grant, path, mode, None)
    }
    pub fn read_as(
        &self,
        grant: &Grant,
        path: &str,
        mode: Mode,
        hint: Option<eddie_core::documents::Encoding>,
    ) -> Result<Opened> {
        grant.check()?;
        let file = grant.boundary.file(path)?;
        let actual = real_path(&file)?;
        let size = file.metadata().map_err(crate::io)?.len();
        let stamp = disk::stamp(&file)?;
        if size > disk::LIMIT && mode != Mode::Full {
            return Ok(Opened::Large {
                size,
                stamp,
                reason: "size".into(),
            });
        }
        let (bytes, disk) = disk::read(
            file,
            if mode == Mode::Full {
                disk::FULL
            } else {
                disk::LIMIT
            },
        )?;
        if stamp != disk.stamp {
            return Err(Fault::Changed);
        }
        if bytes.contains(&0)
            && !matches!(
                hint.unwrap_or_else(|| codec::detect(&bytes)),
                eddie_core::documents::Encoding::Utf16Le | eddie_core::documents::Encoding::Utf16Be
            )
        {
            return Ok(Opened::Binary { size, stamp });
        }
        let (text, format) = match codec::decode(&bytes, hint) {
            Ok(value) => value,
            Err(_) => return Ok(Opened::Encoding { size, stamp }),
        };
        if mode != Mode::Full && text.split(['\r', '\n']).any(|s| s.len() > 1024 * 1024) {
            return Ok(Opened::Large {
                size,
                stamp,
                reason: "line".into(),
            });
        }
        let _guard = grant.guard(Access::Browse)?;
        let (lease, owner) = if mode == Mode::ReadOnly {
            (None, None)
        } else {
            self.claim(grant, path, actual, &disk)?
        };
        Ok(Opened::Text {
            document: Document {
                version: VERSION,
                disk,
                text,
                format,
                lease,
                owner,
            },
        })
    }

    fn claim(
        &self,
        g: &Grant,
        path: &str,
        actual: PathBuf,
        disk: &Revision,
    ) -> Result<(Option<String>, Option<String>)> {
        let mut writers = lock(&self.writers)?;
        if let Some((id, w)) = writers
            .iter_mut()
            .find(|(_, w)| w.disk.id == disk.id || w.actual == actual)
        {
            if w.token == g.ticket.token && w.path == path {
                w.disk = disk.clone();
                w.refs = w.refs.checked_add(1).ok_or(Fault::Limit)?;
                return Ok((Some(id.clone()), None));
            }
            return Ok((None, Some(w.window.clone())));
        }
        if writers.len() >= 512 {
            return Err(Fault::Limit);
        }
        let lease = opaque();
        writers.insert(
            lease.clone(),
            Writer {
                token: g.ticket.token.clone(),
                window: g.ticket.window.clone(),
                path: path.into(),
                actual,
                disk: disk.clone(),
                recovery: opaque(),
                version: 0,
                refs: 1,
            },
        );
        Ok((Some(lease), None))
    }
    pub fn mark(
        &self,
        grant: &Grant,
        lease: &str,
        version: u32,
        dirty: bool,
        ops: &Operations,
    ) -> Result<()> {
        let _guard = grant.guard(Access::Browse)?;
        let mut writers = lock(&self.writers)?;
        let w = writers
            .get_mut(lease)
            .filter(|w| w.token == grant.ticket.token)
            .ok_or(Fault::Expired)?;
        if version < w.version {
            return Err(Fault::Stale);
        }
        ops.mark_live(grant, &w.path, dirty)?;
        w.version = version;
        Ok(())
    }
    pub fn close(&self, g: &Grant, lease: &str, ops: &Operations) -> Result<()> {
        let mut writers = lock(&self.writers)?;
        let w = writers
            .get_mut(lease)
            .filter(|w| w.token == g.ticket.token)
            .ok_or(Fault::Expired)?;
        w.refs -= 1;
        if w.refs == 0 {
            ops.forget(&w.token, &w.path)?;
            writers.remove(lease);
        }
        Ok(())
    }
    pub fn release(&self, token: &str) -> Result<()> {
        lock(&self.writers)?.retain(|_, w| w.token != token);
        Ok(())
    }
}
pub use save::export_copy;
