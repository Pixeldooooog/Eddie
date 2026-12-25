//! Write only a separately prepared index, while holding the conventional
//! Git lock. A failed comparison never renames the temporary index.
use super::Repo;
use crate::{
    atomic,
    boundary::{child, real_path, Identity},
    documents::disk,
    io,
};
use eddie_core::{
    commands::{Fault, Result},
    workspace::Access,
};
use std::{fs::File, io::Write, path::PathBuf};

const INDEX_LIMIT: u64 = 64 * 1024 * 1024;
fn snapshot(dir: &File) -> Result<Vec<u8>> {
    match atomic::read(dir, "index", INDEX_LIMIT) {
        Err(Fault::Missing) => Ok(vec![]),
        other => other,
    }
}
impl Repo {
    pub(super) fn metadata(&self) -> Result<File> {
        let base = self.grant.boundary.path();
        let relative = |path: &std::path::Path| -> Result<String> {
            let part = path
                .strip_prefix(&base)
                .map_err(|_| Fault::GitUnsupported)?;
            Ok(part.to_str().ok_or(Fault::InvalidPath)?.to_owned())
        };
        let git = PathBuf::from(self.line(&["rev-parse", "--absolute-git-dir"])?);
        let common = PathBuf::from(self.line(&[
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
        ])?);
        // A linked worktree with metadata outside the grant is read-only.
        self.grant.boundary.dir(&relative(&common)?)?;
        self.grant.boundary.dir(&relative(&git)?)
    }
    pub(super) fn index_digest(&self) -> Result<String> {
        Ok(disk::digest(&snapshot(&self.metadata()?)?))
    }
}
struct Lock {
    dir: File,
    file: File,
    id: Identity,
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = atomic::unlink_owned(&self.dir, "index.lock", self.id);
    }
}
pub(super) struct Index {
    lock: Lock,
    _owner: tempfile::TempDir,
    pub path: PathBuf,
    expected: String,
}
impl Index {
    pub fn acquire(repo: &Repo, expected: &str) -> Result<Self> {
        let dir = repo.metadata()?;
        let _live = repo.grant.guard(Access::Execute)?;
        let file = atomic::exclusive(&dir, "index.lock").map_err(|e| {
            if e == Fault::Changed {
                Fault::Busy
            } else {
                e
            }
        })?;
        let id = Identity::from(&file.metadata().map_err(io)?);
        let lock = Lock { dir, file, id };
        let data = snapshot(&lock.dir)?;
        if disk::digest(&data) != expected {
            return Err(Fault::Changed);
        }
        let owner = tempfile::tempdir().map_err(io)?;
        let path = owner.path().join("index");
        if !data.is_empty() {
            std::fs::write(&path, data).map_err(io)?;
        }
        Ok(Self {
            lock,
            _owner: owner,
            path,
            expected: expected.into(),
        })
    }
    pub fn publish(mut self, repo: &Repo) -> Result<()> {
        let dir = repo.metadata()?;
        let _live = repo.grant.guard(Access::Execute)?;
        let l = &mut self.lock;
        let staged = atomic::read(
            &File::open(self._owner.path()).map_err(io)?,
            "index",
            INDEX_LIMIT,
        )?;
        if !staged.starts_with(b"DIRC") {
            return Err(Fault::Invalid);
        }
        l.file.write_all(&staged).map_err(io)?;
        l.file.sync_all().map_err(io)?;
        if real_path(&l.dir)? != real_path(&dir)?
            || disk::digest(&snapshot(&dir)?) != self.expected
            || Identity::from(&child(&dir, "index.lock", false)?.metadata().map_err(io)?) != l.id
        {
            return Err(Fault::Changed);
        }
        atomic::rename(&l.dir, "index.lock", &l.dir, "index", 0)?;
        l.dir.sync_all().map_err(|_| Fault::Incomplete)
    }
}
