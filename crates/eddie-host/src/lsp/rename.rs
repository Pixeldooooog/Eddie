//! Some servers use an unspecified disk version for unopened targets or only edit
//! open documents. Enrol related files with a real serial for the duration of rename.
use super::{client::Client, uri};
use crate::{
    documents::{codec, disk},
    sensitivity::SENSITIVE,
};
use eddie_core::{
    commands::{Fault, Result},
    languages::{Capability, Document},
    positions::{Point, Range},
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) struct Related {
    pub temporary: Vec<String>,
    pub definitions: BTreeSet<String>,
    declaration: Vec<(String, Range)>,
}
fn rows(value: &Value) -> &[Value] {
    match value {
        Value::Null => &[],
        Value::Array(v) => v,
        _ => std::slice::from_ref(value),
    }
}
impl Client {
    fn related(
        &mut self,
        url: &str,
        pos: Point,
        language: &str,
        files: &mut Related,
    ) -> Result<()> {
        let mut targets = BTreeSet::new();
        let mut params = json!({"textDocument":{"uri":url},"position":pos});
        for (cap, method) in [
            (Capability::Definition, "textDocument/definition"),
            (Capability::References, "textDocument/references"),
        ] {
            if !self.lease().capabilities.contains(&cap) {
                continue;
            }
            if cap == Capability::References {
                params["context"] = json!({"includeDeclaration":true})
            }
            let reply = self.ask(method, params.clone())?;
            if rows(&reply).len() > 10000 {
                return Err(Fault::Limit);
            }
            for row in rows(&reply) {
                let Some(raw) = row
                    .get("uri")
                    .or_else(|| row.get("targetUri"))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                let path = uri::resolve(&self.grant, raw)?;
                if cap == Capability::Definition {
                    files.definitions.insert(path.clone());
                    if let Ok(range) = serde_json::from_value(
                        row.get("targetSelectionRange")
                            .unwrap_or(&row["range"])
                            .clone(),
                    ) {
                        files.declaration.push((path.clone(), range));
                    }
                }
                if !self.docs.contains_key(&path) {
                    targets.insert(path);
                }
                if targets.len() > 32 {
                    return Err(Fault::Limit);
                }
            }
        }
        let mut remaining = 8 * 1024 * 1024;
        for path in targets {
            if SENSITIVE.is_match(&path) {
                return Err(Fault::Denied);
            }
            let (bytes, disk) = disk::read(self.grant.boundary.file(&path)?, remaining)?;
            remaining -= bytes.len() as u64;
            let (text, format) = codec::decode(&bytes, None)?;
            if SENSITIVE.is_match(&text) {
                return Err(Fault::Denied);
            }
            let doc = Document {
                path: path.clone(),
                language: language.into(),
                document_version: 0,
                text,
                disk,
                format,
                dirty: false,
            };
            files.temporary.push(path);
            self.sync(doc, false)?;
        }
        Ok(())
    }
    // With no background index clangd can return only the translation unit's
    // edits. Ask it for the declaration's edits too, with exact identity checks.
    fn include_declaration(
        &mut self,
        files: &Related,
        path: &str,
        pos: Point,
        name: &str,
        edit: &mut Value,
    ) -> Result<()> {
        let [(key, range)] = files.declaration.as_slice() else {
            return Ok(());
        };
        if key == path || edit.is_null() {
            return Ok(());
        }
        let Some(changes) = edit.get_mut("changes").and_then(Value::as_object_mut) else {
            return Ok(());
        };
        let origin = &self.docs[path];
        let Some(target) = self.docs.get(key) else {
            return Err(Fault::Stale);
        };
        if changes.contains_key(&target.uri) {
            return Ok(());
        }
        let enc = self.encoding();
        let text = &target.doc.text;
        let original = &text[target.lines.span(text, *range, enc)?];
        let source = &origin.doc.text;
        let offset = origin.lines.offset(source, pos, enc)?;
        let matches = changes
            .get(&origin.uri)
            .and_then(Value::as_array)
            .is_some_and(|items| {
                items.iter().any(|item| {
                    let Ok(r) = serde_json::from_value(item["range"].clone()) else {
                        return false;
                    };
                    let Ok(span) = origin.lines.span(source, r, enc) else {
                        return false;
                    };
                    span.start <= offset
                        && offset <= span.end
                        && &source[span] == original
                        && item["newText"] == name
                })
            });
        if !matches || original.is_empty() {
            return Err(Fault::PartialRename);
        }
        let url = target.uri.clone();
        let mut reply = self.ask(
            "textDocument/rename",
            json!({"textDocument":{"uri":url},"position":range.start,"newName":name}),
        )?;
        if reply.get("documentChanges").is_some() || reply.get("command").is_some() {
            return Err(Fault::Unsupported);
        }
        let updates = reply["changes"]
            .as_object_mut()
            .ok_or(Fault::PartialRename)?;
        let items = updates.remove(&url).ok_or(Fault::PartialRename)?;
        if !items.as_array().is_some_and(|edits| {
            edits
                .iter()
                .any(|e| e["range"] == json!(range) && e["newText"] == name)
        }) {
            return Err(Fault::PartialRename);
        }
        for (key, value) in updates.iter() {
            if changes.get(key).is_some_and(|old| old != value) {
                return Err(Fault::Conflict);
            }
            changes.insert(key.clone(), value.clone());
        }
        changes.insert(url, items);
        Ok(())
    }
    pub(super) fn rename<T>(
        &mut self,
        path: &str,
        pos: Point,
        name: &str,
        apply: impl FnOnce(&Self, &Value, &Related) -> Result<T>,
    ) -> Result<T> {
        let open = self.docs.get(path).ok_or(Fault::Stale)?;
        let url = open.uri.clone();
        let language = open.doc.language.clone();
        let mut files = Related {
            temporary: vec![],
            definitions: BTreeSet::new(),
            declaration: vec![],
        };
        let result = (|| {
            if matches!(self.lease().server.as_str(), "gopls" | "clangd") {
                self.related(&url, pos, &language, &mut files)?
            }
            let mut edit = self.ask(
                "textDocument/rename",
                json!({"textDocument":{"uri":url},"position":pos,"newName":name}),
            )?;
            if self.lease().server == "clangd" {
                self.include_declaration(&files, path, pos, name, &mut edit)?;
            }
            apply(self, &edit, &files)
        })();
        for path in files.temporary {
            self.close(&path, 0)?
        }
        result
    }
}
