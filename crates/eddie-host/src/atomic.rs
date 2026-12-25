//! macOS same-directory writes. A swap retains the displaced bytes until verification.
use crate::{
    boundary::{child, Identity},
    io, opaque,
};
use eddie_core::{
    commands::{Fault, Result},
    trust::relative,
};
use std::{
    ffi::CString,
    fs::File,
    io::{Read, Write},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        io::{AsRawFd, FromRawFd},
    },
};

pub fn name(s: &str) -> Result<CString> {
    relative(s, false)?;
    if s.contains('/') {
        return Err(Fault::InvalidPath);
    }
    CString::new(s).map_err(|_| Fault::InvalidPath)
}
pub fn rename(from: &File, old: &str, to: &File, new: &str, flags: u32) -> Result<()> {
    let src = name(old)?;
    let dest = name(new)?;
    // Both directories stay open and leaf names are one validated component.
    if unsafe {
        libc::renameatx_np(
            from.as_raw_fd(),
            src.as_ptr(),
            to.as_raw_fd(),
            dest.as_ptr(),
            flags,
        )
    } != 0
    {
        return Err(io(std::io::Error::last_os_error()));
    }
    Ok(())
}
pub fn exclusive(dir: &File, leaf: &str) -> Result<File> {
    let path = name(leaf)?;
    let flags = libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL;
    // A new object is created with private permissions, never following the leaf.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), path.as_ptr(), flags, 0o600 as libc::c_int) };
    if fd < 0 {
        return Err(io(std::io::Error::last_os_error()));
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}
pub fn mkdir(dir: &File, leaf: &str) -> Result<()> {
    let path = name(leaf)?;
    // No intermediate components are accepted.
    if unsafe { libc::mkdirat(dir.as_raw_fd(), path.as_ptr(), 0o700) } != 0 {
        return Err(io(std::io::Error::last_os_error()));
    }
    Ok(())
}
pub(crate) fn unlink_owned(dir: &File, leaf: &str, id: Identity) -> Result<()> {
    if Identity::from(&child(dir, leaf, false)?.metadata().map_err(io)?) != id {
        return Err(Fault::Changed);
    }
    let path = name(leaf)?;
    // Only a verified temporary owned by this operation is unlinked.
    if unsafe { libc::unlinkat(dir.as_raw_fd(), path.as_ptr(), 0) } != 0 {
        return Err(io(std::io::Error::last_os_error()));
    }
    Ok(())
}
pub fn read(dir: &File, leaf: &str, max: u64) -> Result<Vec<u8>> {
    let f = child(dir, leaf, false)?;
    let meta = f.metadata().map_err(io)?;
    if meta.nlink() != 1 {
        return Err(Fault::Denied);
    }
    if meta.len() > max {
        return Err(Fault::Limit);
    }
    let mut bytes = vec![];
    f.take(max + 1).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() as u64 > max {
        return Err(Fault::Limit);
    }
    Ok(bytes)
}
/// Platform durability steps. Native tests inject ENOSPC and a process exit between them.
pub trait Persistence {
    fn write(&self, temp: &mut File, content: &[u8]) -> std::io::Result<()> {
        temp.write_all(content)?;
        temp.sync_all()
    }
    fn swapped(&self) -> std::io::Result<()> {
        Ok(())
    }
}
struct Disk;
impl Persistence for Disk {}
pub fn replace(
    dir: &File,
    leaf: &str,
    old: Option<&[u8]>,
    new: &[u8],
    check: impl Fn() -> Result<()>,
) -> Result<Identity> {
    replace_with(dir, leaf, old, new, check, &Disk)
}
pub fn replace_with(
    dir: &File,
    leaf: &str,
    old: Option<&[u8]>,
    new: &[u8],
    check: impl Fn() -> Result<()>,
    persistence: &impl Persistence,
) -> Result<Identity> {
    let slot = format!(".eddie-{}.tmp", opaque());
    let mut temp = exclusive(dir, &slot)?;
    let id = Identity::from(&temp.metadata().map_err(io)?);
    let mut prepare = || -> Result<Option<Identity>> {
        persistence.write(&mut temp, new).map_err(io)?;
        let before = if let Some(previous) = old {
            let target = child(dir, leaf, false)?;
            let m = target.metadata().map_err(io)?;
            if m.permissions().readonly()
                || m.nlink() != 1
                || m.uid() != temp.metadata().map_err(io)?.uid()
            {
                return Err(Fault::Denied);
            }
            if read(dir, leaf, previous.len() as u64).map_err(|_| Fault::Changed)? != previous {
                return Err(Fault::Changed);
            }
            // Preserve ACLs and extended attributes without copying timestamps or contents.
            let copied = unsafe {
                libc::fcopyfile(
                    target.as_raw_fd(),
                    temp.as_raw_fd(),
                    std::ptr::null_mut(),
                    libc::COPYFILE_ACL | libc::COPYFILE_XATTR,
                )
            };
            if copied != 0 {
                return Err(io(std::io::Error::last_os_error()));
            }
            temp.set_permissions(std::fs::Permissions::from_mode(m.mode() & 0o777))
                .map_err(io)?;
            temp.sync_all().map_err(io)?;
            Some(Identity::from(&m))
        } else {
            None
        };
        check()?;
        if Identity::from(&child(dir, &slot, false)?.metadata().map_err(io)?) != id {
            return Err(Fault::Changed);
        }
        rename(
            dir,
            &slot,
            dir,
            leaf,
            if old.is_some() {
                libc::RENAME_SWAP
            } else {
                libc::RENAME_EXCL
            },
        )?;
        Ok(before)
    };
    let before = match prepare() {
        Ok(value) => value,
        Err(e) => {
            let _ = unlink_owned(dir, &slot, id);
            return Err(e);
        }
    };
    persistence.swapped().map_err(|_| Fault::Incomplete)?;
    let verify = |path: &str, expected: Identity, bytes: &[u8]| -> bool {
        let at = child(dir, path, false).and_then(|f| f.metadata().map_err(io));
        at.is_ok_and(|m| Identity::from(&m) == expected)
            && read(dir, path, bytes.len() as u64).is_ok_and(|v| v == bytes)
    };
    if !verify(leaf, id, new) {
        return Err(Fault::Incomplete);
    }
    if let (Some(original), Some(bytes)) = (before, old) {
        if !verify(&slot, original, bytes) {
            if verify(leaf, id, new)
                && rename(dir, &slot, dir, leaf, libc::RENAME_SWAP).is_ok()
                && verify(&slot, id, new)
            {
                let _ = unlink_owned(dir, &slot, id);
                return Err(Fault::Changed);
            }
            return Err(Fault::Incomplete);
        }
        dir.sync_all().map_err(|_| Fault::Incomplete)?;
        unlink_owned(dir, &slot, original).map_err(|_| Fault::Incomplete)?;
    }
    dir.sync_all().map_err(|_| Fault::Incomplete)?;
    Ok(id)
}
