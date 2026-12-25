//! Convert server text edits to reviewable local changes. No applyEdit or command execution.
use super::{client::Client, document::clip, uri};
use crate::{
    changes,
    documents::{codec, disk},
    lifecycle::Grant,
};
use eddie_core::{
    changes::Intent,
    commands::{Fault, Result},
    documents::Span,
    languages::{Capability, Encoding},
    positions::{Lines, Range},
    review::diff::hunks,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::SystemTime};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Query {
    path: String,
    version: u32,
    capability: Capability,
    span: Span,
    tab_size: u8,
    new_name: Option<String>,
    choice: Option<String>,
}
struct Group<'a> {
    edits: &'a [Value],
    version: Option<u32>,
}
fn groups<'a>(g: &Grant, edit: &'a Value) -> Result<BTreeMap<String, Group<'a>>> {
    let mut result = BTreeMap::new();
    let mut count = 0;
    let mut add = |url: &str, items: &'a Value, version: Option<u32>| -> Result<()> {
        let path = uri::resolve(g, url)?;
        let edits = items.as_array().ok_or(Fault::Invalid)?.as_slice();
        count += edits.len();
        if edits.is_empty() {
            return Ok(());
        }
        if count > 10000 || result.len() >= 200 {
            return Err(Fault::Limit);
        }
        if result.insert(path, Group { edits, version }).is_some() {
            return Err(Fault::Conflict);
        }
        Ok(())
    };
    if !edit.is_object() || !edit["command"].is_null() {
        return Err(Fault::Invalid);
    }
    match (edit.get("changes"), edit.get("documentChanges")) {
        (Some(entries), None) => {
            for (url, items) in entries.as_object().ok_or(Fault::Invalid)? {
                add(url, items, None)?
            }
        }
        (None, Some(entries)) => {
            for item in entries.as_array().ok_or(Fault::Invalid)? {
                // No resourceOperations were advertised. Reject the whole response if
                // any item is a create/delete/rename, even alongside valid text edits.
                if item.get("kind").is_some() {
                    return Err(Fault::Unsupported);
                }
                let doc = &item["textDocument"];
                let version = match &doc["version"] {
                    Value::Null => None,
                    v => Some(
                        v.as_u64()
                            .and_then(|n| u32::try_from(n).ok())
                            .ok_or(Fault::Stale)?,
                    ),
                };
                add(
                    doc["uri"].as_str().ok_or(Fault::Invalid)?,
                    &item["edits"],
                    version,
                )?;
            }
        }
        (None, None) if edit.as_object().is_some_and(|v| v.is_empty()) => (),
        _ => return Err(Fault::Invalid),
    }
    Ok(result)
}
fn patch(text: &str, edits: &[Value], encoding: Encoding) -> Result<String> {
    let lines = Lines::new(text)?;
    let mut changes = Vec::with_capacity(edits.len());
    for e in edits {
        if e.get("command").is_some()
            || e.get("annotationId").is_some()
            || e.get("snippet").is_some()
        {
            return Err(Fault::Unsupported);
        }
        let range: Range =
            serde_json::from_value(e["range"].clone()).map_err(|_| Fault::Invalid)?;
        let span = lines.span(text, range, encoding)?;
        let value = e["newText"].as_str().ok_or(Fault::Invalid)?;
        if value.contains('\0') {
            return Err(Fault::Invalid);
        }
        changes.push((span, value))
    }
    // Keep the LSP order of multiple insertions at the same position.
    changes.sort_by_key(|(r, _)| (r.start, r.end));
    let mut next = String::new();
    let mut at = 0;
    for (range, value) in changes {
        if at > range.start {
            return Err(Fault::Conflict);
        }
        next.push_str(&text[at..range.start]);
        next.push_str(value);
        at = range.end;
        if next.len() > disk::LIMIT as usize {
            return Err(Fault::Limit);
        }
    }
    next.push_str(&text[at..]);
    if next.len() > disk::LIMIT as usize {
        return Err(Fault::Limit);
    }
    Ok(next)
}
enum ActionReply {
    Selected(Value),
    Options(Value),
}
fn actions(rows: &Value, choice: Option<&str>) -> Result<ActionReply> {
    let mut items = vec![];
    let mut skipped = 0;
    if !rows.is_null() {
        for row in rows.as_array().ok_or(Fault::Invalid)? {
            if !row["command"].is_null()
                || !row["disabled"].is_null()
                || !row["edit"].is_object()
                || !row["title"].is_string()
                || items.len() >= 64
            {
                skipped += 1;
                continue;
            }
            let digest = disk::digest(&serde_json::to_vec(&row).map_err(|_| Fault::Invalid)?);
            if choice == Some(&digest) {
                return Ok(ActionReply::Selected(row["edit"].clone()));
            }
            items.push(json!({"title":clip(row["title"].as_str().unwrap_or(""),256),"id":digest}));
        }
    }
    if choice.is_some() {
        return Err(Fault::Stale);
    }
    Ok(ActionReply::Options(
        json!({"kind":"options","items":items,"skipped":skipped}),
    ))
}
impl Client {
    fn propose(
        &self,
        g: &Grant,
        review: &changes::Service,
        q: &Query,
        edit: &Value,
        start: SystemTime,
        related: Option<&super::rename::Related>,
    ) -> Result<Value> {
        let groups = groups(g, edit)?;
        if related.is_some_and(|r| {
            !groups.is_empty() && r.definitions.iter().any(|path| !groups.contains_key(path))
        }) {
            return Err(Fault::PartialRename);
        }
        let buffer = groups.len() == 1 && groups.contains_key(&q.path);
        let mut intents = Vec::new();
        let mut checked = vec![];
        let mut bytes = 0;
        for (path, group) in groups {
            let open = self.docs.get(&path);
            if group.version.is_some() && group.version != open.map(|d| d.serial) {
                return Err(Fault::Stale);
            }
            let file = g.boundary.file(&path)?;
            if file
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t > start)
            {
                return Err(Fault::Changed);
            }
            let (raw, disk) = disk::read(file, disk::LIMIT)?;
            let (text, format) = if let Some(open) = open {
                if open.doc.disk != disk {
                    return Err(Fault::Changed);
                }
                if !buffer
                    && (open.doc.dirty || codec::encode(&open.doc.text, open.doc.format)? != raw)
                {
                    return Err(Fault::Conflict);
                }
                if !related.is_some_and(|r| r.temporary.contains(&path)) {
                    checked.push(
                        json!({"path":path,"version":open.doc.document_version,"stamp":disk.stamp}),
                    );
                }
                (open.doc.text.clone(), open.doc.format)
            } else {
                codec::decode(&raw, None)?
            };
            let next = patch(&text, group.edits, self.encoding())?;
            bytes += text.len() + next.len();
            if bytes > disk::LIMIT as usize {
                return Err(Fault::Limit);
            }
            if next == text {
                continue;
            }
            if buffer {
                return Ok(
                    json!({"kind":"buffer","path":path,"disk":disk,"hunks":hunks(&text,&next)?}),
                );
            }
            intents.push(Intent {
                path,
                disk,
                format,
                text: next,
            })
        }
        if intents.is_empty() {
            return Ok(json!({"kind":"none"}));
        }
        let plan = review.offer(g, intents)?;
        Ok(json!({"kind":"review","plan":plan,"checked":checked}))
    }
    pub fn edits(&mut self, g: &Grant, review: &changes::Service, q: Query) -> Result<Value> {
        let start = SystemTime::now();
        if g.ticket != self.grant.ticket || !self.lease().capabilities.contains(&q.capability) {
            return Err(Fault::Forbidden);
        }
        let doc = self.current(&q.path, q.version)?;
        let url = doc.uri.clone();
        let enc = self.encoding();
        let range = Range {
            start: doc.lines.server(&doc.doc.text, &q.span.start, enc)?,
            end: doc.lines.server(&doc.doc.text, &q.span.end, enc)?,
        };
        doc.lines.span(&doc.doc.text, range, enc)?;
        let generation = self.lease().generation;
        let response =
            |value: Value| json!({"version":q.version,"generation":generation,"result":value});
        let params = json!({"uri":url});
        let edit = match q.capability {
            Capability::Formatting => {
                if !(1..=16).contains(&q.tab_size) {
                    return Err(Fault::Invalid);
                }
                let result=self.ask("textDocument/formatting",json!({"textDocument":params,"options":{"tabSize":q.tab_size,"insertSpaces":true}}))?;
                if result.is_null() {
                    Value::Null
                } else {
                    json!({"changes":{(url):result}})
                }
            }
            Capability::Rename => {
                let name = q.new_name.as_deref().ok_or(Fault::Invalid)?;
                if name.trim().is_empty() || name.len() > 256 || name.chars().any(char::is_control)
                {
                    return Err(Fault::Invalid);
                }
                return self.rename(&q.path, range.start, name, |client, edit, related| {
                    if edit.is_null() {
                        return Ok(response(json!({"kind":"none"})));
                    }
                    Ok(response(client.propose(
                        g,
                        review,
                        &q,
                        edit,
                        start,
                        Some(related),
                    )?))
                });
            }
            Capability::CodeAction => {
                let mut diagnostics = vec![];
                for d in doc.diagnostics.iter().flatten() {
                    if d.target.end.line < q.span.start.line
                        || d.target.start.line > q.span.end.line
                    {
                        continue;
                    }
                    let span = Range {
                        start: doc.lines.server(&doc.doc.text, &d.target.start, enc)?,
                        end: doc.lines.server(&doc.doc.text, &d.target.end, enc)?,
                    };
                    diagnostics.push(json!({"message":d.message,"severity":d.severity,"source":d.target.label,"range":span}));
                }
                let rows=self.ask("textDocument/codeAction",json!({"textDocument":params,"range":range,"context":{"diagnostics":diagnostics,"triggerKind":1}}))?;
                match actions(&rows, q.choice.as_deref())? {
                    ActionReply::Selected(edit) => edit,
                    ActionReply::Options(list) => return Ok(response(list)),
                }
            }
            _ => return Err(Fault::Invalid),
        };
        if edit.is_null() {
            return Ok(response(json!({"kind":"none"})));
        }
        Ok(response(self.propose(g, review, &q, &edit, start, None)?))
    }
}
