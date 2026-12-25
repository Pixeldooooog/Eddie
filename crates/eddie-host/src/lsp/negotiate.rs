use super::{peer::Peer, uri};
use crate::{lifecycle::Grant, opaque};
use eddie_core::{
    commands::{Fault, Result},
    languages::{Capability, Encoding, Lease, State},
    workspace::VERSION,
};
use serde_json::{json, Value};
use std::time::Duration;

pub struct Features {
    pub lease: Lease,
    pub version: Option<String>,
    pub delta: bool,
    pub pull: bool,
    pub save: Option<bool>,
}
fn supported(caps: &Value, key: &str) -> bool {
    caps[key] == true || caps[key].is_object()
}
fn negotiate(caps: &Value, g: &Grant, server: &str, generation: u32) -> Result<Features> {
    use Capability::*;
    if !caps.is_object() {
        return Err(Fault::Invalid);
    }
    let encoding = match caps
        .get("positionEncoding")
        .and_then(Value::as_str)
        .unwrap_or("utf-16")
    {
        "utf-8" => Encoding::Utf8,
        "utf-16" => Encoding::Utf16,
        "utf-32" => Encoding::Utf32,
        _ => return Err(Fault::Unsupported),
    };
    let sync = &caps["textDocumentSync"];
    let change = sync
        .as_u64()
        .or_else(|| sync["change"].as_u64())
        .unwrap_or(0);
    if !matches!(change, 1 | 2) || sync["openClose"] == false {
        return Err(Fault::Unsupported);
    }
    let save = if supported(sync, "save") {
        Some(sync["save"]["includeText"] == true)
    } else {
        None
    };
    let mut capabilities = vec![Diagnostics];
    for (key, action) in [
        ("definitionProvider", Definition),
        ("typeDefinitionProvider", TypeDefinition),
        ("referencesProvider", References),
        ("implementationProvider", Implementation),
        ("hoverProvider", Hover),
        ("completionProvider", Completion),
        ("callHierarchyProvider", CallHierarchy),
        ("documentSymbolProvider", DocumentSymbol),
        ("documentFormattingProvider", Formatting),
        ("renameProvider", Rename),
        ("codeActionProvider", CodeAction),
    ] {
        if supported(caps, key) {
            capabilities.push(action)
        }
    }
    Ok(Features {
        version: None,
        lease: Lease {
            version: VERSION,
            id: opaque(),
            root: g.ticket.root.clone(),
            server: server.into(),
            generation,
            encoding,
            capabilities,
            state: State::Ready,
        },
        delta: change == 2,
        pull: supported(caps, "diagnosticProvider"),
        save,
    })
}

pub fn initialize(
    peer: &mut Peer,
    g: &Grant,
    server: &str,
    generation: u32,
    cancel: impl Fn() -> bool,
) -> Result<Features> {
    let root = uri::root(g)?;
    let folder = json!({"name":"Workspace","uri":root});
    let body = json!({
        "processId":std::process::id(),"clientInfo":{"name":"Eddie","version":env!("CARGO_PKG_VERSION")},
        "rootUri":root,"workspaceFolders":[folder],
        "capabilities":{
            "general":{"positionEncodings":["utf-16","utf-8","utf-32"]},
            "workspace":{"workspaceFolders":true,"configuration":true,"applyEdit":false,
                "workspaceEdit":{"documentChanges":true}},
            "textDocument":{
                "synchronization":{"didSave":true},
                "publishDiagnostics":{"versionSupport":true},
                "diagnostic":{},
                "completion":{"completionItem":{"snippetSupport":false,"documentationFormat":["plaintext"]}},
                "hover":{"contentFormat":["plaintext"]},
                "documentSymbol":{"hierarchicalDocumentSymbolSupport":true},
                "definition":{"linkSupport":true},"typeDefinition":{"linkSupport":true},
                "implementation":{"linkSupport":true},"references":{},"callHierarchy":{},
                "rename":{"prepareSupport":false},"formatting":{},
                "codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":["","quickfix","refactor","source.organizeImports"]}}}
            }
        }
    });
    let response = peer.ask(
        "initialize",
        body,
        Duration::from_secs(20),
        cancel,
        |_, _| {},
    )?;
    let mut features = negotiate(&response["capabilities"], g, server, generation)?;
    features.version = response["serverInfo"]["version"]
        .as_str()
        .filter(|v| {
            !v.is_empty()
                && v.len() <= 96
                && v.chars()
                    .all(|x| x.is_ascii_alphanumeric() || ".-+ _()".contains(x))
        })
        .map(str::to_owned);
    peer.notify("initialized", json!({}))?;
    Ok(features)
}
