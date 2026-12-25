use eddie_core::{
    changes::{Binding, Intent, Journal, Phase},
    commands::Fault,
    documents::{Mode, Opened},
    workspace::Access,
};
use eddie_host::{
    changes::Batch,
    documents::Documents,
    files::operations::Operations,
    lifecycle::{Grant, Sessions},
};
use std::{fs, os::unix::fs::symlink, path::PathBuf};
use tempfile::{tempdir, TempDir};

struct Project {
    _base: TempDir,
    dir: PathBuf,
    grant: Grant,
    docs: Documents,
    ops: Operations,
}
impl Project {
    fn new() -> Self {
        let base = tempdir().unwrap();
        let dir = base.path().join("project");
        fs::create_dir_all(dir.join("src")).unwrap();
        for i in 0..10 {
            fs::write(dir.join(format!("src/{i}")), format!("before {i}\n")).unwrap();
        }
        let sessions = Sessions::new(base.path().join("data"));
        let ws = sessions.open("one", 0, vec![dir.clone()], false).unwrap();
        let t = &ws.roots[0].ticket;
        sessions.trust("one", t, true).unwrap();
        let grant = sessions.grant("one", t, Access::Edit).unwrap();
        let ops = Operations::new(base.path().join("trash"));
        Self {
            _base: base,
            dir,
            grant,
            docs: Documents::default(),
            ops,
        }
    }
    fn intent(&self, i: usize) -> Intent {
        let path = format!("src/{i}");
        let Opened::Text { document } = self.docs.open(&self.grant, &path, Mode::ReadOnly).unwrap()
        else {
            panic!()
        };
        Intent {
            path,
            disk: document.disk,
            format: document.format,
            text: format!("after {i}\n"),
        }
    }
    fn prepare(&self, n: usize) -> Batch {
        Batch::prepare(&self.grant, (0..n).map(|i| self.intent(i)).collect()).unwrap()
    }
    fn read(&self, n: usize) -> String {
        fs::read_to_string(self.dir.join(format!("src/{n}"))).unwrap()
    }
}
#[test]
fn rv3_external_writer_and_dirty_editor_stop_the_entire_preflight() {
    let p = Project::new();
    let Opened::Text { document } = p.docs.open(&p.grant, "src/1", Mode::Pinned).unwrap() else {
        panic!()
    };
    let lease = document.lease.unwrap();
    let binding = Binding {
        path: "src/1".into(),
        lease: lease.clone(),
        version: 4,
    };
    let plan = p.prepare(2);
    p.docs.mark(&p.grant, &lease, 4, true, &p.ops).unwrap();
    assert!(matches!(
        plan.apply(
            &p.grant,
            &p.docs,
            &p.ops,
            std::slice::from_ref(&binding),
            |_| panic!()
        ),
        Err(Fault::Conflict)
    ));
    let plan = p.prepare(2);
    assert!(std::process::Command::new("/bin/sh")
        .env_clear()
        .current_dir(&p.dir)
        .args(["-c", "printf 'external CLI' > src/1"])
        .status()
        .unwrap()
        .success());
    assert!(matches!(
        plan.apply(&p.grant, &p.docs, &p.ops, &[binding], |_| panic!()),
        Err(Fault::Conflict)
    ));
    assert_eq!(p.read(0), "before 0\n");
    assert_eq!(p.read(1), "external CLI");
}
#[test]
fn rv3_directory_replaced_even_with_the_same_file_and_link_escape_are_denied() {
    let p = Project::new();
    let plan = p.prepare(2);
    fs::rename(p.dir.join("src"), p.dir.join("old")).unwrap();
    fs::create_dir(p.dir.join("src")).unwrap();
    for name in ["0", "1"] {
        fs::rename(p.dir.join("old").join(name), p.dir.join("src").join(name)).unwrap()
    }
    assert!(plan
        .apply(&p.grant, &p.docs, &p.ops, &[], |_| panic!())
        .is_err());
    let plan = p.prepare(2);
    fs::rename(p.dir.join("src"), p.dir.join("another")).unwrap();
    symlink(p.dir.join("another"), p.dir.join("src")).unwrap();
    assert!(plan
        .apply(&p.grant, &p.docs, &p.ops, &[], |_| panic!())
        .is_err());
    assert_eq!(p.read(0), "before 0\n");
}
#[test]
fn rv4_fifth_write_conflicts_after_preflight_and_never_runs_the_rest() {
    let p = Project::new();
    let plan = p.prepare(10);
    let journal = p._base.path().join("private/write.json");
    let receipt = plan
        .apply(&p.grant, &p.docs, &p.ops, &[], |j| {
            eddie_host::local::store(&journal, j)?;
            if j.entries[4].phase == Phase::Writing {
                fs::write(p.dir.join("src/4"), "external update").unwrap()
            }
            Ok(())
        })
        .unwrap();
    assert!(!receipt.complete);
    let stored: Journal = eddie_host::local::load(&journal, 1024 * 1024)
        .unwrap()
        .unwrap();
    assert!(stored.entries[..4]
        .iter()
        .all(|e| e.phase == Phase::Applied));
    assert_eq!(stored.entries[4].phase, Phase::Conflict);
    assert!(stored.entries[5..]
        .iter()
        .all(|e| e.phase == Phase::Pending));
    assert_eq!(p.read(3), "after 3\n");
    assert_eq!(p.read(4), "external update");
    assert_eq!(p.read(5), "before 5\n");
    fs::write(p.dir.join("src/1"), "new edit before undo").unwrap();
    assert!(matches!(
        Batch::undo(&p.grant, &stored, &["src/0".into(), "src/1".into()]),
        Err(Fault::Conflict)
    ));
    assert_eq!(p.read(0), "after 0\n");
    Batch::undo(&p.grant, &stored, &["src/0".into()])
        .unwrap()
        .apply(&p.grant, &p.docs, &p.ops, &[], |_| Ok(()))
        .unwrap();
    assert_eq!(p.read(0), "before 0\n");
    assert_eq!(p.read(1), "new edit before undo");
}
#[test]
fn rv4_lost_log_stops_writing_and_reports_uncertainty() {
    let p = Project::new();
    let outcome = p
        .prepare(2)
        .apply(&p.grant, &p.docs, &p.ops, &[], |j| {
            if j.entries[0].phase == Phase::Applied {
                Err(Fault::Incomplete)
            } else {
                Ok(())
            }
        })
        .unwrap();
    assert!(!outcome.complete);
    assert_eq!(outcome.entries[0].phase, Phase::Uncertain);
    assert_eq!(p.read(1), "before 1\n");
}
