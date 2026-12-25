use super::{index::Index, object_id, Repo, MAX};
use crate::{documents::disk, files::operations::Operations, io};
use eddie_core::{
    commands::{Fault, Result},
    review::diff,
    tools::git::Stage,
};
use std::os::unix::fs::PermissionsExt;

pub(super) struct Pick {
    pub view: Stage,
    pub stamp: String,
    old: Option<String>,
    source: String,
    mode: &'static str,
    new: Option<String>,
}
fn text(bytes: Vec<u8>) -> Result<String> {
    if bytes.contains(&0) {
        return Err(Fault::GitUnsupported);
    }
    String::from_utf8(bytes).map_err(|_| Fault::GitUnsupported)
}
fn markers(body: &str) -> bool {
    body.lines().any(|line| {
        ["<<<<<<<", ">>>>>>>", "|||||||", "======="]
            .iter()
            .any(|mark| line.starts_with(mark))
    })
}
impl Repo {
    pub(super) fn pick(&self, ops: &Operations, path: &str, unstage: bool) -> Result<Pick> {
        let at = self.at(path)?;
        let status = self.status()?;
        let entry = status
            .entries
            .iter()
            .find(|e| e.path == path)
            .ok_or(Fault::Stale)?;
        if entry.submodule || (entry.conflict && unstage) {
            return Err(Fault::GitUnsupported);
        }
        if if unstage {
            entry.index == "."
        } else {
            entry.work == "."
        } {
            return Err(Fault::Stale);
        }
        if !unstage && ops.protected(&self.path.join(path))? {
            return Err(Fault::Conflict);
        }
        let index = self.blob("", path, MAX)?.map(text).transpose()?;
        let mut mode = "100644";
        let mut stamp = String::new();
        let old = if unstage { entry.old.clone() } else { None };
        let (left, right) = if unstage {
            let target = old.as_deref().unwrap_or(path);
            self.at(target)?;
            (
                self.blob("HEAD", target, MAX)?.map(text).transpose()?,
                index.clone(),
            )
        } else {
            let work = match self.grant.boundary.file(&at) {
                Err(Fault::Missing) if entry.work == "D" => None,
                Err(e) => return Err(e),
                Ok(f) => {
                    if f.metadata().map_err(io)?.permissions().mode() & 0o100 != 0 {
                        mode = "100755";
                    }
                    let (bytes, rev) = disk::read(f, MAX as u64)?;
                    stamp = rev.stamp;
                    let body = text(bytes)?;
                    if entry.conflict && markers(&body) {
                        return Err(Fault::GitMarkers);
                    }
                    Some(body)
                }
            };
            (index.clone(), work)
        };
        // Raw UTF-8 bytes are safe to index only for paths without conversions.
        let attr = self.bytes(
            &[
                "check-attr",
                "-z",
                "filter",
                "working-tree-encoding",
                "eol",
                "text",
                "ident",
                "--",
                path,
            ],
            65536,
        )?;
        if attr
            .split(|b| *b == 0)
            .skip(2)
            .step_by(3)
            .any(|v| v != b"unspecified" && v != b"unset")
        {
            return Err(Fault::GitUnsupported);
        }
        let meta = self.line(&["ls-files", "-s", "--", path])?;
        let original = meta.split_whitespace().next().unwrap_or(mode);
        if !matches!(original, "100644" | "100755") {
            return Err(Fault::GitUnsupported);
        }
        if unstage {
            mode = if original == "100755" {
                "100755"
            } else {
                "100644"
            };
        }
        let mut hunks = diff::hunks(
            left.as_deref().unwrap_or(""),
            right.as_deref().unwrap_or(""),
        )?;
        let mode_change = unstage
            && left.is_some()
            && old.is_none()
            && self
                .line(&["ls-tree", "HEAD", "--", path])?
                .split_whitespace()
                .next()
                != Some(original);
        let whole = entry.conflict
            || mode_change
            || old.is_some()
            || left.is_none()
            || right.is_none()
            || mode != original
            || hunks.is_empty()
            || unstage && entry.index != "M";
        let detail = if whole {
            hunks.clear();
            let before = if unstage {
                left.as_deref()
            } else {
                index.as_deref()
            };
            format!(
                "{} · {} → {} · {mode}\n\n{}",
                if entry.conflict {
                    "用已保存的内容解决冲突"
                } else {
                    "整文件"
                },
                old.as_deref().unwrap_or(path),
                path,
                if right.is_none() {
                    format!("删除\n{}", before.unwrap_or(""))
                } else if left.is_none() || entry.conflict {
                    right.clone().unwrap_or_default()
                } else {
                    self.diff(path, unstage)?
                }
            )
        } else {
            String::new()
        };
        let view = Stage {
            version: 1,
            id: String::new(),
            path: path.into(),
            unstage,
            whole,
            conflict: entry.conflict,
            hunks,
            detail,
        };
        Ok(Pick {
            view,
            stamp,
            source: index.unwrap_or_default(),
            old,
            mode,
            new: right,
        })
    }

    pub(super) fn stage(&self, plan: Pick, chosen: &[usize], index: Index) -> Result<()> {
        let v = plan.view;
        if v.whole && !chosen.is_empty() {
            return Err(Fault::Invalid);
        }
        let run = |args: &[&str]| -> Result<()> {
            if !self
                .invoke(args, None, MAX, Some(&index.path))?
                .status
                .success()
            {
                return Err(Fault::Changed);
            }
            Ok(())
        };
        if v.unstage && v.whole {
            if self.status()?.head.is_some() {
                let mut args = vec![
                    "restore",
                    "--staged",
                    "--source=HEAD",
                    "--",
                    v.path.as_str(),
                ];
                if let Some(old) = &plan.old {
                    args.push(old);
                }
                run(&args)?;
            } else {
                run(&["update-index", "--force-remove", "--", &v.path])?;
            }
        } else if v.whole && plan.new.is_none() {
            run(&["update-index", "--force-remove", "--", &v.path])?;
        } else {
            let content = if v.whole {
                plan.new.ok_or(Fault::Invalid)?
            } else {
                diff::select(&plan.source, &v.hunks, chosen, v.unstage)?
            };
            let result = self.execute(
                &["hash-object", "-w", "--stdin"],
                Some(content.as_bytes()),
                256,
            )?;
            let hash = std::str::from_utf8(&result.bytes)
                .map_err(|_| Fault::Invalid)?
                .trim();
            if !result.status.success() || !object_id(hash) {
                return Err(Fault::Unavailable);
            }
            run(&[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("{},{},{}", plan.mode, hash, v.path),
            ])?;
        }
        if !v.unstage
            && !plan.stamp.is_empty()
            && disk::stamp(&self.grant.boundary.file(&self.at(&v.path)?)?)? != plan.stamp
        {
            return Err(Fault::Changed);
        }
        index.publish(self)
    }
}
