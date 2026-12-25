//! Approximate declarations, never used to rename, resolve references or write a file.
use eddie_core::{
    commands::{Fault, Result},
    documents::Position,
    languages::{Anchor, REGISTRY},
};
use regex::Regex;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    LazyLock,
};

fn rule(source: &str) -> Regex {
    Regex::new(source).expect("bundled declaration pattern")
}
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    rule(
        r"^\s*(?:(?:export|default|declare|pub(?:\([^)]*\))?|public|internal|private|protected|override|open|async|abstract|sealed|static|extern|local|final|unsafe|suspend|data|partial|inline|case)\s+)*(?:@?(?:class|struct|enum|protocol|extension|record|interface|implementation|trait|type|object|typealias|namespace|impl|function\*?|func|fun|def|defmodule|fn|mod|module|sub|message|service|union|query|mutation|var|let|const|val|macro_rules!))\s+(?:\([^)]*\)\s+)?(?:[\w$]+\.)*([\p{L}_$][\w$-]*)",
    )
});
static METHOD: LazyLock<Regex> = LazyLock::new(|| {
    rule(
        r"^\s*(?:[\w:<>*&?,\[\]]+\s+)+[*&]?([\p{L}_$][\w$]*)\s*\([^;]*\)\s*(?:const\s*)?(?:\{|=>|throws|$)",
    )
});
static SPECIAL: LazyLock<Regex> = LazyLock::new(|| {
    rule(
        r"^\s*(?:[+-]\s*\([^)]*\)\s*([\w:]+)|([\w.-]+)\s*(?:<- +function|\(\)\s*\{|::)|\((?:defn|def|ns) +([\w.-]+)|(?i:(?:function|project|macro)\s*\(\s*([\w.-]+)))",
    )
});
static MD: LazyLock<Regex> = LazyLock::new(|| rule(r"^\s*#{1,6}\s+(.+?)\s*#*\s*$"));
static CSS: LazyLock<Regex> = LazyLock::new(|| rule(r"^\s*([#.:\w@][^{};]+)\s*\{"));
static TAG: LazyLock<Regex> = LazyLock::new(|| rule(r"^\s*<([\w.-]+(?:\:[\w.-]+)?)\b"));
static JSON: LazyLock<Regex> = LazyLock::new(|| rule(r#""((?:[^"\\]|\\.)+)"\s*:"#));
static KEY: LazyLock<Regex> = LazyLock::new(|| {
    rule(
        r#"^\s*(?:\[+([^\]]+)\]+|(?:- +)?["']?([\w./ -]+?)["']?\s*[:=]|(?:resource|variable|module|output|data|provider)\s+"([^"]+)")"#,
    )
});
static SQL: LazyLock<Regex> = LazyLock::new(|| {
    rule(
        r#"(?i)^\s*(?:create|alter)(?:\s+or\s+replace)?\s+(?:table|view|procedure|function|index|database|schema)(?:\s+if\s+not\s+exists)?\s+["`\[]?([\w.]+)"#,
    )
});
static DOCKER: LazyLock<Regex> = LazyLock::new(|| rule(r"(?i)^\s*FROM\s+(\S+(?:\s+AS\s+\S+)?)"));
fn patterns(id: &str) -> Vec<&'static Regex> {
    match id {
        "markdown" => vec![&MD],
        "json" => vec![&JSON],
        "toml" | "yaml" | "ini" | "makefile" | "terraform" => vec![&KEY],
        "css" => vec![&CSS],
        "xml" => vec![&TAG],
        "html" | "vue" | "svelte" => vec![&TAG, &CODE, &CSS],
        "sql" => vec![&SQL],
        "dockerfile" => vec![&DOCKER],
        "plaintext" => vec![],
        "c" | "cpp" | "objectivec" | "java" | "groovy" | "csharp" | "dart" => {
            vec![&CODE, &METHOD, &SPECIAL]
        }
        _ => vec![&CODE, &SPECIAL],
    }
}
pub fn detect(path: &str, first: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next()?.to_lowercase();
    let suffix = name.rsplit_once('.').map(|(_, s)| s);
    for pack in &REGISTRY.packs {
        if pack.filenames.contains(&name)
            || (pack.id == "dockerfile" && name.starts_with("dockerfile."))
        {
            return Some(&pack.id);
        }
    }
    for pack in &REGISTRY.packs {
        if pack
            .extensions
            .iter()
            .any(|ext| Some(ext.as_str()) == suffix)
        {
            return Some(&pack.id);
        }
    }
    if first.starts_with("#!") {
        for (key, id) in [
            ("python", "python"),
            ("ruby", "ruby"),
            ("node", "javascript"),
            ("deno", "javascript"),
            ("bun", "javascript"),
            ("sh", "shellscript"),
            ("perl", "perl"),
        ] {
            if first.contains(key) {
                return Some(id);
            }
        }
    }
    None
}
#[derive(Default)]
pub struct Entries {
    pub rows: Vec<Anchor>,
    pub truncated: bool,
}
pub fn index(path: &str, id: &str, text: &str, cancel: &AtomicBool) -> Result<Entries> {
    let patterns = patterns(id);
    let mut result = Entries::default();
    if patterns.is_empty() {
        return Ok(result);
    }
    let normalized;
    let text = if text.contains('\r') {
        normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        &normalized
    } else {
        text
    };
    let mut fence = None;
    let max = 512.min(256 * 1024 / (path.len() + 256));
    for (line, raw) in text.lines().enumerate() {
        if line % 64 == 0 && cancel.load(Ordering::Acquire) {
            return Err(Fault::Cancelled);
        }
        if raw.len() > 16384 {
            result.truncated = true;
            continue;
        }
        let row = raw.trim_end();
        if id == "markdown" {
            if let Some(delim) = ["```", "~~~"]
                .into_iter()
                .find(|d| row.trim_start().starts_with(*d))
            {
                if fence == Some(delim) {
                    fence = None
                } else if fence.is_none() {
                    fence = Some(delim)
                }
                continue;
            }
            if fence.is_some() {
                continue;
            }
        }
        if row.is_empty() || row.trim_start().starts_with("return ") {
            continue;
        }
        for pattern in &patterns {
            let mut matched = false;
            for captures in pattern.captures_iter(row) {
                let Some(m) = captures.iter().skip(1).flatten().next() else {
                    continue;
                };
                let value = m.as_str().trim_end();
                if value.len() > 240 || value.is_empty() {
                    result.truncated = true;
                    continue;
                }
                if result.rows.len() >= max {
                    result.truncated = true;
                    return Ok(result);
                }
                let utf16 = row[..m.start()].encode_utf16().count() as u32;
                let start = Position {
                    line: line as u32,
                    utf16,
                };
                let end = Position {
                    line: line as u32,
                    utf16: utf16 + value.encode_utf16().count() as u32,
                };
                result.rows.push(Anchor {
                    path: path.into(),
                    label: value.into(),
                    start,
                    end,
                });
                matched = true;
            }
            if matched {
                break;
            }
        }
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ls1_each_sample_has_a_local_outline_except_plain_text() {
        let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/languages/samples.json"
        ))
        .unwrap();
        for row in rows {
            let id = row["language"].as_str().unwrap();
            let path = row["path"].as_str().unwrap();
            let text = row["text"].as_str().unwrap();
            assert_eq!(
                detect(path, text.lines().next().unwrap()).unwrap_or("plaintext"),
                id
            );
            let entries = index(path, id, text, &AtomicBool::new(false)).unwrap();
            assert_eq!(entries.rows.is_empty(), id == "plaintext", "{id}");
            if id == "go" {
                assert_eq!(entries.rows[2].label, "Count")
            }
        }
    }
    #[test]
    fn ls4_structural_offsets_are_utf16_and_fences_do_not_leak() {
        let cancel = AtomicBool::new(false);
        let entries = index("x", "json", "{\"🍎\":0,\"项\":2}\r\"b\":3", &cancel).unwrap();
        assert_eq!(
            (entries.rows[1].start.utf16, entries.rows[2].start.line),
            (9, 1)
        );
        let lines = index(
            "x",
            "markdown",
            "# one\n```sh\n# ignored\n```\n# two",
            &cancel,
        )
        .unwrap();
        assert_eq!(lines.rows.len(), 2);
        cancel.store(true, Ordering::Release);
        assert!(matches!(
            index("x", "go", "type Foo struct{}", &cancel),
            Err(Fault::Cancelled)
        ));
    }
}
