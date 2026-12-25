mod declarations;
use crate::{documents::disk, lifecycle::Grant, lock, search};
use declarations::{detect, index, Entries};
use eddie_core::{
    commands::{Fault, Result},
    files::Visibility,
    languages::{pack, Anchor},
    trust::relative,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Buffer {
    path: String,
    language: String,
    text: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub project: bool,
    term: String,
    buffers: Vec<Buffer>,
}
#[derive(Default, Serialize)]
pub struct Outline {
    rows: Vec<Anchor>,
    truncated: bool,
    skipped: usize,
}
struct File {
    token: String,
    path: String,
    stamp: String,
    entries: Arc<Entries>,
    weight: usize,
}
#[derive(Default)]
struct Cache {
    files: VecDeque<File>,
    jobs: HashMap<String, Arc<AtomicBool>>,
}
#[derive(Default)]
pub struct Symbols(Mutex<Cache>);
impl Symbols {
    pub fn release(&self, token: &str) -> Result<()> {
        let mut cache = lock(&self.0)?;
        if let Some(job) = cache.jobs.remove(token) {
            job.store(true, Ordering::Release)
        }
        cache.files.retain(|f| f.token != token);
        Ok(())
    }
    pub fn outline(&self, g: &Grant, q: Query) -> Result<Outline> {
        g.check()?;
        if q.term.len() > 256
            || (!q.project && q.buffers.len() != 1)
            || q.buffers.len() > 128
            || q.buffers.iter().map(|b| b.text.len()).sum::<usize>() > 16 * 1024 * 1024
        {
            return Err(Fault::Limit);
        }
        let token = &g.ticket.token;
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut cache = lock(&self.0)?;
            if cache.jobs.len() >= 4 && !cache.jobs.contains_key(token) {
                return Err(Fault::Busy);
            }
            if let Some(old) = cache.jobs.insert(token.clone(), cancel.clone()) {
                old.store(true, Ordering::Release)
            }
        }
        let answer = self.collect(g, q, &cancel);
        let mut cache = lock(&self.0)?;
        if cache
            .jobs
            .get(token)
            .is_some_and(|j| Arc::ptr_eq(j, &cancel))
        {
            cache.jobs.remove(token);
        }
        if cancel.load(Ordering::Acquire) {
            return Err(Fault::Cancelled);
        }
        g.check()?;
        answer
    }
    fn collect(&self, g: &Grant, q: Query, cancel: &AtomicBool) -> Result<Outline> {
        let mut outline = Outline::default();
        let term = q.term.to_lowercase();
        let mut seen = std::collections::HashSet::new();
        let mut size = 0;
        for buffer in q.buffers {
            relative(&buffer.path, false)?;
            pack(&buffer.language)?;
            g.boundary.file(&buffer.path)?;
            if !seen.insert(buffer.path.clone()) {
                return Err(Fault::Invalid);
            }
            let rows = index(&buffer.path, &buffer.language, &buffer.text, cancel)?;
            if !outline.take(&rows, &term, &mut size) {
                return Ok(outline);
            }
        }
        if !q.project {
            return Ok(outline);
        }
        let started = Instant::now();
        let query = search::Query {
            id: "symbols".into(),
            term: String::new(),
            mode: search::Mode::Files,
            pattern: false,
            case_sensitive: true,
            visibility: Visibility::default(),
            path: String::new(),
            limit: 10000,
            buffers: HashMap::new(),
        };
        let mut bytes = 0;
        let mut stopped = false;
        let stats = search::scan(g, &query, cancel, |hit| {
            if seen.contains(&hit.path) {
                return Ok(());
            }
            if bytes > 32 * 1024 * 1024 || started.elapsed() > Duration::from_secs(6) {
                stopped = true;
                return Err(Fault::Limit);
            }
            let Ok(entries) = self.disk(g, &hit.path, cancel, &mut bytes) else {
                outline.skipped += 1;
                return Ok(());
            };
            if !outline.take(&entries, &term, &mut size) {
                stopped = true;
                return Err(Fault::Limit);
            }
            Ok(())
        });
        if stopped {
            outline.truncated = true
        } else {
            let s = stats?;
            outline.truncated |= s.truncated;
            outline.skipped += s.skipped;
        }
        Ok(outline)
    }
    fn disk(
        &self,
        g: &Grant,
        path: &str,
        cancel: &AtomicBool,
        bytes: &mut usize,
    ) -> Result<Arc<Entries>> {
        let file = g.boundary.file(path)?;
        let stamp = disk::stamp(&file)?;
        let token = &g.ticket.token;
        if let Some(cached) = lock(&self.0)?
            .files
            .iter()
            .find(|f| f.token == *token && f.path == path && f.stamp == stamp)
        {
            return Ok(cached.entries.clone());
        }
        let (raw, rev) = disk::read(file, 1024 * 1024)?;
        *bytes += raw.len();
        let text = std::str::from_utf8(&raw)
            .map_err(|_| Fault::Unsupported)?
            .trim_start_matches('\u{feff}');
        if text.contains('\0') {
            return Err(Fault::Unsupported);
        }
        let head = &text[..text.floor_char_boundary(200.min(text.len()))];
        let Some(id) = detect(path, head.lines().next().unwrap_or("")) else {
            return Ok(Arc::default());
        };
        let entries = Arc::new(index(path, id, text, cancel)?);
        let mut cache = lock(&self.0)?;
        if cancel.load(Ordering::Acquire) || g.cancelled() {
            return Err(Fault::Cancelled);
        }
        let weight = path.len()
            + 256
            + entries
                .rows
                .iter()
                .map(|a| 128 + a.path.len() + a.label.len())
                .sum::<usize>();
        let files = &mut cache.files;
        files.retain(|f| f.token != *token || f.path != path);
        files.push_front(File {
            token: token.clone(),
            path: path.into(),
            stamp: rev.stamp,
            entries: entries.clone(),
            weight,
        });
        let mut total = 0;
        files.retain(|f| {
            total += f.weight;
            total <= 4 * 1024 * 1024
        });
        files.truncate(1024);
        Ok(entries)
    }
}
impl Outline {
    fn take(&mut self, items: &Entries, term: &str, size: &mut usize) -> bool {
        self.truncated |= items.truncated;
        for a in &items.rows {
            if !term.is_empty() && !a.label.to_lowercase().contains(term) {
                continue;
            }
            *size += 128 + a.path.len() + a.label.len();
            if self.rows.len() >= 512 || *size > 1024 * 1024 {
                self.truncated = true;
                return false;
            }
            self.rows.push(a.clone());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eddie_core::workspace::Access;
    use std::fs;
    #[test]
    fn ls1_override_disk_refresh_ignore_hidden_and_release() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("sample");
        fs::create_dir(&dir).unwrap();
        let write = |name: &str, code: &str| fs::write(dir.join(name), code).unwrap();
        write(".env.ts", "const secret = 1");
        write("other.ts", "const item = 2");
        write("main.go", "func main() {}");
        let sessions = crate::lifecycle::Sessions::new(t.path().join("data"));
        let ws = sessions.open("main", 0, vec![dir.clone()], false).unwrap();
        let g = sessions
            .grant("main", &ws.roots[0].ticket, Access::Browse)
            .unwrap();
        let symbols = Symbols::default();
        let query = || Query {
            project: true,
            term: String::new(),
            buffers: vec![Buffer {
                path: "main.go".into(),
                language: "go".into(),
                text: "func patched() {}".into(),
            }],
        };
        let first = symbols.outline(&g, query()).unwrap();
        assert_eq!(first.rows.len(), 2);
        assert_eq!(first.rows[0].label, "patched");
        assert_eq!(first.rows[1].label, "item");
        write("other.ts", "const updated = 42");
        assert_eq!(
            symbols.outline(&g, query()).unwrap().rows[1].label,
            "updated"
        );
        symbols.release(&g.ticket.token).unwrap();
        assert!(lock(&symbols.0).unwrap().files.is_empty());
    }
}
