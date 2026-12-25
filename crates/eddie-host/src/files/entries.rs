use crate::{boundary::Identity, io};
use eddie_core::{commands::Result, files::Kind, trust::relative};
use std::{
    ffi::CStr,
    fs::File,
    io::Error,
    os::unix::{fs::MetadataExt, io::AsRawFd},
    ptr::NonNull,
};

struct Stream(NonNull<libc::DIR>);
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            libc::closedir(self.0.as_ptr());
        }
    }
}
impl Stream {
    fn open(dir: &File) -> Result<Self> {
        // Opening "." allocates an independent offset. dup would share it with other readers.
        let fd = unsafe {
            libc::openat(
                dir.as_raw_fd(),
                c".".as_ptr(),
                libc::O_RDONLY | libc::O_CLOEXEC | libc::O_DIRECTORY,
            )
        };
        if fd < 0 {
            return Err(io(Error::last_os_error()));
        }
        // fdopendir owns the descriptor only on success.
        let stream = unsafe { libc::fdopendir(fd) };
        if let Some(value) = NonNull::new(stream) {
            Ok(Self(value))
        } else {
            let error = Error::last_os_error();
            unsafe {
                libc::close(fd);
            }
            Err(io(error))
        }
    }
}
pub fn each(dir: &File, mut visit: impl FnMut(&str, Identity, Kind) -> Result<()>) -> Result<u32> {
    let stream = Stream::open(dir)?;
    let mut skipped = 0u32;
    let device = dir.metadata().map_err(io)?.dev();
    loop {
        // The stream is local and the borrowed dirent is consumed before the next readdir.
        let item = unsafe {
            *libc::__error() = 0;
            libc::readdir(stream.0.as_ptr()).as_ref()
        };
        let Some(item) = item else {
            if unsafe { *libc::__error() } != 0 {
                return Err(io(Error::last_os_error()));
            }
            break;
        };
        let Ok(name) = unsafe { CStr::from_ptr(item.d_name.as_ptr()) }.to_str() else {
            skipped += 1;
            continue;
        };
        if name == "." || name == ".." {
            continue;
        }
        if relative(name, false).is_err() {
            skipped += 1;
            continue;
        }
        let kind = match item.d_type {
            libc::DT_DIR => Kind::Directory,
            libc::DT_REG => Kind::File,
            libc::DT_LNK => Kind::Link,
            _ => Kind::Other,
        };
        visit(
            name,
            Identity {
                device,
                inode: item.d_ino,
            },
            kind,
        )?;
    }
    Ok(skipped)
}
