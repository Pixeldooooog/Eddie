//! T114: a read-only S7 snapshot. The WebView never supplies a path.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::CString,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};
use tauri::{State, WebviewWindow};

const FILES: [&str; 7] = [
    "api/orders/handler.go",
    "api/orders/service.go",
    "api/orders/testdata/order.json",
    "api/users/service.go",
    "web/orders/client.ts",
    "资料/带 空格.ts",
    "untracked.md",
];
const LIMIT: u64 = 65536;
type Files = BTreeMap<&'static str, Option<String>>;

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct History {
    head: String,
    index: String,
}

#[derive(Deserialize)]
struct Manifest {
    history: History,
}

pub struct Trial {
    root: PathBuf,
    directory: File,
    history: History,
}

#[derive(Serialize)]
pub struct Snapshot {
    root: PathBuf,
    files: Files,
    history: History,
}

impl Trial {
    pub fn open(shop: &Path) -> Result<Self, &'static str> {
        let flags = libc::O_NOFOLLOW | libc::O_NONBLOCK;
        let directory = OpenOptions::new()
            .read(true)
            .custom_flags(flags | libc::O_DIRECTORY)
            .open(shop)
            .map_err(|_| "sample.root")?;
        let base = shop.parent().and_then(Path::parent).ok_or("sample.root")?;
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(flags)
            .open(base.join("manifest.json"))
            .map_err(|_| "sample.manifest")?;
        let manifest: Manifest =
            serde_json::from_str(&read_text(file)?).map_err(|_| "sample.manifest")?;
        Ok(Self {
            root: shop.to_owned(),
            directory,
            history: manifest.history,
        })
    }

    pub fn check_root(&self) -> Result<(), &'static str> {
        let expected = self.directory.metadata().map_err(|_| "sample.root")?;
        let actual = fs::symlink_metadata(&self.root).map_err(|_| "sample.root")?;
        if !actual.is_dir() || expected.dev() != actual.dev() || expected.ino() != actual.ino() {
            return Err("sample.changed");
        }
        Ok(())
    }

    fn read(&self) -> Result<Files, &'static str> {
        self.check_root()?;
        let mut files = Files::new();
        for path in FILES {
            files.insert(path, read_entry(&self.directory, path)?);
        }
        self.check_root()?;
        Ok(files)
    }

    pub fn verify(&self) -> Result<(), &'static str> {
        let files = self.read()?;
        if files.values().any(Option::is_none)
            || !files["api/orders/handler.go"]
                .as_deref()
                .and_then(|s| s.lines().nth(51))
                .is_some_and(|line| line.contains("shop 基线订单🍎"))
            || !self.history.head.contains("Region = 0")
            || !self.history.index.contains("Region = 1")
            || !files["api/orders/service.go"]
                .as_deref()
                .is_some_and(|s| s.contains("Retries = 2"))
        {
            return Err("sample.invalid");
        }
        Ok(())
    }
}

// Only called with names from FILES. Open each component relative to its pinned
// parent. A canonicalization check followed by a path open would follow swaps.
fn read_entry(root: &File, path: &'static str) -> Result<Option<String>, &'static str> {
    let mut parent = root.try_clone().map_err(|_| "sample.read")?;
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if matches!(part, "" | "." | "..") {
            return Err("sample.path");
        }
        let name = CString::new(part).map_err(|_| "sample.path")?;
        let mut flags = libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK;
        if parts.peek().is_some() {
            flags |= libc::O_DIRECTORY;
        }
        // SAFETY: parent stays open and name is a single NUL-terminated component.
        let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
        if fd < 0 {
            return match io::Error::last_os_error().kind() {
                io::ErrorKind::NotFound => Ok(None),
                _ => Err("sample.read"),
            };
        }
        // SAFETY: openat created a fresh descriptor and transfers ownership here.
        parent = unsafe { File::from_raw_fd(fd) };
    }
    read_text(parent).map(Some)
}

fn read_text(mut file: File) -> Result<String, &'static str> {
    let info = file.metadata().map_err(|_| "sample.read")?;
    if !info.is_file() || info.len() > LIMIT || info.nlink() != 1 {
        return Err("sample.content");
    }
    let mut data = String::new();
    file.by_ref()
        .take(LIMIT + 1)
        .read_to_string(&mut data)
        .map_err(|_| "sample.content")?;
    let after = file.metadata().map_err(|_| "sample.read")?;
    if data.len() as u64 != info.len()
        || after.len() != info.len()
        || after.nlink() != 1
        || after.mtime() != info.mtime()
        || after.mtime_nsec() != info.mtime_nsec()
    {
        return Err("sample.changed");
    }
    if data.contains('\0') || data.matches('\n').count() > 512 {
        return Err("sample.content");
    }
    Ok(data)
}

#[tauri::command]
pub fn trial_open(
    window: WebviewWindow,
    trial: State<'_, Trial>,
) -> Result<Snapshot, &'static str> {
    crate::panel::local(&window)?;
    Ok(Snapshot {
        root: trial.root.clone(),
        files: trial.read()?,
        history: trial.history.clone(),
    })
}

#[tauri::command]
pub fn trial_read(window: WebviewWindow, trial: State<'_, Trial>) -> Result<Files, &'static str> {
    crate::panel::local(&window)?;
    trial.read()
}

#[cfg(test)]
#[path = "test/shop.rs"]
mod tests;
