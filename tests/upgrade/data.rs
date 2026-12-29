use eddie_core::commands::Fault;
use eddie_host::{lifecycle::Sessions, recovery::Store};
use std::{fs, os::unix::fs::PermissionsExt};
#[test]
fn v1_copy_and_future_formats_preserve_original_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let old = temp.path().join("old");
    let new = temp.path().join("new");
    let original = Store::new(old.clone());
    use eddie_core::{
        documents::{Edit, Mode, Opened},
        workspace::{Access, Location},
    };
    let src = temp.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("a.ts"), "old").unwrap();
    let sessions = Sessions::new(temp.path().join("state"));
    let ticket = sessions
        .open("main", 0, vec![src], false)
        .unwrap()
        .roots
        .remove(0)
        .ticket;
    sessions.trust("main", &ticket, true).unwrap();
    let g = sessions.grant("main", &ticket, Access::Edit).unwrap();
    let docs = eddie_host::documents::Documents::default();
    let Opened::Text { document: d } = docs.open(&g, "a.ts", Mode::Pinned).unwrap() else {
        panic!()
    };
    let ack = docs
        .checkpoint(
            &g,
            &original,
            Edit {
                location: Location {
                    ticket,
                    path: "a.ts".into(),
                },
                format: d.format,
                disk: d.disk,
                lease: d.lease.unwrap(),
                text: "unsaved".into(),
                document_version: 1,
            },
        )
        .unwrap();
    fs::create_dir(&new).unwrap();
    fs::set_permissions(&new, fs::Permissions::from_mode(0o700)).unwrap();
    let source = old.join("recovery.sqlite3");
    let target = new.join("recovery.sqlite3");
    fs::copy(&source, &target).unwrap();
    let copy = Store::new(new.clone());
    assert_eq!(copy.get(&ack.id).unwrap().text, "unsaved");
    rusqlite::Connection::open(&target)
        .unwrap()
        .execute_batch("PRAGMA user_version=99;")
        .unwrap();
    let bytes = fs::read(&target).unwrap();
    assert!(matches!(copy.list(None), Err(Fault::Unsupported)));
    assert_eq!(fs::read(target).unwrap(), bytes);
    assert_eq!(original.get(&ack.id).unwrap().text, "unsaved");
    let history = new.join("recent.json");
    fs::write(&history, br#"{"version":2,"entries":[]}"#).unwrap();
    let s = Sessions::new(new);
    assert!(matches!(s.recent(), Err(Fault::Unsupported)));
    assert_eq!(fs::read(history).unwrap(), br#"{"version":2,"entries":[]}"#);
}
