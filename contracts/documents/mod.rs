use crate::workspace::Location;
use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Preview,
    Pinned,
    ReadOnly,
    Chunk,
    Full,
}
#[derive(Debug, Copy, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Latin1,
    Gb18030,
}
#[derive(Debug, Copy, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Ending {
    Lf,
    CrLf,
    Cr,
    Mixed,
}
#[derive(Debug, Copy, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Format {
    pub encoding: Encoding,
    pub bom: bool,
    pub ending: Ending,
}
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub id: String,
    pub stamp: String,
    pub size: u64,
    pub digest: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub line: u32,
    pub utf16: u32,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub start: Position,
    pub end: Position,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Snapshot {
    pub location: Location,
    pub disk: Revision,
    pub document_version: u32,
    pub content_id: String,
    pub ranges: Vec<Span>,
    pub dirty: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub version: u8,
    pub disk: Revision,
    pub text: String,
    pub format: Format,
    pub lease: Option<String>,
    pub owner: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Opened {
    Text {
        document: Document,
    },
    Large {
        size: u64,
        stamp: String,
        reason: String,
    },
    Binary {
        size: u64,
        stamp: String,
    },
    Encoding {
        size: u64,
        stamp: String,
    },
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Edit {
    pub location: Location,
    pub lease: String,
    pub disk: Revision,
    pub document_version: u32,
    pub format: Format,
    pub text: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Saved {
    pub version: u8,
    pub disk: Revision,
    pub document_version: u32,
    pub format: Format,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Recovery {
    pub version: u8,
    pub id: String,
    pub root: String,
    pub path: String,
    pub at: u64,
    pub disk: Revision,
    pub document_version: u32,
    pub format: Format,
    pub text: String,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ws3_document_wire_v1() {
        let s = include_str!("example.json");
        let d: Document = serde_json::from_str(s).unwrap();
        assert_eq!(d.version, 1);
        assert_eq!(d.format.ending, Ending::CrLf);
        assert_eq!(d.text.encode_utf16().count(), 6);
        assert_eq!(
            serde_json::to_value(d).unwrap(),
            serde_json::from_str::<serde_json::Value>(s).unwrap()
        );
    }
}
