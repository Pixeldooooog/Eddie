use super::{index::Index, object_id, Repo, MAX};
use crate::{boundary::real_path, files::operations::Operations, io};
use eddie_core::{
    commands::{Fault, Result},
    tools::git::Plan,
};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

impl Repo {
    fn config(&self, key: &str) -> Result<String> {
        let out = self.execute(&["config", "--local", "--get", key], None, 8192)?;
        if out.status.code() == Some(1) {
            return Ok(String::new());
        }
        if !out.status.success() {
            return Err(Fault::GitUnsupported);
        }
        Ok(String::from_utf8(out.bytes)
            .map_err(|_| Fault::Invalid)?
            .trim()
            .into())
    }
    pub fn identity(&self) -> Result<serde_json::Value> {
        Ok(serde_json::json!({"name":self.config("user.name")?,"email":self.config("user.email")?}))
    }
    pub(super) fn writable(&self, commit: bool, switch: bool) -> Result<()> {
        let dir = real_path(&self.metadata()?)?;
        let common = PathBuf::from(self.line(&[
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
        ])?);
        if !self.config("core.hooksPath")?.is_empty()
            || !self.line(&["rev-parse", "--shared-index-path"])?.is_empty()
            || self
                .config("core.sparseCheckout")?
                .eq_ignore_ascii_case("true")
            || !matches!(self.config("core.autocrlf")?.as_str(), "" | "false")
            || commit && !matches!(self.config("commit.gpgSign")?.as_str(), "" | "false")
        {
            return Err(Fault::GitUnsupported);
        }
        for marker in [
            "sequencer",
            "rebase-merge",
            "rebase-apply",
            "REVERT_HEAD",
            "CHERRY_PICK_HEAD",
            "BISECT_START",
            "SQUASH_MSG",
        ] {
            if dir.join(marker).try_exists().map_err(io)? {
                return Err(Fault::GitUnsupported);
            }
        }
        if switch && dir.join("MERGE_HEAD").try_exists().map_err(io)? {
            return Err(Fault::GitDirty);
        }
        for hook in [
            "post-checkout",
            "pre-commit",
            "prepare-commit-msg",
            "commit-msg",
            "post-commit",
            "post-index-change",
            "reference-transaction",
        ] {
            match fs::symlink_metadata(common.join("hooks").join(hook)) {
                Ok(m) if m.permissions().mode() & 0o111 != 0 || m.is_symlink() => {
                    return Err(Fault::GitUnsupported)
                }
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                _ => (),
            }
        }
        Ok(())
    }
    fn paths(&self, args: &[&str]) -> Result<Vec<String>> {
        let raw = String::from_utf8(self.bytes(args, MAX)?).map_err(|_| Fault::Invalid)?;
        let mut files = Vec::new();
        for path in raw.split_terminator('\0') {
            self.at(path)?;
            if files.len() >= 100000 {
                return Err(Fault::Limit);
            }
            files.push(path.into());
        }
        Ok(files)
    }
    pub(super) fn prepare_commit(&self, message: &str, name: &str, email: &str) -> Result<Plan> {
        if message.trim().is_empty()
            || message.len() > 16384
            || message
                .chars()
                .any(|v| v.is_control() && v != '\n' && v != '\t')
            || [name, email].iter().any(|v| {
                v.trim().is_empty()
                    || v.len() > 256
                    || v.contains(['<', '>'])
                    || v.chars().any(char::is_control)
            })
            || !email.contains('@')
            || email.chars().any(char::is_whitespace)
        {
            return Err(Fault::Invalid);
        }
        let status = self.status()?;
        if status.skipped != 0
            || status
                .entries
                .iter()
                .any(|e| e.conflict || e.submodule && e.index != ".")
            || status.branch == "(detached)"
        {
            return Err(Fault::GitUnsupported);
        }
        let files = self.paths(&[
            "diff",
            "--cached",
            "--name-only",
            "--no-renames",
            "-z",
            "--",
        ])?;
        let merge = match crate::atomic::read(&self.metadata()?, "MERGE_HEAD", 256) {
            Ok(data) => {
                let id = std::str::from_utf8(&data)
                    .map_err(|_| Fault::Invalid)?
                    .trim();
                if !object_id(id) {
                    return Err(Fault::GitUnsupported);
                }
                format!("合并 {id}\n")
            }
            Err(Fault::Missing) => String::new(),
            Err(e) => return Err(e),
        };
        if files.is_empty() && merge.is_empty() {
            return Err(Fault::Stale);
        }
        let diff = String::from_utf8(self.bytes(
            &[
                "diff",
                "--cached",
                "--full-index",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--no-renames",
                "--",
            ],
            MAX,
        )?)
        .map_err(|_| Fault::GitUnsupported)?;
        Ok(Plan {
            version: 1,
            id: String::new(),
            head: status.head,
            branch: status.branch,
            files,
            summary: format!("{merge}{name} <{email}>\n\n{message}"),
            diff,
        })
    }
    pub(super) fn commit(
        mut self,
        message: String,
        name: String,
        email: String,
        index: Index,
    ) -> Result<String> {
        self.identity = Some((name, email));
        let tree = self.invoke(&["write-tree"], None, 512, Some(&index.path))?;
        if !tree.status.success() {
            return Err(Fault::Conflict);
        }
        let result = self.invoke(
            &["commit", "--cleanup=verbatim", "--file=-"],
            Some(message.as_bytes()),
            MAX,
            Some(&index.path),
        )?;
        if !result.status.success() {
            return Err(Fault::Conflict);
        }
        let head = self.line(&["rev-parse", "HEAD"])?;
        if !object_id(&head)
            || self.line(&["rev-parse", "HEAD^{tree}"])?.as_bytes()
                != tree.bytes.strip_suffix(b"\n").unwrap_or(&tree.bytes)
        {
            return Err(Fault::Partial);
        }
        Ok(head)
    }
    pub(super) fn prepare_switch(&self, ops: &Operations, name: &str) -> Result<Plan> {
        if name.is_empty()
            || name.starts_with('-')
            || name.len() > 1024
            || name.chars().any(char::is_control)
        {
            return Err(Fault::Invalid);
        }
        let status = self.status()?;
        let head = status.head.ok_or(Fault::GitDirty)?;
        if !status.entries.is_empty() || status.skipped != 0 || ops.protected(&self.path)? {
            return Err(Fault::GitDirty);
        }
        let target = self
            .branches()?
            .into_iter()
            .find(|b| b.name == name && !b.current && !b.occupied)
            .ok_or(Fault::Stale)?;
        let files = self.paths(&[
            "diff",
            "--no-renames",
            "--name-only",
            "-z",
            &head,
            &target.hash,
            "--",
        ])?;
        // Ignored files do not appear in porcelain status. Never overwrite one.
        let added = self.paths(&[
            "diff",
            "--no-renames",
            "--name-only",
            "--diff-filter=A",
            "-z",
            &head,
            &target.hash,
            "--",
        ])?;
        if added
            .iter()
            .any(|p| self.path.join(p).symlink_metadata().is_ok())
        {
            return Err(Fault::GitDirty);
        }
        let diff = String::from_utf8(self.bytes(
            &[
                "diff",
                "--stat",
                "--no-ext-diff",
                "--no-textconv",
                &head,
                &target.hash,
                "--",
            ],
            MAX,
        )?)
        .map_err(|_| Fault::Invalid)?;
        Ok(Plan {
            version: 1,
            id: String::new(),
            head: Some(head),
            branch: status.branch,
            files,
            summary: format!("切换到 {name} · {}", target.hash),
            diff,
        })
    }
    pub(super) fn switch(&self, ops: &Operations, name: &str) -> Result<String> {
        if ops.protected(&self.path)? {
            return Err(Fault::GitDirty);
        }
        let result = self.execute(
            &[
                "switch",
                "--no-guess",
                "--no-overwrite-ignore",
                "--no-recurse-submodules",
                "--",
                name,
            ],
            None,
            MAX,
        )?;
        if !result.status.success() {
            return Err(Fault::Conflict);
        }
        let current = self.status()?;
        if current.branch != name {
            return Err(Fault::Partial);
        }
        Ok(current.branch)
    }
}
