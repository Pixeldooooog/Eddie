use crate::{documents::Revision, workspace::Ticket};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    Claude,
    Codex,
    Custom,
    Shell,
}
#[derive(Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub version: u8,
    pub ticket: Ticket,
    pub id: String,
    pub serial: u32,
    pub provider: Provider,
    pub cwd: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    pub ticket: Ticket,
    pub cwd: String,
    pub provider: Provider,
    pub resume: bool,
    pub custom: Option<String>,
    pub cols: u16,
    pub rows: u16,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    pub provider: Provider,
    pub available: bool,
    pub resume: bool,
    pub selection: bool,
    pub mode: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type", deny_unknown_fields)]
pub enum Keyboard {
    Key { data: String },
    Return,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub path: String,
    pub directory: bool,
    pub start: Option<u32>,
    pub end: Option<u32>,
    pub disk: Option<Revision>,
}
#[derive(Serialize, Deserialize, Copy, Clone, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Tree,
    Selection,
    Clipboard,
    Diff,
    Diagnostic,
    Terminal,
    Commit,
    File,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Insert {
    pub panel: Panel,
    pub source: Source,
    pub references: Vec<Reference>,
    pub text: Option<String>,
    pub bracketed: bool,
    pub sensitive: bool,
    pub large: bool,
    #[serde(default)]
    pub multiline: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub panel: Panel,
    pub path: String,
    pub line: u32,
    pub column: u32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Located {
    pub paths: Vec<String>,
    pub outside: bool,
    pub line: u32,
    pub column: u32,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    pub data: Vec<u8>,
    pub exited: bool,
    pub code: Option<i32>,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ag1_versioned_window_bound_panel_and_no_submit_option() {
        let sample = include_str!("example.json");
        let panel: Panel = serde_json::from_str(sample).unwrap();
        assert_eq!(panel.ticket.generation, 3);
        assert_eq!(panel.provider, Provider::Claude);
        let mut v = serde_json::json!({"panel":panel,"source":"tree","references":[],"text":null,"bracketed":false,"sensitive":false,"large":false});
        assert!(serde_json::from_value::<Insert>(v.clone()).is_ok());
        v["submit"] = serde_json::json!(true);
        assert!(serde_json::from_value::<Insert>(v).is_err());
    }
}
