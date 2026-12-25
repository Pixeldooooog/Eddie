use super::{now, transaction::allowed};
use crate::{
    documents::{codec, disk},
    files::ignore::Rules,
    git::{
        status::{Entry, Status},
        Repo,
    },
    lifecycle::Grant,
    opaque,
    sensitivity::SENSITIVE,
};
use eddie_core::{
    changes::{Baseline, Before, Seed},
    commands::{Fault, Result},
    trust::relative,
    workspace::VERSION,
};
use std::collections::HashSet;

const PER_FILE: u64 = 2 * 1024 * 1024;
const TOTAL: usize = 16 * 1024 * 1024;
const CAPTURE: usize = 512;

pub(super) fn unavailable(reason: &str) -> Before {
    Before::Unavailable {
        reason: reason.into(),
    }
}
pub(super) fn read(g: &Grant, path: &str) -> Before {
    if allowed(path).is_err() {
        return unavailable("受保护的路径");
    }
    let file = match g.boundary.file(path) {
        Ok(f) => f,
        Err(Fault::Missing) => return Before::Absent,
        Err(_) => return unavailable("文件受限或已移动"),
    };
    let (bytes, disk) = match disk::read(file, PER_FILE) {
        Ok(pair) => pair,
        Err(Fault::Limit) => return unavailable("超过 2 MiB"),
        Err(_) => return unavailable("读取时文件变化"),
    };
    let Ok((content, format)) = codec::decode(&bytes, None) else {
        return unavailable("二进制或未知编码");
    };
    if SENSITIVE.is_match(&content) {
        return unavailable("疑似敏感文本");
    }
    Before::Text {
        content,
        format,
        disk,
    }
}
pub(super) fn object(repo: &Repo, commit: &str, path: &str) -> Before {
    if allowed(path).is_err() {
        return unavailable("受保护的路径");
    }
    match repo.blob(commit, path, PER_FILE as usize) {
        Ok(Some(bytes)) => {
            let Ok((content, format)) = codec::decode(&bytes, None) else {
                return unavailable("二进制或未知编码");
            };
            if SENSITIVE.is_match(&content) {
                return unavailable("疑似敏感文本");
            }
            let disk = eddie_core::documents::Revision {
                id: commit.into(),
                stamp: String::new(),
                size: bytes.len() as u64,
                digest: disk::digest(&bytes),
            };
            Before::Text {
                content,
                format,
                disk,
            }
        }
        _ => unavailable("对象缺失或过大"),
    }
}
pub(super) fn status(g: &Grant) -> Result<(Option<Repo>, Status)> {
    let repo = Repo::find(g, "")?;
    let status = if let Some(repo) = &repo {
        repo.status()?
    } else {
        Status {
            head: None,
            branch: String::new(),
            entries: vec![],
            skipped: 0,
        }
    };
    Ok((repo, status))
}

fn unique_open(open: &[String]) -> Result<()> {
    if open.len() > CAPTURE
        || open.iter().map(String::len).sum::<usize>() > 128 * 1024
        || open.iter().collect::<HashSet<_>>().len() != open.len()
    {
        return Err(Fault::Limit);
    }
    for path in open {
        relative(path, false)?;
    }
    Ok(())
}
fn ignored(repo: &Repo, open: &[String]) -> Result<HashSet<String>> {
    if open.is_empty() {
        return Ok(HashSet::new());
    }
    let mut args = vec![
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "-z",
        "--",
    ];
    args.extend(open.iter().map(String::as_str));
    let raw = repo.bytes(&args, 1024 * 1024)?;
    Ok(raw
        .split(|b| *b == 0)
        .filter_map(|b| std::str::from_utf8(b).ok())
        .map(String::from)
        .collect())
}
pub(super) fn capture(g: &Grant, open: &[String]) -> Result<Baseline> {
    unique_open(open)?;
    let (repo, status) = status(g)?;
    let mut baseline = Baseline {
        version: VERSION,
        id: opaque(),
        root: g.ticket.root.clone(),
        at: now()?,
        git: repo.is_some(),
        head: status.head,
        branch: status.branch,
        seeds: vec![],
        unlisted: status.skipped > 0,
        skipped: status.skipped,
    };
    let mut remaining = TOTAL;
    let mut copy = |path: &str| {
        if remaining == 0 {
            return unavailable("超出基线总量");
        }
        let source = read(g, path);
        if let Before::Text { content, .. } = &source {
            if content.len() > remaining {
                return unavailable("超出基线总量");
            }
            remaining -= content.len();
        }
        source
    };
    if let Some(repo) = repo {
        let ignored = ignored(&repo, open)?;
        for Entry {
            path,
            old,
            index,
            stage,
            work,
            conflict,
            submodule,
        } in status.entries
        {
            if baseline.seeds.len().is_multiple_of(64) {
                g.check()?;
            }
            let before = if conflict || submodule {
                unavailable("冲突或子模块")
            } else if baseline.seeds.len() >= CAPTURE {
                unavailable("超出基线文件数")
            } else {
                copy(&path)
            };
            baseline.seeds.push(Seed {
                path,
                old,
                index,
                stage,
                work,
                before,
            });
        }
        for path in open.iter().filter(|p| ignored.contains(*p)) {
            baseline.seeds.push(opened(path, unavailable("Git 已忽略")));
        }
    } else {
        for path in open {
            let dir = path.rsplit_once('/').map_or("", |p| p.0);
            let before = match Rules::load(&g.boundary, dir) {
                Ok(rules) if !rules.ignored(path, false) => copy(path),
                _ => unavailable("被忽略或无法确认"),
            };
            baseline.seeds.push(opened(path, before));
        }
    }
    baseline.skipped += baseline
        .seeds
        .iter()
        .filter(|e| matches!(e.before, Before::Unavailable { .. }))
        .count();
    g.check()?;
    Ok(baseline)
}
fn opened(path: &str, before: Before) -> Seed {
    Seed {
        path: path.into(),
        old: None,
        index: ".".into(),
        stage: None,
        work: ".".into(),
        before,
    }
}
