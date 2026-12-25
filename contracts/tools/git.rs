use crate::changes::Hunk;
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    pub old: Option<String>,
    pub index: String,
    pub stage: Option<String>,
    pub work: String,
    pub conflict: bool,
    pub submodule: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    pub head: Option<String>,
    pub branch: String,
    pub entries: Vec<Entry>,
    pub skipped: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    pub at: i64,
    pub subject: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blame {
    pub commit: Commit,
    pub path: String,
    pub line: u32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub name: String,
    pub hash: String,
    pub current: bool,
    pub occupied: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub version: u8,
    pub id: String,
    pub path: String,
    pub hunks: Vec<Hunk>,
    pub whole: bool,
    pub unstage: bool,
    pub conflict: bool,
    pub detail: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub version: u8,
    pub id: String,
    pub head: Option<String>,
    pub branch: String,
    pub files: Vec<String>,
    pub summary: String,
    pub diff: String,
}
