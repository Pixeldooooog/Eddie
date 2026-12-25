use super::baseline::{object, read, status, unavailable};
use crate::{
    git::{status::Entry, Repo},
    lifecycle::Grant,
};
use eddie_core::{
    changes::{Baseline, Before, Comparison, Item, Kind, Origin, Overview, Seed},
    commands::{Fault, Result},
    review::{classify, diff::hunks, Observation, State},
    trust::relative,
    workspace::VERSION,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(super) struct Review<'a> {
    grant: &'a Grant,
    base: &'a Baseline,
    repo: Option<Repo>,
    seeds: HashMap<&'a str, &'a Seed>,
    current: BTreeMap<String, Entry>,
    moved: BTreeSet<String>,
    skipped: usize,
    reset: bool,
    ambiguous: bool,
    ended: Option<&'a HashMap<String, String>>,
}
pub(super) struct Detail {
    pub item: Item,
    pub before: Before,
    pub current: Before,
}
fn state(source: &Before) -> State<'_> {
    match source {
        Before::Text { disk, .. } => State::Text(&disk.digest),
        Before::Object { .. } => State::Text("tracked"),
        Before::Absent => State::Absent,
        Before::Unavailable { reason } if reason.starts_with("二进制") => State::Binary,
        _ => State::Unknown,
    }
}
fn reason_of(b: &Before) -> Option<&str> {
    if let Before::Unavailable { reason } = b {
        Some(reason)
    } else {
        None
    }
}
impl<'a> Review<'a> {
    pub fn open(
        grant: &'a Grant,
        base: &'a Baseline,
        ambiguous: bool,
        ended: Option<&'a HashMap<String, String>>,
    ) -> Result<Self> {
        let (repo, status) = status(grant)?;
        let reset =
            base.git != repo.is_some() || base.head != status.head || base.branch != status.branch;
        let seeds = base.seeds.iter().map(|s| (s.path.as_str(), s)).collect();
        let moved = status
            .entries
            .iter()
            .filter_map(|e| e.old.clone())
            .collect();
        let current = status
            .entries
            .into_iter()
            .map(|e| (e.path.clone(), e))
            .collect();
        Ok(Self {
            grant,
            base,
            repo,
            seeds,
            current,
            moved,
            skipped: base.skipped + status.skipped,
            reset,
            ambiguous,
            ended,
        })
    }
    fn paths(&self) -> BTreeSet<&str> {
        self.seeds
            .keys()
            .copied()
            .chain(self.current.keys().map(String::as_str))
            .filter(|p| !self.moved.contains(*p) || self.current.contains_key(*p))
            .collect()
    }
    fn stamp(&self, path: &str) -> Result<String> {
        match self.grant.boundary.file(path) {
            Ok(f) => crate::documents::disk::stamp(&f),
            Err(Fault::Missing) => Ok("absent".into()),
            Err(e) => Err(e),
        }
    }
    pub fn freeze(&self) -> Result<HashMap<String, String>> {
        let mut stamps = HashMap::new();
        if !self.reset {
            for path in self.paths().into_iter().take(1024) {
                if let Ok(stamp) = self.stamp(path) {
                    stamps.insert(path.into(), stamp);
                }
            }
        }
        Ok(stamps)
    }
    pub fn overview(&self) -> Result<Overview> {
        let mut data = Overview {
            version: VERSION,
            id: self.base.id.clone(),
            git: self.base.git,
            reset: self.reset,
            skipped: self.skipped,
            items: vec![],
        };
        if self.reset {
            return Ok(data);
        }
        let mut budget = 32 * 1024 * 1024usize;
        for (i, path) in self.paths().into_iter().enumerate() {
            if i.is_multiple_of(128) {
                self.grant.check()?
            }
            if i >= 1024 || budget == 0 {
                data.items.push(Item {
                    path: path.into(),
                    old: None,
                    kind: Kind::Missing,
                    origin: Origin::Unknown,
                    prior: self.seeds.contains_key(path),
                    reason: Some("点击逐项核对".into()),
                });
                continue;
            }
            if let Some(detail) = self.inspect(path, false)? {
                if let Before::Text { content, .. } = &detail.current {
                    budget = budget.saturating_sub(content.len())
                }
                data.items.push(detail.item);
            }
        }
        Ok(data)
    }
    fn original(&self, path: &str, seed: Option<&Seed>, current: Option<&Entry>) -> Before {
        if let Some(s) = seed {
            return s.before.clone();
        }
        if !self.base.git || self.base.unlisted {
            return unavailable("未采集前像");
        }
        if current.is_some_and(|c| c.work == "?" || c.index == "A") {
            return Before::Absent;
        }
        match &self.base.head {
            Some(id) => Before::Object {
                commit: id.clone(),
                path: path.into(),
            },
            None => Before::Absent,
        }
    }
    pub fn detail(&self, path: &str) -> Result<Detail> {
        if self.reset {
            return Err(Fault::Stale);
        }
        self.inspect(path, true)?.ok_or(Fault::Stale)
    }
    fn inspect(&self, path: &str, full: bool) -> Result<Option<Detail>> {
        relative(path, false)?;
        let entry = self.current.get(path);
        let old = entry.and_then(|e| e.old.as_deref());
        let seed = self
            .seeds
            .get(path)
            .or_else(|| old.and_then(|o| self.seeds.get(o)))
            .copied();
        if seed.is_none() && entry.is_none() {
            return Err(Fault::NoPreimage);
        }
        let mut before = self.original(old.unwrap_or(path), seed, entry);
        let current = if reason_of(&before).is_some() {
            unavailable("基线不可用")
        } else {
            read(self.grant, path)
        };
        let earlier = self.base.git && seed.is_some_and(|s| s.index != "." || s.work != ".");
        let index_change = match (seed, entry) {
            (Some(s), Some(e)) => s.index != e.index || s.stage != e.stage,
            (Some(s), None) => s.index != ".",
            (None, Some(e)) => e.index != ".",
            _ => false,
        };
        let renamed = old.is_some() && old != seed.and_then(|s| s.old.as_deref());
        let conflict = entry.is_some_and(|e| e.conflict || e.submodule);
        if let (true, Some(repo), Before::Object { commit, path }) = (full, &self.repo, &before) {
            before = object(repo, commit, path)
        }
        let after_end = self.ended.is_some_and(|map| {
            map.get(path)
                .is_none_or(|s| self.stamp(path).as_ref() != Ok(s))
        });
        let observation = Observation {
            earlier,
            index_change,
            renamed,
            conflict,
            ambiguous: self.ambiguous || after_end,
        };
        let Some(change) = classify(state(&before), state(&current), observation) else {
            return Ok(None);
        };
        let reason = reason_of(&before)
            .or_else(|| reason_of(&current))
            .or(match change.origin {
                Origin::Earlier => Some("会话前已有，不能按会话撤销"),
                Origin::Unknown => Some(if conflict {
                    "冲突或子模块"
                } else {
                    "面板重叠或已结束，无法判定来源"
                }),
                _ if renamed => Some("改名只供比较，不自动移动"),
                _ if change.kind == Kind::Added => Some("新增文件不会自动删除"),
                _ if !change.reversible() => Some("仅索引或元数据变化"),
                _ => None,
            })
            .map(String::from);
        let mut kind = change.kind;
        if change.origin == Origin::Earlier {
            if let Some(s) = seed {
                if s.old.is_some() {
                    kind = Kind::Renamed
                } else if s.work == "?" || s.index == "A" {
                    kind = Kind::Added
                }
                if full {
                    before = match (&self.repo, &self.base.head) {
                        (Some(repo), Some(head)) if kind != Kind::Added => {
                            object(repo, head, s.old.as_deref().unwrap_or(path))
                        }
                        _ => Before::Absent,
                    };
                }
            }
        }
        let item = Item {
            path: path.into(),
            old: old.map(String::from),
            origin: change.origin,
            prior: earlier,
            kind,
            reason,
        };
        Ok(Some(Detail {
            item,
            before,
            current,
        }))
    }
}
impl Detail {
    pub fn compare(&self, g: &Grant) -> Result<Comparison> {
        let parent = g
            .boundary
            .parent(&self.item.path)
            .ok()
            .and_then(|(dir, _)| dir.metadata().ok())
            .map(|m| crate::boundary::Identity::from(&m).key())
            .unwrap_or_default();
        let disk = if let Before::Text { disk, .. } = &self.current {
            Some(disk.clone())
        } else {
            None
        };
        let mut reason = self.item.reason.clone();
        let blocks = match (&self.before, &self.current) {
            (
                Before::Text {
                    content: a,
                    format: l,
                    ..
                },
                Before::Text {
                    content: b,
                    format: r,
                    ..
                },
            ) => {
                if l.encoding != r.encoding || l.bom != r.bom {
                    reason = Some("编码已改变，请手动合并".into())
                }
                hunks(a, b)?
            }
            (Before::Text { content, .. }, Before::Absent) => hunks(content, "")?,
            (Before::Absent, Before::Text { content, .. }) => hunks("", content)?,
            _ => vec![],
        };
        let reversible = !parent.is_empty()
            && reason.is_none()
            && (!blocks.is_empty() || self.item.kind == Kind::Deleted);
        Ok(Comparison {
            path: self.item.path.clone(),
            parent,
            disk,
            hunks: blocks,
            reversible,
            reason,
        })
    }
}
