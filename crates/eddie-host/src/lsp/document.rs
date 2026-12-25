use super::peer::diagnostics_current;
use eddie_core::{
    commands::Result,
    languages::{Anchor, Diagnostic, Document, Encoding},
    positions::{Lines, Range},
};
use serde_json::{json, Value};

pub struct Open {
    pub doc: Document,
    pub uri: String,
    pub lines: Lines,
    pub serial: u32,
    pub diagnostics: Option<Vec<Diagnostic>>,
    pub unversioned: bool,
}
impl Open {
    pub fn new(doc: Document, uri: String, serial: u32) -> Result<Self> {
        let lines = Lines::new(&doc.text)?;
        Ok(Self {
            doc,
            uri,
            lines,
            serial,
            diagnostics: None,
            unversioned: false,
        })
    }
    pub fn change(&self, next: &str, encoding: Encoding) -> Result<Value> {
        let old = &self.doc.text;
        let mut a = old
            .bytes()
            .zip(next.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        a = old.floor_char_boundary(a);
        if a > 0
            && old.as_bytes()[a - 1] == b'\r'
            && (old.as_bytes().get(a) == Some(&b'\n') || next.as_bytes().get(a) == Some(&b'\n'))
        {
            a -= 1
        }
        let mut suffix = old[a..]
            .bytes()
            .rev()
            .zip(next[a..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while suffix > 0
            && (!old.is_char_boundary(old.len() - suffix)
                || !next.is_char_boundary(next.len() - suffix))
        {
            suffix -= 1
        }
        let split_crlf = |s: &str| {
            suffix > 0
                && s.as_bytes().get(s.len() - suffix) == Some(&b'\n')
                && s[..s.len() - suffix].ends_with('\r')
        };
        if split_crlf(old) || split_crlf(next) {
            suffix -= 1
        }
        let range = Range {
            start: self.lines.point(old, a, encoding)?,
            end: self.lines.point(old, old.len() - suffix, encoding)?,
        };
        Ok(json!({"range":range,"text":next[a..next.len()-suffix]}))
    }
    pub fn publish(&mut self, body: &Value, encoding: Encoding) {
        if !diagnostics_current(body, self.serial) {
            if body["version"].is_null() {
                self.unversioned = true
            }
            return;
        }
        self.accept(&body["diagnostics"], encoding)
    }
    pub fn accept(&mut self, array: &Value, encoding: Encoding) {
        let Some(items) = array.as_array() else {
            return;
        };
        let map = |row: &Value| -> Option<Diagnostic> {
            let range: Range = serde_json::from_value(row["range"].clone()).ok()?;
            let text = &self.doc.text;
            self.lines.span(text, range, encoding).ok()?;
            let message = clip(row["message"].as_str()?, 2048);
            let label = clip(row["source"].as_str().unwrap_or("LSP"), 64);
            Some(Diagnostic {
                document_version: self.doc.document_version,
                target: Anchor {
                    path: self.doc.path.clone(),
                    label,
                    start: self.lines.editor(text, range.start, encoding).ok()?,
                    end: self.lines.editor(text, range.end, encoding).ok()?,
                },
                severity: row["severity"].as_u64().unwrap_or(1).clamp(1, 4) as u8,
                message,
            })
        };
        self.diagnostics = Some(items.iter().take(128).filter_map(map).collect());
        self.unversioned = false;
    }
}
pub fn clip(s: &str, max: usize) -> String {
    s[..s.floor_char_boundary(s.len().min(max))]
        .chars()
        .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t'))
        .collect()
}
