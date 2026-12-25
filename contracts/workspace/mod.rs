use serde::{Deserialize, Serialize};

pub const VERSION: u8 = 1;

/// Opaque to the UI. Authority is checked against the caller and live host state.
#[derive(Clone, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    pub version: u8,
    pub window: String,
    pub workspace: String,
    pub generation: u32,
    pub root: String,
    pub token: String,
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Browse,
    Edit,
    Execute,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Root {
    pub name: String,
    pub single_file: bool,
    pub trusted: bool,
    pub ticket: Ticket,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub version: u8,
    pub window: String,
    pub id: String,
    pub generation: u32,
    pub roots: Vec<Root>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub ticket: Ticket,
    pub path: String,
}
