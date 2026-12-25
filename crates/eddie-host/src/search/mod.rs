mod service;
use crate::{
    atomic,
    boundary::child,
    files::{
        directory::{excluded, join},
        entries,
        ignore::Rules,
    },
    lifecycle::Grant,
};
use eddie_core::{
    commands::{Fault, Result},
    files::{Hit, Kind, Visibility},
    trust::relative,
};
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
pub use service::Searches;
use std::{
    collections::HashMap,
    fs::File,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Files,
    Text,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Query {
    pub id: String,
    pub term: String,
    pub mode: Mode,
    pub pattern: bool,
    pub case_sensitive: bool,
    pub visibility: Visibility,
    pub path: String,
    pub limit: usize,
    pub buffers: HashMap<String, String>,
}
#[derive(Default)]
pub struct Summary {
    pub scanned: usize,
    pub skipped: usize,
    pub truncated: bool,
    pub names: Vec<String>,
}
impl Query {
    pub fn compile(&self) -> Result<Regex> {
        relative(&self.path, true)?;
        if self.id.is_empty()
            || self.id.len() > 96
            || self.term.len() > 2048
            || self.limit == 0
            || self.limit > 10000
            || self.buffers.len() > 128
            || self.buffers.values().map(String::len).sum::<usize>() > 16 * 1024 * 1024
        {
            return Err(Fault::Limit);
        }
        for key in self.buffers.keys() {
            relative(key, false)?;
        }
        if self.term.is_empty() && self.mode == Mode::Text {
            return Err(Fault::Invalid);
        }
        let pattern = if self.pattern {
            self.term.clone()
        } else {
            regex::escape(&self.term)
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive)
            .size_limit(4 * 1024 * 1024)
            .dfa_size_limit(1024 * 1024)
            .build()
            .map_err(|_| Fault::Invalid)
    }
}

pub fn scan(
    grant: &Grant,
    q: &Query,
    cancel: &AtomicBool,
    emit: impl FnMut(Hit) -> Result<()>,
) -> Result<Summary> {
    search(grant, q, cancel, None, emit)
}

fn search(
    grant: &Grant,
    q: &Query,
    cancel: &AtomicBool,
    index: Option<&[String]>,
    emit: impl FnMut(Hit) -> Result<()>,
) -> Result<Summary> {
    let mut engine = Scan {
        query: q,
        pattern: q.compile()?,
        grant,
        cancel,
        emit,
        count: 0,
        stats: Summary::default(),
        index_bytes: 0,
        deferred: Default::default(),
    };
    grant.check()?;
    let result = engine.run(index);
    engine.check()?;
    if let Err(e) = result {
        if !engine.stats.truncated {
            return Err(e);
        }
    }
    Ok(engine.stats)
}

struct Scan<'a, F> {
    query: &'a Query,
    pattern: Regex,
    grant: &'a Grant,
    cancel: &'a AtomicBool,
    emit: F,
    count: usize,
    stats: Summary,
    index_bytes: usize,
    deferred: std::collections::VecDeque<(String, usize)>,
}
impl<F: FnMut(Hit) -> Result<()>> Scan<'_, F> {
    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Acquire) || self.grant.cancelled() {
            return Err(Fault::Cancelled);
        }
        Ok(())
    }
    fn run(&mut self, index: Option<&[String]>) -> Result<()> {
        if let Some(single) = self.grant.boundary.single() {
            if !self.query.path.is_empty() {
                return Err(Fault::InvalidPath);
            }
            let (dir, leaf) = self.grant.boundary.parent(single)?;
            return self.file(&dir, leaf, single);
        }
        if let Some(names) = index.filter(|_| self.query.mode == Mode::Files) {
            for path in names {
                self.check()?;
                self.stats.scanned += 1;
                self.name(path)?;
            }
            return Ok(());
        }
        let directory = self.grant.boundary.dir(&self.query.path)?;
        let rules = Rules::load(&self.grant.boundary, &self.query.path)?;
        self.visit(&directory, &self.query.path, &rules, 0)?;
        while let Some((path, depth)) = self.deferred.pop_front() {
            self.check()?;
            let Ok(directory) = self.grant.boundary.dir(&path) else {
                self.stats.skipped += 1;
                continue;
            };
            let Ok(rules) = Rules::load(&self.grant.boundary, &path) else {
                self.stats.skipped += 1;
                continue;
            };
            self.visit(&directory, &path, &rules, depth)?;
        }
        Ok(())
    }
    fn visit(&mut self, dir: &File, dirpath: &str, rules: &Rules, depth: usize) -> Result<()> {
        self.check()?;
        self.grant.boundary.contains(dir)?;
        let skipped = entries::each(dir, |name, _, kind| {
            self.check()?;
            let directory = kind == Kind::Directory;
            let filters = self.query.visibility;
            if name == ".git"
                || (!filters.hidden && name.starts_with('.'))
                || (!filters.excluded && excluded(name))
            {
                return Ok(());
            }
            let path = join(dirpath, name);
            if !filters.ignored && rules.ignored(&path, directory) {
                return Ok(());
            }
            if path.len() > 4096 || depth >= 128 {
                self.stats.skipped += 1;
                return Ok(());
            }
            match kind {
                // Return shallow name matches promptly without keeping every subdirectory open.
                Kind::Directory
                    if self.query.mode == Mode::Files
                        && depth == 2
                        && self.deferred.len() < 2048 =>
                {
                    self.deferred.push_back((path, depth + 1));
                }
                Kind::Directory => {
                    let nested = child(dir, name, true).and_then(|next| {
                        self.grant.boundary.contains(&next)?;
                        // Reuse the ancestor matcher unless the child contributes its own rules.
                        let extra = match child(&next, ".gitignore", false) {
                            Ok(_) => Some(Rules::load(&self.grant.boundary, &path)?),
                            Err(Fault::Missing) => None,
                            Err(e) => return Err(e),
                        };
                        self.visit(&next, &path, extra.as_ref().unwrap_or(rules), depth + 1)
                    });
                    match nested {
                        Err(Fault::Denied | Fault::Missing | Fault::InvalidPath) => {
                            self.stats.skipped += 1
                        }
                        other => other?,
                    }
                }
                Kind::File => self.file(dir, name, &path)?,
                _ => self.stats.skipped += 1,
            }
            Ok(())
        })?;
        self.stats.skipped += skipped as usize;
        Ok(())
    }
    fn file(&mut self, dir: &File, name: &str, path: &str) -> Result<()> {
        self.stats.scanned += 1;
        if self.stats.scanned > 500_000 {
            self.stats.truncated = true;
            return Err(Fault::Limit);
        }
        if self.query.mode == Mode::Files {
            self.index_bytes += path.len() + 24;
            if self.index_bytes <= 24 * 1024 * 1024 {
                self.stats.names.push(path.into())
            }
            return self.name(path);
        }
        if let Some(body) = self.query.buffers.get(path) {
            return self.text(body, path, "buffer");
        }
        self.grant.boundary.contains(dir)?;
        let raw = match atomic::read(dir, name, 16 * 1024 * 1024) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.stats.skipped += 1;
                return Ok(());
            }
        };
        let Ok(body) = std::str::from_utf8(&raw) else {
            self.stats.skipped += 1;
            return Ok(());
        };
        if body.contains('\0') {
            self.stats.skipped += 1;
            return Ok(());
        }
        self.text(body.trim_start_matches('\u{feff}'), path, "disk")
    }
    fn name(&mut self, path: &str) -> Result<()> {
        if self.pattern.is_match(path) {
            if self.count >= self.query.limit {
                self.stats.truncated = true;
                return Ok(());
            }
            self.hit(Hit {
                path: path.to_owned(),
                line: 0,
                column: 0,
                end: 0,
                text: String::new(),
                source: "file".into(),
            })?;
        }
        Ok(())
    }
    fn hit(&mut self, hit: Hit) -> Result<()> {
        self.check()?;
        if self.count >= self.query.limit {
            self.stats.truncated = true;
            return Err(Fault::Limit);
        }
        self.count += 1;
        (self.emit)(hit)
    }
    fn text(&mut self, body: &str, path: &str, source: &str) -> Result<()> {
        let pattern = self.pattern.clone();
        for (line, row) in body.lines().enumerate() {
            if line % 128 == 0 {
                self.check()?
            }
            if row.len() > 1024 * 1024 {
                self.stats.skipped += 1;
                continue;
            }
            let (mut last, mut position) = (0, 0);
            for m in pattern.find_iter(row) {
                if m.is_empty() {
                    continue;
                }
                position += row[last..m.start()].encode_utf16().count();
                let column = position;
                position += m.as_str().encode_utf16().count();
                last = m.end();
                let start = row.floor_char_boundary(m.start().saturating_sub(72));
                let end = row.floor_char_boundary((m.start() + 180).min(row.len()));
                self.hit(Hit {
                    path: path.to_owned(),
                    line,
                    column,
                    end: position,
                    text: row[start..end].to_owned(),
                    source: source.into(),
                })?;
            }
        }
        Ok(())
    }
}
