use super::{transaction::Pending, Service};
use crate::{atomic, boundary::child, io, lifecycle::Grant, local};
use eddie_core::{
    catalog::{change, Layers, Scope, Settings},
    commands::{Fault, Result},
};
use std::{
    fs::{File, OpenOptions},
    os::unix::fs::OpenOptionsExt,
};

fn bytes(dir: &File, leaf: &str) -> Result<Option<Vec<u8>>> {
    match atomic::read(dir, leaf, 1024 * 1024) {
        Ok(content) => Ok(Some(content)),
        Err(Fault::Missing) => Ok(None),
        Err(e) => Err(e),
    }
}
fn decode(raw: Option<&[u8]>) -> Result<Settings> {
    let Some(data) = raw else {
        return Ok(Settings::new());
    };
    let values: Settings = serde_json::from_slice(data).map_err(|_| Fault::Invalid)?;
    if values.get("version").is_some_and(|v| v != 1) {
        return Err(Fault::Unsupported);
    }
    Ok(values)
}
fn leaf(scope: Scope) -> Result<&'static str> {
    scope.filename()?.rsplit('/').next().ok_or(Fault::Forbidden)
}
impl Service {
    fn directory(&self, root: Option<&Grant>, scope: Scope, write: bool) -> Result<File> {
        if scope == Scope::User {
            let p = self.home.join(".eddie");
            if write {
                local::private(&p)?;
            }
            return OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                .open(p)
                .map_err(io);
        }
        let root = root.ok_or(Fault::Forbidden)?;
        let base = root.boundary.dir("")?;
        if write && matches!(child(&base, ".eddie", true), Err(Fault::Missing)) {
            atomic::mkdir(&base, ".eddie")?;
        }
        root.boundary.dir(".eddie")
    }
    pub(super) fn read(&self, grant: Option<&Grant>) -> Result<Layers> {
        let mut layers = vec![];
        for scope in [Scope::User, Scope::Project, Scope::Local] {
            if scope != Scope::User && grant.is_none() {
                continue;
            }
            let raw = match self.directory(grant, scope, false) {
                Ok(dir) => bytes(&dir, leaf(scope)?)?,
                Err(Fault::Missing) => None,
                Err(e) => return Err(e),
            };
            layers.push((scope, decode(raw.as_deref())?));
        }
        layers.extend(self.overrides.clone());
        Ok(layers)
    }
    pub(super) fn commit(&self, grant: Option<&Grant>, item: &Pending) -> Result<()> {
        let dir = self.directory(grant, item.scope, true)?;
        let filename = leaf(item.scope)?;
        let before = bytes(&dir, filename)?;
        let mut data = decode(before.as_deref())?;
        if data.get(&item.key) != item.previous.as_ref() {
            return Err(Fault::Stale);
        }
        change(&mut data, &item.key, &item.value);
        let mut next = serde_json::to_vec_pretty(&data).map_err(|_| Fault::Invalid)?;
        next.push(b'\n');
        if next.len() > 1024 * 1024 {
            return Err(Fault::Limit);
        }
        atomic::replace(&dir, filename, before.as_deref(), &next, || {
            if let Some(grant) = grant {
                grant.boundary.verify()?;
                if item.scope != Scope::User {
                    grant.boundary.contains(&dir)?;
                }
            }
            Ok(())
        })?;
        Ok(())
    }
}
