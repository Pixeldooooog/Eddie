use crate::{
    commands::{Fault, Result},
    documents::{Format, Position, Revision},
    workspace::VERSION,
};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub version: u8,
    pub packs: Vec<Pack>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    pub id: String,
    pub label: String,
    pub extensions: Vec<String>,
    pub filenames: Vec<String>,
    pub grammar: String,
    pub server: Option<String>,
    pub sdk: Option<String>,
    pub formatter: Option<String>,
    pub debugger: Option<String>,
    pub args: Vec<String>,
}
pub static REGISTRY: LazyLock<Registry> = LazyLock::new(|| {
    serde_json::from_str(include_str!("packs.json")).expect("bundled pack manifest")
});
pub fn pack(language: &str) -> Result<&'static Pack> {
    if REGISTRY.version != VERSION {
        return Err(Fault::Unsupported);
    }
    REGISTRY
        .packs
        .iter()
        .find(|p| p.id == language)
        .ok_or(Fault::Invalid)
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub name: String,
    pub installed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Discovery {
    pub version: u8,
    pub language: String,
    pub server: Option<Tool>,
    pub sdk: Option<Tool>,
    pub formatter: Option<Tool>,
    pub debugger: Option<Tool>,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    #[serde(rename = "utf-8")]
    Utf8,
    #[serde(rename = "utf-16")]
    Utf16,
    #[serde(rename = "utf-32")]
    Utf32,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Capability {
    Definition,
    TypeDefinition,
    Implementation,
    References,
    Hover,
    Completion,
    Diagnostics,
    CallHierarchy,
    DocumentSymbol,
    Formatting,
    Rename,
    CodeAction,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Starting,
    Ready,
    Idle,
    Stopped,
    Failed,
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Lease {
    pub version: u8,
    pub id: String,
    pub root: String,
    pub server: String,
    pub generation: u32,
    pub encoding: Encoding,
    pub capabilities: Vec<Capability>,
    pub state: State,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Document {
    pub path: String,
    pub language: String,
    pub document_version: u32,
    pub text: String,
    pub format: Format,
    pub disk: Revision,
    pub dirty: bool,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub path: String,
    pub start: Position,
    pub end: Position,
    pub label: String,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Diagnostic {
    pub document_version: u32,
    pub target: Anchor,
    pub severity: u8,
    pub message: String,
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn ls1_registry_is_unambiguous_and_only_names_binaries() {
        let mut ids = HashSet::new();
        let mut ext = HashSet::new();
        let mut names = HashSet::new();
        assert!(REGISTRY.packs.len() >= 40);
        for p in &REGISTRY.packs {
            assert!(ids.insert(&p.id));
            assert!(p.extensions.iter().all(|e| ext.insert(e)));
            assert!(p.filenames.iter().all(|n| names.insert(n)));
            for name in [&p.server, &p.sdk, &p.debugger, &p.formatter]
                .into_iter()
                .flatten()
            {
                assert!(name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')));
            }
        }
        assert!(pack("plaintext").unwrap().server.is_none());
        assert!(pack("../gopls").is_err());
    }
    #[test]
    fn ls4_shared_lease_uses_negotiated_encoding() {
        let lease: Lease = serde_json::from_str(include_str!("example.json")).unwrap();
        assert_eq!(lease.encoding, Encoding::Utf16);
        assert_eq!(lease.state, State::Ready);
        assert!(lease.capabilities.contains(&Capability::Definition));
        assert!(serde_json::from_str::<Lease>(
            &include_str!("example.json").replace("utf-16", "bytes")
        )
        .is_err());
    }
}
