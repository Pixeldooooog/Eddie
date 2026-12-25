use eddie_core::{commands::Fault, workspace::Access};
use eddie_host::lifecycle::Sessions;
use std::{fs, os::unix::fs::symlink};
use tempfile::tempdir;
#[test]
fn ws1_ws7_reopen_does_not_restore_trust_and_switch_revokes_old_jobs() {
    let base = tempdir().unwrap();
    let path = base.path().join("work");
    fs::create_dir(&path).unwrap();
    let data = base.path().join("state");
    let hub = Sessions::new(data.clone());
    let workspace = hub.open("a", 0, vec![path.clone()], false).unwrap();
    let ticket = &workspace.roots[0].ticket;
    assert!(hub.grant("b", ticket, Access::Browse).is_err());
    hub.trust("a", ticket, true).unwrap();
    let grant = hub.grant("a", ticket, Access::Execute).unwrap();
    assert!(grant.guard(Access::Edit).is_err());
    let recent = hub.recent().unwrap();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].id, workspace.id);
    assert!(hub.close("a", 0).is_err());
    assert!(!grant.cancelled());
    hub.close("a", 1).unwrap();
    assert!(grant.cancelled());
    assert_eq!(grant.check(), Err(Fault::Expired));
    let restarted = Sessions::new(data);
    let restored = restarted.reopen("a", 0, &workspace.id).unwrap();
    assert!(!restored.roots[0].trusted);
    assert!(restarted.grant("a", ticket, Access::Browse).is_err());
    fs::rename(&path, base.path().join("moved")).unwrap();
    fs::create_dir(&path).unwrap();
    assert_eq!(
        restarted.reopen("a", 1, &workspace.id).err(),
        Some(Fault::Changed)
    );
    assert_eq!(restarted.current("a").unwrap().generation, 1);
}
#[test]
fn ws1_single_file_has_no_siblings_and_aliases_do_not_extend_scope() {
    let base = tempdir().unwrap();
    let dir = base.path().join("root");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("main.ts");
    fs::write(&path, "x").unwrap();
    fs::write(dir.join("other"), "z").unwrap();
    symlink(base.path(), dir.join("exit")).unwrap();
    let hub = Sessions::new(base.path().join("data"));
    let state = hub.open("a", 0, vec![path], false).unwrap();
    let file = hub
        .grant("a", &state.roots[0].ticket, Access::Browse)
        .unwrap();
    assert!(file.boundary.file("main.ts").is_ok());
    assert!(file.boundary.dir("").is_err());
    assert!(file.boundary.file("other").is_err());
    let state = hub.open("a", 1, vec![dir], true).unwrap();
    assert!(file.cancelled());
    let root = hub
        .grant("a", &state.roots[1].ticket, Access::Browse)
        .unwrap();
    assert!(root.boundary.dir("exit").is_err());
    assert!(root.boundary.file("exit/root/other").is_err());
}
#[test]
fn ws4_invalid_local_history_is_preserved() {
    let base = tempdir().unwrap();
    let data = base.path().join("private");
    fs::create_dir(&data).unwrap();
    fs::write(data.join("recent.json"), "unknown").unwrap();
    let hub = Sessions::new(data.clone());
    hub.open("a", 0, vec![base.path().to_owned()], false)
        .unwrap();
    assert_eq!(hub.recent().err(), Some(Fault::Unsupported));
    assert_eq!(
        fs::read_to_string(data.join("recent.json")).unwrap(),
        "unknown"
    );
}
