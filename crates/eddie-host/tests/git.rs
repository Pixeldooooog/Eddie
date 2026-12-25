//! R8 / RV-1. Real Git and only disposable private repositories.
use eddie_core::{review::diff, workspace::Access};
use eddie_host::{
    git::Repo,
    lifecycle::{Grant, Sessions},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

struct Project {
    _temp: TempDir,
    path: PathBuf,
    sessions: Sessions,
    grant: Grant,
}
fn command(path: &Path, args: &[&str]) -> Output {
    Command::new("/usr/bin/git")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .current_dir(path)
        .args([
            "-c",
            "commit.gpgSign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .unwrap()
}
fn git(path: &Path, args: &[&str]) -> String {
    let output = command(path, args);
    assert!(output.status.success(), "fixture Git {}", args[0]);
    String::from_utf8(output.stdout).unwrap()
}
fn create(path: &Path) {
    fs::create_dir_all(path).unwrap();
    for args in [
        &["init", "-b", "main"][..],
        &["config", "user.name", "Fixture"],
        &["config", "user.email", "person@example.invalid"],
    ] {
        git(path, args);
    }
    fs::write(path.join("订单 a.txt"), "first\nmiddle\nlast\n").unwrap();
    fs::write(path.join("before"), "unchanged\n").unwrap();
    git(path, &["add", "--", "订单 a.txt", "before"]);
    git(path, &["commit", "-m", "initial"]);
}
impl Project {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("fixture");
        create(&path);
        let sessions = Sessions::new(temp.path().join("data"));
        let ws = sessions.open("main", 0, vec![path.clone()], false).unwrap();
        let ticket = ws.roots[0].ticket.clone();
        sessions.trust("main", &ticket, true).unwrap();
        let grant = sessions.grant("main", &ticket, Access::Execute).unwrap();
        Self {
            _temp: temp,
            path,
            sessions,
            grant,
        }
    }
    fn repo(&self, prefix: &str) -> Repo {
        Repo::find(&self.grant, prefix).unwrap().unwrap()
    }
    fn git(&self, args: &[&str]) -> String {
        git(&self.path, args)
    }
    fn write(&self, file: &str, text: &str) {
        fs::write(self.path.join(file), text).unwrap()
    }
    fn conflict(&self) {
        self.git(&["switch", "-c", "feature"]);
        self.write("before", "theirs\n");
        self.git(&["commit", "-am", "other"]);
        self.git(&["switch", "main"]);
        self.write("before", "ours\n");
        self.git(&["commit", "-am", "local"]);
        assert!(!command(&self.path, &["merge", "feature"]).status.success());
    }
}
#[test]
fn r8_independent_staged_unstaged_blocks_and_unusual_rename() {
    let p = Project::new();
    let file = "订单 a.txt";
    p.write(file, "changed\nmiddle\nlast\n");
    p.git(&["add", "--", file]);
    p.write(file, "changed\nmiddle\nlocal\n");
    p.git(&["mv", "--", "before", "-- ★.txt"]);
    let repo = p.repo("");
    let index = p.git(&["show", &format!(":{file}")]);
    let head = p.git(&["show", &format!("HEAD:{file}")]);
    let work = fs::read_to_string(p.path.join(file)).unwrap();
    let staged = diff::hunks(&head, &index).unwrap();
    let local = diff::hunks(&index, &work).unwrap();
    assert_eq!(staged[0].old, 0);
    assert_eq!(local[0].old, 2);
    assert_eq!(diff::select(&index, &local, &[0], false).unwrap(), work);
    let status = repo.status().unwrap();
    let renamed = status
        .entries
        .iter()
        .find(|e| e.path == "-- ★.txt")
        .unwrap();
    assert_eq!(renamed.old.as_deref(), Some("before"));
    assert_eq!(
        repo.blob("", file, 1024).unwrap().unwrap(),
        index.as_bytes()
    );
}
#[test]
fn r8_merge_has_separate_ancestor_ours_theirs_and_no_stage_zero() {
    let p = Project::new();
    p.conflict();
    let repo = p.repo("");
    let e = repo.status().unwrap().entries.pop().unwrap();
    assert_eq!(e.path, "before");
    assert!(e.conflict);
    assert!(repo.blob("", "before", 1024).unwrap().is_none());
    for (stage, wanted) in [(1, "unchanged"), (2, "ours"), (3, "theirs")] {
        assert_eq!(p.git(&["show", &format!(":{stage}:before")]).trim(), wanted)
    }
    assert!(repo.line(&["write-tree"]).is_err());
}
#[test]
fn ws1_nested_repos_and_linked_worktrees_never_fall_back_to_outer_root() {
    let p = Project::new();
    let inner = p.path.join("nested");
    create(&inner);
    git(&inner, &["worktree", "add", "-b", "parallel", "../linked"]);
    fs::write(p.path.join("linked/before"), "linked\n").unwrap();
    git(&p.path.join("linked"), &["add", "before"]);
    let linked = p.repo("linked");
    let nested = p.repo("nested");
    assert_eq!(linked.status().unwrap().branch, "parallel");
    assert_eq!(nested.status().unwrap().branch, "main");
    assert_eq!(linked.at("before").unwrap(), "linked/before");
    assert_eq!(
        linked.blob("", "before", 1000).unwrap().unwrap(),
        b"linked\n"
    );
    assert_eq!(
        nested.blob("", "before", 1000).unwrap().unwrap(),
        b"unchanged\n"
    );
    let sub = p.path.join("nested/plain");
    fs::create_dir(sub).unwrap();
    assert!(Repo::find(&p.grant, "nested/plain").unwrap().is_none());
    assert!(Repo::find(&p.grant, "../nested").is_err());
    assert!(linked.diff(".GiT/config", false).is_err());
    p.sessions.trust("main", &p.grant.ticket, false).unwrap();
    assert!(linked.status().is_err());
}
