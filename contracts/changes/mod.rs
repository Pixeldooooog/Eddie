use crate::documents::{Format, Revision};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Earlier,
    During,
    Unknown,
    Eddie,
}
#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Modified,
    Added,
    Deleted,
    Renamed,
    Binary,
    Missing,
    Conflict,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Before {
    Text {
        content: String,
        format: Format,
        disk: Revision,
    },
    Object {
        commit: String,
        path: String,
    },
    Absent,
    Unavailable {
        reason: String,
    },
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Seed {
    pub path: String,
    pub old: Option<String>,
    pub index: String,
    pub stage: Option<String>,
    pub work: String,
    pub before: Before,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub version: u8,
    pub id: String,
    pub root: String,
    pub at: u64,
    pub git: bool,
    pub head: Option<String>,
    pub branch: String,
    pub seeds: Vec<Seed>,
    pub unlisted: bool,
    pub skipped: usize,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub path: String,
    pub old: Option<String>,
    pub origin: Origin,
    pub prior: bool,
    pub kind: Kind,
    pub reason: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overview {
    pub version: u8,
    pub id: String,
    pub git: bool,
    pub reset: bool,
    pub skipped: usize,
    pub items: Vec<Item>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Hunk {
    /// Zero-based line indices, with exact terminators in both strings.
    pub old: u32,
    pub new: u32,
    pub removed: String,
    pub added: String,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub path: String,
    pub parent: String,
    pub disk: Option<Revision>,
    pub hunks: Vec<Hunk>,
    pub reversible: bool,
    pub reason: Option<String>,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub path: String,
    pub disk: Revision,
    pub text: String,
    pub format: Format,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub path: String,
    pub lease: String,
    pub version: u32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    pub version: u8,
    pub id: String,
    pub items: Vec<Comparison>,
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Pending,
    Writing,
    Applied,
    Conflict,
    Failed,
    Uncertain,
    Reverted,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalEntry {
    pub path: String,
    pub before: Before,
    pub digest: String,
    pub saved: Option<Revision>,
    pub phase: Phase,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    pub version: u8,
    pub id: String,
    pub root: String,
    pub at: u64,
    pub undo: Option<String>,
    pub entries: Vec<JournalEntry>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub version: u8,
    pub id: String,
    pub at: u64,
    pub complete: bool,
    pub entries: Vec<Outcome>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub path: String,
    pub phase: Phase,
    pub saved: Option<Revision>,
}
impl Journal {
    pub fn receipt(&self) -> Receipt {
        Receipt {
            version: self.version,
            id: self.id.clone(),
            at: self.at,
            complete: !self.entries.is_empty()
                && self
                    .entries
                    .iter()
                    .all(|e| matches!(e.phase, Phase::Applied | Phase::Reverted)),
            entries: self
                .entries
                .iter()
                .map(|e| Outcome {
                    path: e.path.clone(),
                    phase: e.phase,
                    saved: e.saved.clone(),
                })
                .collect(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rv4_half_applied_is_never_complete() {
        let src = include_str!("example.json");
        let journal: Journal = serde_json::from_str(src).unwrap();
        assert_eq!(journal.entries[1].phase, Phase::Writing);
        assert!(!journal.receipt().complete);
        let output = serde_json::to_value(journal.receipt()).unwrap();
        for entry in output["entries"].as_array().unwrap() {
            let fields = entry.as_object().unwrap();
            assert_eq!(fields.len(), 3);
            assert!(["path", "phase", "saved"]
                .iter()
                .all(|key| fields.contains_key(*key)));
            assert!(!fields.contains_key("before") && !fields.contains_key("digest"));
        }
        assert_eq!(output["entries"][0]["saved"]["digest"], "0".repeat(64));
    }
}
