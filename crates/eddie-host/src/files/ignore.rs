use crate::{
    atomic,
    boundary::{child, Boundary},
};
use eddie_core::commands::{Fault, Result};
use regex::{RegexSet, RegexSetBuilder};

#[derive(Default)]
pub struct Rules {
    matcher: Option<RegexSet>,
    negative: Vec<bool>,
}

impl Rules {
    pub fn load(root: &Boundary, path: &str) -> Result<Self> {
        let mut dir = root.dir("")?;
        let mut prefix = String::new();
        let mut patterns = Vec::new();
        let mut negative = Vec::new();
        let mut parts = path.split('/').filter(|s| !s.is_empty());
        loop {
            match atomic::read(&dir, ".gitignore", 256 * 1024) {
                Ok(bytes) => {
                    for line in String::from_utf8_lossy(&bytes).lines() {
                        let text = line.trim_end();
                        if text.is_empty() || text.starts_with('#') {
                            continue;
                        }
                        let (pattern, inverse) = if let Some(rest) = text.strip_prefix('!') {
                            (rest, true)
                        } else {
                            (text, false)
                        };
                        if patterns.len() >= 2048 || pattern.len() > 2048 {
                            return Err(Fault::Limit);
                        }
                        patterns.push(glob(pattern, &prefix));
                        negative.push(inverse);
                    }
                }
                Err(Fault::Missing) => {}
                Err(e) => return Err(e),
            }
            let Some(part) = parts.next() else { break };
            dir = child(&dir, part, true)?;
            prefix.push_str(part);
            prefix.push('/');
        }
        if patterns.is_empty() {
            return Ok(Self::default());
        }
        let set = RegexSetBuilder::new(patterns)
            .size_limit(4 * 1024 * 1024)
            .dfa_size_limit(512 * 1024)
            .build()
            .map_err(|_| Fault::Limit)?;
        Ok(Self {
            matcher: Some(set),
            negative,
        })
    }
    pub fn ignored(&self, path: &str, directory: bool) -> bool {
        let Some(set) = &self.matcher else {
            return false;
        };
        let mut key = path.to_string();
        if directory {
            key.push('/')
        }
        set.matches(&key)
            .into_iter()
            .next_back()
            .is_some_and(|i| !self.negative[i])
    }
}

// A bounded subset of gitignore. Patterns are data and never delegated to a shell.
fn glob(pattern: &str, prefix: &str) -> String {
    let directory = pattern.ends_with('/');
    let base = pattern.trim_end_matches('/');
    let mut out = format!("^{}", regex::escape(prefix));
    if !base.contains('/') {
        out.push_str("(?:.*/)?")
    }
    let mut chars = base.trim_start_matches('/').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    chars.next();
                    out.push_str("(?:.*/)?")
                } else {
                    out.push_str(".*")
                }
            }
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            '\\' => out.push_str(&regex::escape(&chars.next().unwrap_or('\\').to_string())),
            _ => out.push_str(&regex::escape(&c.to_string())),
        }
    }
    out.push_str(if directory { "/" } else { "(?:/|$)" });
    out
}
