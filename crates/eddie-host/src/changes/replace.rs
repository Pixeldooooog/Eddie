use super::transaction::allowed;
use crate::{
    documents::{codec, disk},
    lifecycle::Grant,
    search::{Mode, Query},
    sensitivity::SENSITIVE,
};
use eddie_core::{
    changes::Intent,
    commands::{Fault, Result},
    files::Hit,
};
use regex::Regex;
use std::collections::BTreeMap;

/// Repeat the search with the same engine and compare every displayed match.
/// Only complete disk hits can enter an edit, never a possibly newer buffer.
pub(super) fn matches(
    g: &Grant,
    q: &Query,
    hits: Vec<Hit>,
    replacement: &str,
) -> Result<(Vec<Intent>, Vec<String>)> {
    if q.mode != Mode::Text
        || hits.is_empty()
        || hits.len() > q.limit
        || !q.buffers.is_empty()
        || replacement.len() > 16 * 1024
        || replacement.contains('\0')
    {
        return Err(Fault::Invalid);
    }
    let re = q.compile()?;
    let mut files = BTreeMap::<String, Vec<Hit>>::new();
    for hit in hits {
        if !q.path.is_empty()
            && !hit
                .path
                .strip_prefix(&q.path)
                .is_some_and(|s| s.starts_with('/'))
        {
            return Err(Fault::InvalidPath);
        }
        files.entry(hit.path.clone()).or_default().push(hit);
    }
    if files.len() > 200 {
        return Err(Fault::Limit);
    }
    let mut intents = Vec::new();
    let mut skipped = Vec::new();
    let mut total = 0;
    for (path, hits) in files {
        g.check()?;
        if allowed(&path).is_err() || hits.iter().any(|hit| hit.source != "disk") {
            skipped.push(path);
            continue;
        }
        let (raw, disk) = disk::read(g.boundary.file(&path)?, disk::LIMIT)?;
        let (original, format) = codec::decode(&raw, None)?;
        if SENSITIVE.is_match(&original) {
            skipped.push(path);
            continue;
        }
        let text = edited(&re, &original, &hits, replacement, q.pattern)?;
        if text == original || SENSITIVE.is_match(&text) {
            skipped.push(path);
            continue;
        }
        total += original.len() + text.len();
        if total > disk::LIMIT as usize {
            return Err(Fault::Limit);
        }
        intents.push(Intent {
            path,
            disk,
            format,
            text,
        });
    }
    Ok((intents, skipped))
}
fn edited(
    re: &Regex,
    original: &str,
    hits: &[Hit],
    replacement: &str,
    pattern: bool,
) -> Result<String> {
    let mut buffer = String::new();
    let mut expected = hits.iter();
    let mut start = 0;
    let references = replacement.matches('$').count();
    let mut offset = 0;
    for (line, part) in original.split_inclusive('\n').enumerate() {
        let row = part
            .strip_suffix("\r\n")
            .or_else(|| part.strip_suffix('\n'))
            .unwrap_or(part);
        if row.len() <= 1024 * 1024 {
            let (mut last, mut col) = (0, 0);
            for caps in re.captures_iter(row) {
                let m = caps.get(0).ok_or(Fault::Invalid)?;
                if m.is_empty() {
                    continue;
                }
                let hit = expected.next().ok_or(Fault::Conflict)?;
                col += row[last..m.start()].encode_utf16().count();
                let end = col + m.as_str().encode_utf16().count();
                let from = row.floor_char_boundary(m.start().saturating_sub(72));
                let to = row.floor_char_boundary((m.start() + 180).min(row.len()));
                if (hit.line, hit.column, hit.end) != (line, col, end) || hit.text != row[from..to]
                {
                    return Err(Fault::Conflict);
                }
                let next = offset + m.start();
                buffer.push_str(&original[start..next]);
                start = offset + m.end();
                let max = if pattern { references * m.len() } else { 0 };
                if buffer.len() + replacement.len() + max > disk::LIMIT as usize {
                    return Err(Fault::Limit);
                }
                if pattern {
                    caps.expand(replacement, &mut buffer)
                } else {
                    buffer.push_str(replacement)
                }
                col = end;
                last = m.end();
            }
        }
        offset += part.len();
    }
    if expected.next().is_some() {
        return Err(Fault::Conflict);
    }
    buffer.push_str(&original[start..]);
    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rv3_validate_visible_matches_keep_literal_dollars_and_non_bmp_columns() {
        let term = Regex::new("a").unwrap();
        let original = "🍎aa\r\n";
        let hits = (2..4)
            .map(|column| Hit {
                path: "f".into(),
                line: 0,
                column,
                end: column + 1,
                text: "🍎aa".into(),
                source: "disk".into(),
            })
            .collect::<Vec<_>>();
        assert_eq!(
            edited(&term, original, &hits, "$1", false).unwrap(),
            "🍎$1$1\r\n"
        );
        assert_eq!(edited(&term, original, &hits, "", false).unwrap(), "🍎\r\n");
        assert_eq!(
            edited(&term, "🌲aa\r\n", &hits, "ignored", true),
            Err(Fault::Conflict)
        );
        assert_eq!(
            edited(&term, original, &hits[0..1], "ignored", true),
            Err(Fault::Conflict)
        );
    }
}
