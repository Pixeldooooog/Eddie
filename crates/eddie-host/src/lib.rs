//! Native services. WebViews never provide an absolute project path.
pub mod boundary;
pub mod changes;
pub mod lifecycle;
pub mod local;
pub mod sensitivity;

use eddie_core::commands::{Fault, Result};
use std::io::{Error, ErrorKind};
use std::sync::{Mutex, MutexGuard};

pub fn lock<T>(cell: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    cell.lock().map_err(|_| Fault::Unavailable)
}

pub fn opaque() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

pub fn io(e: Error) -> Fault {
    match e.kind() {
        ErrorKind::NotFound => Fault::Missing,
        ErrorKind::AlreadyExists => Fault::Changed,
        ErrorKind::StorageFull | ErrorKind::WriteZero => Fault::Incomplete,
        ErrorKind::InvalidInput => Fault::InvalidPath,
        _ => Fault::Denied,
    }
}
pub mod atomic;
pub mod debug;
pub mod diagnostics;
pub mod documents;
pub mod executable;
pub mod files;
pub mod framing;
pub mod git;
pub mod lsp;
pub mod otto;
pub mod panels;
pub mod privacy;
pub mod process;
pub mod pty;
pub mod recovery;
pub mod resources;
pub mod search;
pub mod settings;
pub mod symbols;
