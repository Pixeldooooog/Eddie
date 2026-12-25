use crate::{io, lock};
use eddie_core::{
    commands::{Fault, Result},
    trust::relative,
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::{CStr, CString, OsStr},
    fs::{self, File, Metadata, OpenOptions},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawFd, FromRawFd},
    },
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct Identity {
    pub device: u64,
    pub inode: u64,
}
impl From<&Metadata> for Identity {
    fn from(m: &Metadata) -> Self {
        Self {
            device: m.dev(),
            inode: m.ino(),
        }
    }
}
impl Identity {
    pub fn key(self) -> String {
        format!("{:x}-{:x}", self.device, self.inode)
    }
}
pub struct Boundary {
    directory: File,
    base: PathBuf,
    single: Option<String>,
    selected: Mutex<Identity>,
}

pub fn real_path(file: &File) -> Result<PathBuf> {
    let mut buf = [0u8; libc::MAXPATHLEN as usize];
    // F_GETPATH writes a NUL-terminated string of at most MAXPATHLEN bytes.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, buf.as_mut_ptr()) } != 0 {
        return Err(Fault::Changed);
    }
    let bytes = CStr::from_bytes_until_nul(&buf).map_err(|_| Fault::InvalidPath)?;
    Ok(PathBuf::from(OsStr::from_bytes(bytes.to_bytes())))
}

pub fn child(parent: &File, name: &str, directory: bool) -> Result<File> {
    relative(name, false)?;
    if name.contains('/') {
        return Err(Fault::InvalidPath);
    }
    let leaf = CString::new(name).map_err(|_| Fault::InvalidPath)?;
    let flags = libc::O_RDONLY
        | libc::O_CLOEXEC
        | libc::O_NOFOLLOW
        | libc::O_NONBLOCK
        | if directory { libc::O_DIRECTORY } else { 0 };
    // Each step is a single validated component relative to a still-open directory.
    let fd = unsafe { libc::openat(parent.as_raw_fd(), leaf.as_ptr(), flags) };
    if fd < 0 {
        return Err(io(std::io::Error::last_os_error()));
    }
    // Ownership of the successful openat result transfers to File.
    let file = unsafe { File::from_raw_fd(fd) };
    let meta = file.metadata().map_err(io)?;
    if !(meta.is_file() || meta.is_dir()) || (!directory && !meta.is_file()) {
        return Err(Fault::Denied);
    }
    Ok(file)
}

impl Boundary {
    pub fn select(path: &Path) -> Result<Self> {
        let meta = fs::symlink_metadata(path).map_err(io)?;
        if !meta.is_file() && !meta.is_dir() {
            return Err(Fault::Denied);
        }
        let path = path.canonicalize().map_err(io)?;
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or(Fault::InvalidPath)?;
        relative(name, false)?;
        let (base, single) = if meta.is_file() {
            (
                path.parent().ok_or(Fault::InvalidPath)?.to_owned(),
                Some(name.to_owned()),
            )
        } else {
            (path, None)
        };
        let directory = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&base)
            .map_err(io)?;
        let this = Self {
            directory,
            base,
            single,
            selected: Mutex::new(Identity::from(&meta)),
        };
        this.verify()?;
        Ok(this)
    }
    pub fn verify(&self) -> Result<()> {
        if real_path(&self.directory)? != self.base
            || Identity::from(&self.directory.metadata().map_err(io)?)
                != Identity::from(&fs::symlink_metadata(&self.base).map_err(io)?)
        {
            return Err(Fault::Changed);
        }
        let meta = fs::symlink_metadata(self.path()).map_err(io)?;
        if Identity::from(&meta) != self.identity()? {
            return Err(Fault::Changed);
        }
        Ok(())
    }
    pub fn identity(&self) -> Result<Identity> {
        Ok(*lock(&self.selected)?)
    }
    pub fn path(&self) -> PathBuf {
        self.single
            .as_ref()
            .map(|s| self.base.join(s))
            .unwrap_or_else(|| self.base.clone())
    }
    pub fn single(&self) -> Option<&str> {
        self.single.as_deref()
    }
    pub fn name(&self) -> Result<String> {
        self.path()
            .file_name()
            .and_then(OsStr::to_str)
            .map(str::to_owned)
            .ok_or(Fault::InvalidPath)
    }
    fn walk(&self, rel: &str) -> Result<File> {
        let mut dir = self.directory.try_clone().map_err(io)?;
        if !rel.is_empty() {
            for part in rel.split('/') {
                dir = child(&dir, part, true)?;
            }
        }
        self.contains(&dir)?;
        Ok(dir)
    }
    pub fn contains(&self, file: &File) -> Result<()> {
        let path = real_path(file)?;
        if !path.starts_with(&self.base) {
            return Err(Fault::InvalidPath);
        }
        Ok(())
    }
    pub fn dir(&self, rel: &str) -> Result<File> {
        relative(rel, true)?;
        if self.single.is_some() {
            return Err(Fault::Denied);
        }
        self.verify()?;
        self.walk(rel)
    }
    pub fn parent<'a>(&self, rel: &'a str) -> Result<(File, &'a str)> {
        relative(rel, false)?;
        if self.single.as_ref().is_some_and(|s| s != rel) {
            return Err(Fault::Denied);
        }
        self.verify()?;
        let (prefix, leaf) = rel.rsplit_once('/').unwrap_or(("", rel));
        Ok((self.walk(prefix)?, leaf))
    }
    pub fn file(&self, rel: &str) -> Result<File> {
        let (dir, name) = self.parent(rel)?;
        let file = child(&dir, name, false)?;
        self.contains(&file)?;
        let meta = file.metadata().map_err(io)?;
        if self.single.is_some() && Identity::from(&meta) != self.identity()? {
            return Err(Fault::Changed);
        }
        if meta.nlink() != 1 {
            return Err(Fault::Denied);
        }
        Ok(file)
    }
    pub fn saved(&self, before: Identity, after: Identity) -> Result<()> {
        if self.single.is_some() {
            let mut current = lock(&self.selected)?;
            if *current != before {
                return Err(Fault::Changed);
            }
            *current = after;
        }
        Ok(())
    }
}
