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

use eddie_core::commands::{Fault, Result};
use eddie_host::{
    files::operations::Operations,
    git::{Action, Edit, Service},
};
use serde_json::Value;

struct Editing {
    p: Project,
    ops: Operations,
    service: Service,
}
impl Editing {
    fn new() -> Self {
        let p = Project::new();
        let ops = Operations::new(p.path.join("trash"));
        Self {
            p,
            ops,
            service: Service::default(),
        }
    }
    fn call(&self, query: Action) -> Result<Value> {
        self.service.run(
            &self.p.grant,
            &self.ops,
            Edit {
                ticket: self.p.grant.ticket.clone(),
                repo: String::new(),
                query,
            },
        )
    }
    fn apply(&self, view: &Value, chosen: &[usize]) -> Result<Value> {
        self.call(Action::Apply {
            id: view["id"].as_str().unwrap().into(),
            chosen: chosen.to_vec(),
        })
    }
    fn stage(&self, path: &str, unstage: bool) -> Result<Value> {
        self.call(Action::Stage {
            path: path.into(),
            unstage,
        })
    }
    fn commit(&self) -> Result<Value> {
        self.call(Action::Commit {
            message: "确认的提交\n\nOnly the selected changes".into(),
            name: "Fixture".into(),
            email: "person@example.invalid".into(),
        })
    }
}

#[test]
fn r8_log_blame_and_branch_names_are_data() {
    let p = Project::new();
    let r = p.repo("");
    let log = r.history(Some("订单 a.txt"), 0).unwrap();
    let row = r.blame("订单 a.txt", 2).unwrap();
    assert_eq!(row.commit.hash, log[0].hash);
    assert_eq!(row.commit.author, "Fixture");
    assert!(r.detail(&row.commit.hash).unwrap().contains("+middle"));
    assert!(r.detail("--output=x").is_err());
    assert!(r.branches().unwrap()[0].current);
}
#[test]
fn r8_review_partial_stage_unstage_and_commit_frozen_index() {
    let e = Editing::new();
    let p = &e.p;
    let file = "订单 a.txt";
    p.write(file, "new\nmiddle\nlocal\n");
    let view = e.stage(file, false).unwrap();
    assert_eq!(view["hunks"].as_array().unwrap().len(), 2);
    e.apply(&view, &[0]).unwrap();
    assert_eq!(e.apply(&view, &[0]), Err(Fault::Stale));
    assert_eq!(p.git(&["show", &format!(":{file}")]), "new\nmiddle\nlast\n");
    e.apply(&e.stage(file, false).unwrap(), &[0]).unwrap();
    e.apply(&e.stage(file, true).unwrap(), &[1]).unwrap();
    let approved = e.commit().unwrap();
    assert_eq!(approved["files"], serde_json::json!([file]));
    assert!(!approved["diff"].as_str().unwrap().contains("+local"));
    p.write("before", "raced\n");
    p.git(&["add", "before"]);
    assert_eq!(e.apply(&approved, &[]), Err(Fault::Changed));
    assert_eq!(p.git(&["rev-list", "--count", "HEAD"]).trim(), "1");
    p.git(&["restore", "--staged", "before"]);
    let id = e.apply(&e.commit().unwrap(), &[]).unwrap();
    assert_eq!(p.git(&["rev-parse", "HEAD"]).trim(), id.as_str().unwrap());
    assert_eq!(
        p.git(&["show", &format!("HEAD:{file}")]),
        "new\nmiddle\nlast\n"
    );
    assert_eq!(p.git(&["show", "HEAD:before"]), "unchanged\n");
    assert_eq!(
        fs::read_to_string(p.path.join(file)).unwrap(),
        "new\nmiddle\nlocal\n"
    );
    assert!(!p.path.join(".git/index.lock").exists());
}
#[test]
fn r8_new_deleted_changed_busy_and_preexisting_lock() {
    let e = Editing::new();
    let p = &e.p;
    p.write("--选项", "一\n");
    let v = e.stage("--选项", false).unwrap();
    p.write("--选项", "二\n");
    assert_eq!(e.apply(&v, &[]), Err(Fault::Changed));
    let v = e.stage("--选项", false).unwrap();
    p.write(".git/index.lock", "other");
    assert_eq!(e.apply(&v, &[]), Err(Fault::Busy));
    assert_eq!(
        fs::read_to_string(p.path.join(".git/index.lock")).unwrap(),
        "other"
    );
    fs::remove_file(p.path.join(".git/index.lock")).unwrap();
    e.apply(&e.stage("--选项", false).unwrap(), &[]).unwrap();
    assert_eq!(p.git(&["show", ":--选项"]), "二\n");
    e.apply(&e.stage("--选项", true).unwrap(), &[]).unwrap();
    fs::remove_file(p.path.join("before")).unwrap();
    e.apply(&e.stage("before", false).unwrap(), &[]).unwrap();
    assert!(p.repo("").blob("", "before", 1024).unwrap().is_none());
    e.apply(&e.stage("before", true).unwrap(), &[]).unwrap();
    assert!(!p.path.join("before").exists());
}
#[test]
fn r8_conflict_resolution_requires_saved_result_and_keeps_both_parents() {
    let e = Editing::new();
    let p = &e.p;
    p.conflict();
    let sides = p.repo("").conflict("before").unwrap();
    assert_eq!(sides["theirs"], "theirs\n");
    assert_eq!(e.stage("before", false), Err(Fault::GitMarkers));
    p.write("before", "both\n");
    e.ops.mark(&p.grant, "before", true).unwrap();
    assert_eq!(e.stage("before", false), Err(Fault::Conflict));
    e.ops.mark(&p.grant, "before", false).unwrap();
    e.apply(&e.stage("before", false).unwrap(), &[]).unwrap();
    assert!(p.git(&["ls-files", "-u"]).is_empty());
    e.apply(&e.commit().unwrap(), &[]).unwrap();
    assert_eq!(
        p.git(&["rev-list", "--parents", "-n1", "HEAD"])
            .split_whitespace()
            .count(),
        3
    );
}
#[test]
fn r8_switch_protects_dirty_files_ignored_targets_and_occupied_worktrees() {
    let e = Editing::new();
    let p = &e.p;
    p.git(&["switch", "-c", "feature"]);
    p.write("ignored", "tracked");
    p.git(&["add", "ignored"]);
    p.git(&["commit", "-m", "file"]);
    p.git(&["switch", "main"]);
    let switch = || {
        e.call(Action::Switch {
            name: "feature".into(),
        })
    };
    p.write(".git/info/exclude", "ignored\n");
    p.write("ignored", "mine");
    assert_eq!(switch(), Err(Fault::GitDirty));
    fs::remove_file(p.path.join("ignored")).unwrap();
    let plan = switch().unwrap();
    e.ops.mark(&p.grant, "before", true).unwrap();
    assert_eq!(e.apply(&plan, &[]), Err(Fault::GitDirty));
    e.ops.mark(&p.grant, "before", false).unwrap();
    e.apply(&switch().unwrap(), &[]).unwrap();
    assert_eq!(p.repo("").status().unwrap().branch, "feature");
    p.git(&["worktree", "add", "../other", "main"]);
    assert_eq!(
        e.call(Action::Switch {
            name: "main".into()
        }),
        Err(Fault::Stale)
    );
    p.git(&["config", "commit.gpgsign", "true"]);
    assert_eq!(e.commit(), Err(Fault::GitUnsupported));
}
