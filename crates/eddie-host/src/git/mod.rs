mod history;
mod index;
mod service;
mod stage;
pub mod status;
mod write;
use crate::{
    boundary::real_path,
    io,
    lifecycle::Grant,
    process::{self, Report},
};
use eddie_core::{
    commands::{Fault, Result},
    trust::relative,
    workspace::{Access, Ticket},
};
use serde::Deserialize;
use serde_json::Value;
pub use service::{Action, Edit, Service};
use std::{
    fs::{self, File},
    os::{fd::AsRawFd, unix::process::CommandExt},
    path::PathBuf,
    process::Command,
    time::Duration,
};

const MAX: usize = 8 * 1024 * 1024;
pub struct Repo {
    grant: Grant,
    dir: File,
    path: PathBuf,
    prefix: String,
    identity: Option<(String, String)>,
}
impl Repo {
    pub fn find(g: &Grant, prefix: &str) -> Result<Option<Self>> {
        relative(prefix, true)?;
        drop(g.guard(Access::Execute)?);
        let dir = g.boundary.dir(prefix)?;
        let path = real_path(&dir)?;
        match fs::symlink_metadata(path.join(".git")) {
            Ok(m) if m.is_dir() || m.is_file() => (),
            Ok(_) => return Err(Fault::Denied),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(io(e)),
        }
        let repo = Self {
            grant: g.clone(),
            dir,
            path,
            prefix: prefix.into(),
            identity: None,
        };
        let actual = repo.line(&["rev-parse", "--show-toplevel"])?;
        if std::path::Path::new(&actual) != repo.path {
            return Err(Fault::Denied);
        }
        // A checkout or even a status refresh can invoke project-defined filters.
        let external = repo.execute(
            &[
                "config",
                "--local",
                "--name-only",
                "--get-regexp",
                r"^filter\..*\.(clean|smudge|process)$",
            ],
            None,
            65536,
        )?;
        if external.status.code() != Some(1) {
            return Err(Fault::GitUnsupported);
        }
        Ok(Some(repo))
    }
    pub fn at(&self, path: &str) -> Result<String> {
        relative(path, false)?;
        if path.split('/').any(|s| s.eq_ignore_ascii_case(".git")) {
            return Err(Fault::Denied);
        }
        Ok(if self.prefix.is_empty() {
            path.into()
        } else {
            format!("{}/{path}", self.prefix)
        })
    }
    fn execute(&self, args: &[&str], input: Option<&[u8]>, max: usize) -> Result<Report> {
        self.invoke(args, input, max, None)
    }
    fn invoke(
        &self,
        args: &[&str],
        input: Option<&[u8]>,
        max: usize,
        index: Option<&std::path::Path>,
    ) -> Result<Report> {
        let _live = self.grant.guard(Access::Execute)?;
        if real_path(&self.dir)? != self.path {
            return Err(Fault::Changed);
        }
        let mut cmd = Command::new("/usr/bin/git");
        cmd.env_clear()
            .env("LC_ALL", "C")
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .args([
                "--no-pager",
                "--no-optional-locks",
                "--literal-pathspecs",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.quotePath=false",
                "-c",
                "color.ui=false",
                "-c",
                "diff.external=",
                "-c",
                "submodule.recurse=false",
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
                "-c",
                "core.untrackedCache=false",
            ])
            .args(args);
        if let Some((name, email)) = &self.identity {
            cmd.env("GIT_AUTHOR_NAME", name)
                .env("GIT_COMMITTER_NAME", name)
                .env("GIT_AUTHOR_EMAIL", email)
                .env("GIT_COMMITTER_EMAIL", email);
        }
        if let Some(index) = index {
            cmd.env("GIT_INDEX_FILE", index);
        }
        let dir = self.dir.try_clone().map_err(io)?;
        // Use the open, authorized directory after fork, not an unverified path string.
        unsafe {
            cmd.pre_exec(move || {
                if libc::fchdir(dir.as_raw_fd()) == 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::last_os_error())
                }
            });
        }
        process::capture(&mut cmd, input, max, Duration::from_secs(12))
    }
    pub fn bytes(&self, args: &[&str], max: usize) -> Result<Vec<u8>> {
        let out = self.execute(args, None, max)?;
        if !out.status.success() {
            return Err(Fault::Unavailable);
        }
        Ok(out.bytes)
    }
    pub fn line(&self, args: &[&str]) -> Result<String> {
        let mut text = String::from_utf8(self.bytes(args, 65536)?).map_err(|_| Fault::Invalid)?;
        if text.ends_with('\n') {
            text.pop();
        }
        Ok(text)
    }
    pub fn blob(&self, revision: &str, path: &str, max: usize) -> Result<Option<Vec<u8>>> {
        self.at(path)?;
        if !matches!(revision, "" | "HEAD") && !object_id(revision) {
            return Err(Fault::Invalid);
        }
        let spec = format!("{revision}:{path}");
        let result = self.execute(&["cat-file", "blob", &spec], None, max)?;
        Ok(result.status.success().then_some(result.bytes))
    }
}
pub fn object_id(v: &str) -> bool {
    matches!(v.len(), 40 | 64) && v.bytes().all(|c| c.is_ascii_hexdigit())
}

#[derive(Deserialize)]
#[serde(tag = "action", deny_unknown_fields, rename_all = "camelCase")]
pub enum Read {
    Status,
    History { path: Option<String>, skip: u32 },
    Detail { hash: String },
    Blame { path: String, line: u32 },
    Branches,
    Conflict { path: String },
    Identity,
    Diff { path: String, staged: bool },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub ticket: Ticket,
    pub repo: String,
    pub query: Read,
}
pub fn inspect(grant: &Grant, request: Request) -> Result<Value> {
    if grant.ticket != request.ticket {
        return Err(Fault::Expired);
    }
    let Some(repo) = Repo::find(grant, &request.repo)? else {
        return Ok(Value::Null);
    };
    match request.query {
        Read::History { path, skip } => {
            serde_json::to_value(repo.history(path.as_deref(), skip)?).map_err(|_| Fault::Invalid)
        }
        Read::Detail { hash } => Ok(Value::String(repo.detail(&hash)?)),
        Read::Blame { path, line } => {
            serde_json::to_value(repo.blame(&path, line)?).map_err(|_| Fault::Invalid)
        }
        Read::Branches => serde_json::to_value(repo.branches()?).map_err(|_| Fault::Invalid),
        Read::Conflict { path } => repo.conflict(&path),
        Read::Identity => repo.identity(),
        Read::Status => serde_json::to_value(repo.status()?).map_err(|_| Fault::Invalid),
        Read::Diff { path, staged } => Ok(Value::String(repo.diff(&path, staged)?)),
    }
}
