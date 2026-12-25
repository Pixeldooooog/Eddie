use crate::workspace::Location;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    File,
    Directory,
    Link,
    Other,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub id: String,
    pub kind: Kind,
    pub hidden: bool,
    pub ignored: bool,
    pub excluded: bool,
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visibility {
    pub hidden: bool,
    pub ignored: bool,
    pub excluded: bool,
}
impl Visibility {
    pub fn includes(&self, e: &Entry) -> bool {
        (!e.hidden || self.hidden) && (!e.ignored || self.ignored) && (!e.excluded || self.excluded)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    pub location: Location,
    pub visibility: Visibility,
    pub offset: usize,
    pub revision: Option<String>,
    #[serde(default)]
    pub reverse: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub version: u8,
    pub entries: Vec<Entry>,
    pub revision: String,
    pub total: usize,
    pub offset: usize,
    pub skipped: u32,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Observe {
    pub path: String,
    pub revision: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Events {
    pub sequence: u32,
    pub changed: Vec<String>,
    pub overflow: bool,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Hit {
    pub path: String,
    pub line: usize,
    pub column: usize,
    pub end: usize,
    pub text: String,
    pub source: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub version: u8,
    pub query: String,
    pub hits: Vec<Hit>,
    pub scanned: usize,
    pub skipped: usize,
    pub done: bool,
    pub truncated: bool,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ws2_compatible_page() {
        let result: Page = serde_json::from_str(include_str!("example.json")).unwrap();
        let e = &result.entries[0];
        assert!(!Visibility::default().includes(e));
        assert!(!Visibility {
            hidden: true,
            ..Visibility::default()
        }
        .includes(e));
        assert!(Visibility {
            hidden: true,
            ignored: true,
            excluded: false
        }
        .includes(e));
    }
}
