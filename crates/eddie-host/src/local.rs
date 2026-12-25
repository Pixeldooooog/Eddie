use crate::io;
use eddie_core::commands::{Fault, Result};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::Path,
};

pub fn private(dir: &Path) -> Result<()> {
    if !dir.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(io)?;
    }
    let meta = fs::symlink_metadata(dir).map_err(io)?;
    if !meta.is_dir() || meta.mode() & 0o077 != 0 {
        return Err(Fault::Denied);
    }
    Ok(())
}
pub fn load<T: DeserializeOwned>(path: &Path, max: u64) -> Result<Option<T>> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(e)),
    };
    let meta = file.metadata().map_err(io)?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > max {
        return Err(Fault::Unsupported);
    }
    serde_json::from_reader(std::io::BufReader::new(std::io::Read::take(file, max + 1)))
        .map(Some)
        .map_err(|_| Fault::Unsupported)
}
pub fn store<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let dir = path.parent().ok_or(Fault::InvalidPath)?;
    private(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir).map_err(io)?;
    serde_json::to_writer(&mut temp, value).map_err(|_| Fault::Incomplete)?;
    temp.flush().map_err(io)?;
    temp.as_file().sync_all().map_err(io)?;
    temp.persist(path).map_err(|_| Fault::Incomplete)?;
    std::fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(io)
}
