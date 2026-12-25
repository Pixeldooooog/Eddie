use eddie_core::workspace::Access;
use eddie_host::{git::Repo, lifecycle::Sessions};
use std::{fs, process::Command};
use tempfile::tempdir;
#[test]
fn rv1_split_head_index_worktree_rename_and_untracked_without_touching_index() {
    let d = tempdir().unwrap();
    let path = d.path().join("repo");
    fs::create_dir(&path).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("/usr/bin/git")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .current_dir(&path)
            .args([
                "-c",
                "user.name=Synthetic",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git fixture command failed");
    };
    git(&["init", "-b", "main"]);
    fs::write(path.join("订单 a.ts"), "HEAD\n").unwrap();
    fs::write(path.join("before"), "Original\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-m", "base"]);
    git(&["mv", "before", "after name"]);
    fs::write(path.join("订单 a.ts"), "staged\n").unwrap();
    git(&["add", "订单 a.ts"]);
    fs::write(path.join("订单 a.ts"), "worktree\n").unwrap();
    fs::write(path.join("--odd name"), "unique\n").unwrap();
    let index = fs::read(path.join(".git/index")).unwrap();
    let s = Sessions::new(d.path().join("state"));
    let ws = s.open("a", 0, vec![path.clone()], false).unwrap();
    let t = &ws.roots[0].ticket;
    assert!(Repo::find(&s.grant("a", t, Access::Browse).unwrap(), "").is_err());
    s.trust("a", t, true).unwrap();
    let repo = Repo::find(&s.grant("a", t, Access::Execute).unwrap(), "")
        .unwrap()
        .unwrap();
    let result = repo.status().unwrap();
    assert_eq!(result.branch, "main");
    assert!(result.head.is_some());
    assert_eq!(result.entries.len(), 3);
    let find = |name: &str| result.entries.iter().find(|v| v.path == name).unwrap();
    assert_eq!(find("after name").old.as_deref(), Some("before"));
    assert_eq!(find("--odd name").work, "?");
    let file = find("订单 a.ts");
    assert_eq!((&*file.index, &*file.work), ("M", "M"));
    let staged = repo.diff(&file.path, true).unwrap();
    let current = repo.diff(&file.path, false).unwrap();
    assert!(staged.contains("-HEAD\n+staged") && current.contains("-staged\n+worktree"));
    assert_eq!(
        repo.blob("", &file.path, 1000).unwrap().unwrap(),
        b"staged\n"
    );
    assert_eq!(
        repo.blob("HEAD", &file.path, 1000).unwrap().unwrap(),
        b"HEAD\n"
    );
    assert_eq!(fs::read(path.join(".git/index")).unwrap(), index);
    assert!(repo.diff("../x", true).is_err());
}
