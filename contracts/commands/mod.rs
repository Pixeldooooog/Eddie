use serde::{Deserialize, Serialize};

// Only send stable, non-sensitive codes over IPC. Never serialize OS errors or arguments.
#[derive(Debug, PartialEq, Eq, Copy, Clone, Serialize, Deserialize)]
pub enum Fault {
    #[serde(rename = "workspace.expired")]
    Expired,
    #[serde(rename = "workspace.untrusted")]
    Untrusted,
    #[serde(rename = "file.invalidPath")]
    InvalidPath,
    #[serde(rename = "file.denied")]
    Denied,
    #[serde(rename = "file.missing")]
    Missing,
    #[serde(rename = "file.changed")]
    Changed,
    #[serde(rename = "file.limit")]
    Limit,
    #[serde(rename = "save.incomplete")]
    Incomplete,
    #[serde(rename = "command.unknown")]
    Unknown,
    #[serde(rename = "command.stale")]
    Stale,
    #[serde(rename = "command.denied")]
    Forbidden,
    #[serde(rename = "command.invalid")]
    Invalid,
    #[serde(rename = "command.cancelled")]
    Cancelled,
    #[serde(rename = "service.unavailable")]
    Unavailable,
    #[serde(rename = "service.busy")]
    Busy,
    #[serde(rename = "terminal.write")]
    TerminalWrite,
    #[serde(rename = "terminal.paste")]
    TerminalPaste,
    #[serde(rename = "terminal.key")]
    TerminalKey,
    #[serde(rename = "service.timeout")]
    Timeout,
    #[serde(rename = "storage.unsupported")]
    Unsupported,
    #[serde(rename = "change.conflict")]
    Conflict,
    #[serde(rename = "change.partial")]
    Partial,
    #[serde(rename = "debug.rejected")]
    DebugRejected,
    #[serde(rename = "debug.exited")]
    DebugExited,
    #[serde(rename = "git.unsupported")]
    GitUnsupported,
    #[serde(rename = "git.dirty")]
    GitDirty,
    #[serde(rename = "git.markers")]
    GitMarkers,
    #[serde(rename = "language.partialRename")]
    PartialRename,
    #[serde(rename = "change.noPreimage")]
    NoPreimage,
}

pub type Result<T> = std::result::Result<T, Fault>;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    Read,
    Navigate,
    Preview,
    Apply,
    Undo,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome<T> {
    pub version: u8,
    pub generation: u32,
    pub effect: Effect,
    pub value: T,
}
