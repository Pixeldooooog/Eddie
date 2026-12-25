use eddie_core::{
    commands::{Fault, Result},
    workspace::Ticket,
};
use eddie_host::{
    changes::Service, documents::Documents, files::operations::Operations, lifecycle::Sessions,
};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::Command};
use tempfile::{tempdir, TempDir};

struct Project {
    base: TempDir,
    dir: PathBuf,
    changes: Service,
    sessions: Sessions,
    ticket: Ticket,
    docs: Documents,
    ops: Operations,
}
impl Project {
    fn new() -> Self {
        let base = tempdir().unwrap();
        let dir = base.path().join("root");
        fs::create_dir(&dir).unwrap();
        let sessions = Sessions::new(base.path().join("data"));
        let ticket = sessions
            .open("one", 0, vec![dir.clone()], false)
            .unwrap()
            .roots
            .remove(0)
            .ticket;
        sessions.trust("one", &ticket, true).unwrap();
        let ops = Operations::new(base.path().join("trash"));
        let changes = Service::new(base.path().join("records"));
        Self {
            base,
            dir,
            changes,
            sessions,
            ticket,
            docs: Documents::default(),
            ops,
        }
    }
    fn git(&self, args: &[&str]) {
        let result = Command::new("/usr/bin/git")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .current_dir(&self.dir)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success());
    }
    fn run(&self, q: Value) -> Result<Value> {
        self.changes.run(
            &self.sessions,
            "one",
            &self.docs,
            &self.ops,
            serde_json::from_value(json!({"ticket":self.ticket,"query":q})).unwrap(),
        )
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.dir.join(path), text).unwrap()
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap()
    }
    fn start(&self) -> Value {
        self.run(json!({"action":"begin","open":["file","ignore.log"]}))
            .unwrap()["id"]
            .clone()
    }
    fn review(&self, id: &Value, path: &str) -> Value {
        self.run(json!({"action":"compare","id":id,"path":path}))
            .unwrap()
    }
    fn undo_preview(&self, id: &Value, path: &str) -> Value {
        let sample = self.review(id, path);
        assert_eq!(sample["reversible"], true, "{sample}");
        self.run(json!({"action":"revert","id":id,"sample":sample,"blocks":[0]}))
            .unwrap()
    }
    fn confirm(&self, plan: &Value) -> Value {
        let q = json!({"action":"apply","id":plan["id"],"bindings":[],"picks":[{"path":plan["items"][0]["path"],"hunks":[0]}]});
        let value = self.run(q.clone()).unwrap();
        assert_eq!(value["receipt"]["complete"], true);
        assert_eq!(self.run(q), Err(Fault::Stale));
        value["receipt"]["id"].clone()
    }
}
#[test]
fn rv1_saved_preimage_beats_index_preserves_a_and_c_and_undo_is_itself_versioned() {
    let p = Project::new();
    p.git(&["init", "-b", "main"]);
    p.write("file", "original\nB\nanchor\nC");
    p.write("other", "saved\n");
    p.write(".gitignore", "*.log\n");
    p.git(&["add", "."]);
    p.git(&["commit", "-m", "base"]);
    p.write("file", "staged\nB\nanchor\nC");
    p.git(&["add", "file"]);
    p.write("file", "A\nB\nanchor\nC");
    p.write("dirty", "present");
    p.write(".env", "fake-private-value");
    p.write("ignore.log", "fake-ignored-value");
    let index = fs::read(p.dir.join(".git/index")).unwrap();
    let id = p.start();
    let stored = p.read_record(&id);
    assert!(!stored.contains("fake-private-value") && !stored.contains("fake-ignored-value"));
    p.write("file", "A\nB2\nanchor\nC2");
    p.write("other", "new\n");
    let list = p.run(json!({"action":"overview","id":id})).unwrap();
    let lookup = |path: &str| {
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["path"] == path)
            .unwrap()
    };
    assert_eq!(lookup("file")["origin"], "during");
    assert_eq!(lookup("dirty")["origin"], "earlier");
    assert_eq!(lookup(".env")["origin"], "unknown");
    assert_eq!(p.review(&id, "other")["hunks"][0]["removed"], "saved\n");
    let preview = p.undo_preview(&id, "file");
    let receipt = p.confirm(&preview);
    assert_eq!(p.read("file"), "A\nB\nanchor\nC2");
    assert_eq!(fs::read(p.dir.join(".git/index")).unwrap(), index);
    let preview = p
        .run(json!({"action":"undo","id":receipt,"paths":["file"]}))
        .unwrap();
    p.write("file", "newer");
    assert_eq!(p.run(json!({"action":"apply","id":preview["id"],"bindings":[],"picks":[{"path":"file","hunks":[0]}]})),Err(Fault::Conflict));
    assert_eq!(p.read("file"), "newer");
    p.git(&["switch", "-c", "second"]);
    assert_eq!(
        p.run(json!({"action":"overview","id":id})).unwrap()["reset"],
        true
    );
    assert_eq!(
        p.run(json!({"action":"compare","id":id,"path":"file"})),
        Err(Fault::Stale)
    );
}
impl Project {
    fn read_record(&self, id: &Value) -> String {
        fs::read_to_string(
            self.base
                .path()
                .join("records")
                .join(format!("{}.base", id.as_str().unwrap())),
        )
        .unwrap()
    }
}
#[test]
fn rv2_non_git_limited_to_open_paths_and_freezes_at_exit() {
    let p = Project::new();
    p.write("file", "open");
    p.write("unopened", "closed");
    let id = p.start();
    p.write("file", "changed");
    assert_eq!(
        p.run(json!({"action":"compare","id":id,"path":"unopened"})),
        Err(Fault::NoPreimage)
    );
    p.run(json!({"action":"end","id":id})).unwrap();
    assert_eq!(p.review(&id, "file")["reversible"], true);
    p.write("file", "outside");
    assert_eq!(p.review(&id, "file")["reversible"], false);
    let next = p.start();
    p.write("file", "new");
    let preview = p.undo_preview(&next, "file");
    p.start();
    assert_eq!(p.review(&next, "file")["reversible"], false);
    assert_eq!(p.run(json!({"action":"apply","id":preview["id"],"bindings":[],"picks":[{"path":"file","hunks":[0]}]})),Err(Fault::Conflict));
}
#[test]
fn rv3_deleted_text_can_only_be_recreated_when_it_is_still_missing() {
    let p = Project::new();
    p.write("file", "copy\r\n");
    let id = p.start();
    fs::remove_file(p.dir.join("file")).unwrap();
    let preview = p.undo_preview(&id, "file");
    p.write("file", "racing");
    assert!(p.run(json!({"action":"apply","id":preview["id"],"bindings":[],"picks":[{"path":"file","hunks":[0]}]})).is_err());
    assert_eq!(p.read("file"), "racing");
    fs::remove_file(p.dir.join("file")).unwrap();
    let receipt = p.confirm(&p.undo_preview(&id, "file"));
    assert_eq!(p.read("file"), "copy\r\n");
    assert_eq!(
        p.run(json!({"action":"undo","id":receipt,"paths":["file"]})),
        Err(Fault::NoPreimage)
    );
}
