//! Resolve tools from the user's environment, never from a project-relative search path.
use crate::lifecycle::Grant;
use eddie_core::commands::{Fault, Result};
use std::{
    env,
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

fn outside(path: &Path, roots: &[PathBuf]) -> bool {
    path.is_absolute() && !roots.iter().any(|root| path.starts_with(root))
}
fn approved(candidate: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    if !outside(candidate, roots) {
        return None;
    }
    let actual = candidate.canonicalize().ok()?;
    if !outside(&actual, roots) {
        return None;
    }
    let meta = fs::metadata(&actual).ok()?;
    (meta.is_file() && meta.permissions().mode() & 0o111 != 0).then_some(actual)
}

pub struct Environment {
    roots: Vec<PathBuf>,
    search: Vec<PathBuf>,
}
impl Environment {
    pub fn new(roots: Vec<PathBuf>) -> Self {
        let raw = env::var_os("PATH").unwrap_or_default();
        let mut dirs = env::split_paths(&raw).collect::<Vec<_>>();
        if let Some(home) = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            for dir in [".local/bin", ".cargo/bin", ".bun/bin", "go/bin"] {
                dirs.push(home.join(dir));
            }
        }
        for dir in [
            "/opt/homebrew/bin",
            "/usr/local/bin",
            "/usr/bin",
            "/bin",
            "/Applications/Codex.app/Contents/Resources",
        ] {
            dirs.push(PathBuf::from(dir));
        }
        let mut search = vec![];
        for path in dirs {
            if !outside(&path, &roots) {
                continue;
            }
            if let Ok(actual) = path.canonicalize() {
                if outside(&actual, &roots) && actual.is_dir() && !search.contains(&actual) {
                    search.push(actual);
                }
            }
        }
        Self { roots, search }
    }
    pub fn for_window(s: &crate::lifecycle::Sessions, window: &str) -> Result<Self> {
        let roots = s
            .current(window)?
            .roots
            .into_iter()
            .map(|root| {
                Ok(
                    s.grant(window, &root.ticket, eddie_core::workspace::Access::Browse)?
                        .boundary
                        .path(),
                )
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self::new(roots))
    }
    pub fn tool(&self, g: &Grant, name: &str, args: &[String]) -> Result<Command> {
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        let exe = self.resolve(name, None)?;
        let mut cmd = self.command(&exe)?;
        cmd.env_clear()
            .env("PATH", self.path()?)
            .env("LANG", "en_US.UTF-8")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GOPROXY", "off")
            .env("CARGO_NET_OFFLINE", "true")
            .env("GOTOOLCHAIN", "local")
            .env("GOTELEMETRY", "off");
        for key in [
            "HOME",
            "USER",
            "TMPDIR",
            "DEVELOPER_DIR",
            "SDKROOT",
            "JAVA_HOME",
            "GOPATH",
            "GOROOT",
            "RUSTUP_HOME",
            "CARGO_HOME",
        ] {
            if let Some(v) = env::var_os(key) {
                cmd.env(key, v);
            }
        }
        let dir = g.boundary.dir("")?;
        cmd.args(args);
        // Keep the verified directory open until exec. No path is interpolated by a shell.
        unsafe {
            cmd.pre_exec(move || {
                if libc::fchdir(dir.as_raw_fd()) == 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::last_os_error())
                }
            });
        }
        Ok(cmd)
    }
    pub fn for_root(g: &Grant) -> Self {
        Self::new(vec![g.boundary.path()])
    }
    pub fn path(&self) -> Result<OsString> {
        env::join_paths(&self.search).map_err(|_| Fault::InvalidPath)
    }
    pub fn resolve(&self, name: &str, explicit: Option<&Path>) -> Result<PathBuf> {
        if let Some(file) = explicit {
            return approved(file, &self.roots).ok_or(Fault::Denied);
        }
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        {
            return Err(Fault::InvalidPath);
        }
        self.search
            .iter()
            .find_map(|p| approved(&p.join(name), &self.roots))
            .ok_or(Fault::Unavailable)
    }
    pub fn command(&self, exe: &Path) -> Result<Command> {
        let file = approved(exe, &self.roots).ok_or(Fault::Denied)?;
        let mut cmd = Command::new(file);
        cmd.env("PATH", self.path()?)
            .env_remove("PWD")
            .env_remove("OLDPWD");
        Ok(cmd)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ag5_no_cwd_project_executables_or_symlink_aliases() {
        let d = tempfile::tempdir().unwrap();
        let source = d.path().join("src");
        fs::create_dir(&source).unwrap();
        let f = source.join("claude");
        fs::write(&f, "#!/bin/false").unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
        let alias = d.path().join("alias");
        std::os::unix::fs::symlink(&f, &alias).unwrap();
        let env = Environment::new(vec![source.canonicalize().unwrap()]);
        for file in [&f, &alias, Path::new("./claude")] {
            assert!(env.resolve("", Some(file)).is_err());
        }
        assert!(env.resolve("../../bin/sh", None).is_err());
        assert!(env.resolve("cat", None).is_ok());
    }
}
