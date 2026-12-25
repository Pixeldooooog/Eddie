//! Translate all locations in the host. The WebView never executes an LSP command or URI.
use super::{
    client::Client,
    document::{clip, Open},
    uri,
};
use crate::documents::{codec, disk};
use eddie_core::{
    commands::{Fault, Result},
    documents::{Position, Span},
    languages::{Anchor, Capability, Encoding},
    positions::{Lines, Range},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Query {
    pub path: String,
    pub version: u32,
    pub position: Position,
    pub capability: Capability,
    pub outgoing: bool,
}
#[derive(Serialize)]
struct Location {
    target: Anchor,
    version: Option<u32>,
    stamp: String,
}
#[derive(Serialize)]
struct Suggestion {
    label: String,
    detail: String,
    text: String,
    span: Option<Span>,
}
#[derive(Default, Serialize)]
struct Answer {
    generation: u32,
    version: u32,
    locations: Vec<Location>,
    choices: Vec<Suggestion>,
    hover: String,
    skipped: usize,
}
struct Source {
    lines: Lines,
    text: String,
    stamp: String,
}
#[derive(Default)]
struct Lookup {
    files: HashMap<String, Source>,
    bytes: usize,
    count: usize,
}
fn span(lines: &Lines, text: &str, range: Range, enc: Encoding) -> Result<Span> {
    lines.span(text, range, enc)?;
    Ok(Span {
        start: lines.editor(text, range.start, enc)?,
        end: lines.editor(text, range.end, enc)?,
    })
}
impl Lookup {
    fn map(&mut self, client: &Client, uri: &str, range: &Value, label: &str) -> Result<Location> {
        self.count += 1;
        if self.count > 512 {
            return Err(Fault::Limit);
        }
        let path = uri::resolve(&client.grant, uri)?;
        let (text, lines, stamp, version) = if let Some(open) = client.docs.get(&path) {
            (
                &open.doc.text,
                &open.lines,
                &open.doc.disk.stamp,
                Some(open.doc.document_version),
            )
        } else {
            if !self.files.contains_key(&path) {
                if self.files.len() >= 128 || self.bytes >= 16 * 1024 * 1024 {
                    return Err(Fault::Limit);
                }
                let (bytes, rev) = disk::read(client.grant.boundary.file(&path)?, 4 * 1024 * 1024)?;
                self.bytes += bytes.len();
                let (text, _) = codec::decode(&bytes, None)?;
                self.files.insert(
                    path.clone(),
                    Source {
                        lines: Lines::new(&text)?,
                        text,
                        stamp: rev.stamp,
                    },
                );
            }
            let file = &self.files[&path];
            (&file.text, &file.lines, &file.stamp, None)
        };
        let r = serde_json::from_value(range.clone()).map_err(|_| Fault::Invalid)?;
        let Span { start, end } = span(lines, text, r, client.encoding())?;
        let label = if label.is_empty() {
            let row = lines.content(text, start.line)?;
            clip(row.trim(), 180)
        } else {
            clip(label, 180)
        };
        Ok(Location {
            target: Anchor {
                path,
                start,
                end,
                label,
            },
            version,
            stamp: stamp.clone(),
        })
    }
}
fn as_rows(value: &Value) -> &[Value] {
    match value {
        Value::Array(rows) => rows,
        Value::Null => &[],
        _ => std::slice::from_ref(value),
    }
}
fn hover(content: &Value) -> String {
    let mut blocks = vec![];
    for item in as_rows(content).iter().take(12) {
        if let Some(value) = item.as_str().or_else(|| item["value"].as_str()) {
            blocks.push(clip(value, 4096));
        }
    }
    clip(&blocks.join("\n\n"), 16384)
}
fn suggestion(item: &Value, open: &Open, p: &Position, enc: Encoding) -> Option<Suggestion> {
    // Only plain text at the caret is accepted. Imports and command-bearing suggestions
    // would affect additional state and have to go through a separate reviewed action.
    if item["insertTextFormat"] == 2
        || !item["command"].is_null()
        || !item["additionalTextEdits"].is_null()
            && item["additionalTextEdits"]
                .as_array()
                .is_none_or(|a| !a.is_empty())
    {
        return None;
    }
    let label = item["label"].as_str()?;
    let edit = &item["textEdit"];
    let (text, span) = if edit.is_null() {
        (item["insertText"].as_str().unwrap_or(label), None)
    } else {
        let raw = edit.get("range").or_else(|| edit.get("insert"))?;
        let range = serde_json::from_value(raw.clone()).ok()?;
        let s = span(&open.lines, &open.doc.text, range, enc).ok()?;
        if s.start.line != p.line
            || s.end.line != p.line
            || s.start.utf16 > p.utf16
            || s.end.utf16 < p.utf16
        {
            return None;
        }
        (edit["newText"].as_str()?, Some(s))
    };
    if text.is_empty() || text.len() > 2048 || text.chars().any(char::is_control) {
        return None;
    }
    Some(Suggestion {
        label: clip(label, 200),
        detail: clip(item["detail"].as_str().unwrap_or(""), 200),
        text: text.into(),
        span,
    })
}
impl Answer {
    fn locations(&mut self, client: &Client, result: &Value, source: &str, key: Option<&str>) {
        let mut lookup = Lookup::default();
        let mut stack = as_rows(result).iter().rev().collect::<Vec<_>>();
        while let Some(row) = stack.pop() {
            if lookup.count >= 512 {
                self.skipped += stack.len() + 1;
                break;
            }
            let item = key.map_or(row, |k| &row[k]);
            let location = item.get("location").unwrap_or(item);
            let uri = location
                .get("uri")
                .or_else(|| location.get("targetUri"))
                .and_then(Value::as_str);
            let uri = if let Some(uri) = uri {
                uri
            } else if location.get("name").is_some() && key.is_none() {
                source
            } else {
                self.skipped += 1;
                continue;
            };
            let range = location
                .get("targetSelectionRange")
                .or_else(|| location.get("selectionRange"))
                .unwrap_or(&location["range"]);
            let label = item["name"].as_str().unwrap_or("");
            match lookup.map(client, uri, range, label) {
                Ok(hit) => self.locations.push(hit),
                Err(_) => self.skipped += 1,
            }
            if let Some(children) = item["children"].as_array() {
                stack.extend(children.iter().rev());
            }
        }
    }
}
impl Client {
    pub fn navigate(&mut self, q: Query) -> Result<Value> {
        use Capability::*;
        if !self.lease().capabilities.contains(&q.capability) {
            return Err(Fault::Unsupported);
        }
        let doc = self.current(&q.path, q.version)?;
        let uri = doc.uri.clone();
        let position = doc
            .lines
            .server(&doc.doc.text, &q.position, self.encoding())?;
        let mut params = json!({"textDocument":{"uri":uri},"position":position});
        let method = match q.capability {
            Definition => "textDocument/definition",
            TypeDefinition => "textDocument/typeDefinition",
            References => {
                params["context"] = json!({"includeDeclaration":true});
                "textDocument/references"
            }
            Implementation => "textDocument/implementation",
            Hover => "textDocument/hover",
            Completion => {
                params["context"] = json!({"triggerKind":1});
                "textDocument/completion"
            }
            CallHierarchy => "textDocument/prepareCallHierarchy",
            DocumentSymbol => {
                params = json!({"textDocument":{"uri":uri}});
                "textDocument/documentSymbol"
            }
            _ => return Err(Fault::Invalid),
        };
        let result = self.ask(method, params)?;
        let mut answer = Answer {
            generation: self.lease().generation,
            version: q.version,
            ..Answer::default()
        };
        match q.capability {
            Hover => answer.hover = hover(&result["contents"]),
            Completion => {
                let rows = as_rows(result.get("items").unwrap_or(&result));
                let doc = self.current(&q.path, q.version)?;
                for item in rows.iter().take(160) {
                    if let Some(completion) = suggestion(item, doc, &q.position, self.encoding()) {
                        answer.choices.push(completion)
                    }
                }
                answer.skipped = rows.len() - answer.choices.len();
            }
            CallHierarchy => {
                if let Some(item) = as_rows(&result).first() {
                    let raw = item["uri"].as_str().ok_or(Fault::Invalid)?;
                    uri::resolve(&self.grant, raw)?;
                    let (method, key) = if q.outgoing {
                        ("callHierarchy/outgoingCalls", "to")
                    } else {
                        ("callHierarchy/incomingCalls", "from")
                    };
                    let calls = self.ask(method, json!({"item":item}))?;
                    answer.locations(self, &calls, &uri, Some(key));
                }
            }
            _ => answer.locations(self, &result, &uri, None),
        }
        Ok(json!(answer))
    }
}
