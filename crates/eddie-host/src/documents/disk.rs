use crate::{boundary::Identity, io};
use eddie_core::{
    commands::{Fault, Result},
    documents::Revision,
};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, os::unix::fs::MetadataExt};
pub const LIMIT: u64 = 16 * 1024 * 1024;
pub const FULL: u64 = 64 * 1024 * 1024;

pub fn stamp(file: &File) -> Result<String> {
    let m = file.metadata().map_err(io)?;
    Ok(format!(
        "{}-{}-{}-{}-{}-{}",
        Identity::from(&m).key(),
        m.len(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec()
    ))
}
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn read(mut file: File, limit: u64) -> Result<(Vec<u8>, Revision)> {
    let m = file.metadata().map_err(io)?;
    if m.len() > limit {
        return Err(Fault::Limit);
    }
    if m.nlink() != 1 || !m.is_file() {
        return Err(Fault::Denied);
    }
    let before = stamp(&file)?;
    let mut data = Vec::with_capacity(m.len() as usize);
    (&mut file)
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(io)?;
    if before != stamp(&file)? || data.len() as u64 != m.len() {
        return Err(Fault::Changed);
    }
    let rev = Revision {
        id: Identity::from(&m).key(),
        size: m.len(),
        digest: digest(&data),
        stamp: before,
    };
    Ok((data, rev))
}
