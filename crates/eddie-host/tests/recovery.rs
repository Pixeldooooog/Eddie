use eddie_core::{
    commands::Fault,
    documents::{Edit, Mode, Opened},
    workspace::{Access, Location},
};
use eddie_host::{documents::Documents, lifecycle::Sessions, recovery::Store};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

fn exercise(dir: &Path) {
    let src = dir.join("src");
    let store = Store::new(dir.join("db"));
    let sessions = Sessions::new(dir.join("local"));
    let docs = Documents::default();
    let ws = sessions.open("a", 0, vec![src], false).unwrap();
    let ticket = ws.roots[0].ticket.clone();
    sessions.trust("a", &ticket, true).unwrap();
    let g = sessions.grant("a", &ticket, Access::Edit).unwrap();
    let Opened::Text { document: d } = docs.open(&g, "one.ts", Mode::Pinned).unwrap() else {
        panic!()
    };
    let mut edit = Edit {
        location: Location {
            ticket: ticket.clone(),
            path: "one.ts".into(),
        },
        disk: d.disk,
        lease: d.lease.unwrap(),
        format: d.format,
        document_version: 1,
        text: "恢复 A\r\n".into(),
    };
    let a = docs.checkpoint(&g, &store, edit.clone()).unwrap();
    let mut b = edit.clone();
    b.document_version = 2;
    b.text = "恢复 B\r\n🍎".into();
    let ack = docs.checkpoint(&g, &store, b.clone()).unwrap();
    assert_eq!(ack.id, a.id);
    assert_eq!(
        docs.checkpoint(&g, &store, edit.clone()).err(),
        Some(Fault::Stale)
    );
    b.text.push('!');
    assert_eq!(docs.checkpoint(&g, &store, b).err(), Some(Fault::Stale));
    let mut list = store.list(Some(&ticket.root)).unwrap();
    assert_eq!(list.len(), 1);
    docs.hide_live(&mut list).unwrap();
    assert!(list.is_empty());
    edit.lease.push('0');
    assert_eq!(
        docs.checkpoint(&g, &store, edit).err(),
        Some(Fault::Expired)
    );
    // A real SQLite transaction exits before COMMIT. No normal connection teardown.
    let db = rusqlite::Connection::open(dir.join("db/recovery.sqlite3")).unwrap();
    db.execute_batch("BEGIN IMMEDIATE; DELETE FROM drafts;")
        .unwrap();
    std::process::exit(72);
}

#[test]
fn ws5_crash_before_commit_keeps_last_ack_and_never_replays_it() {
    const CHILD: &str = "EDDIE_SYNTHETIC_RECOVERY";
    if let Some(path) = std::env::var_os(CHILD) {
        exercise(Path::new(&path));
    }
    let dir = tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("one.ts"), "original").unwrap();
    let rc = Command::new(std::env::current_exe().unwrap())
        .env(CHILD, dir.path())
        .args([
            "--exact",
            "ws5_crash_before_commit_keeps_last_ack_and_never_replays_it",
        ])
        .status()
        .unwrap();
    assert_eq!(rc.code(), Some(72));
    fs::write(src.join("one.ts"), "external").unwrap();
    let store = Store::new(dir.path().join("db"));
    let rec = store.list(None).unwrap().pop().unwrap();
    assert_eq!(rec.document_version, 2);
    assert_eq!(store.get(&rec.id).unwrap().text, "恢复 B\r\n🍎");
    assert_eq!(fs::read_to_string(src.join("one.ts")).unwrap(), "external");
    assert!(store.remove(&rec.root, &rec.id, 1, true).is_err());
    assert!(store.remove("other", &rec.id, 2, true).is_err());
    store
        .remove(&rec.root, &rec.id, rec.document_version, true)
        .unwrap();
    assert!(store.list(None).unwrap().is_empty());
}
#[test]
fn ws5_unknown_or_corrupt_recovery_is_not_reset() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("recovery.sqlite3");
    fs::write(&db, b"bad db").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&db, fs::Permissions::from_mode(0o600)).unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(
        Store::new(dir.path().into()).list(None),
        Err(Fault::Unsupported)
    ));
    assert_eq!(fs::read(db).unwrap(), b"bad db");
}
