use eddie_core::{files::Observe, workspace::Access};
use eddie_host::{
    boundary::{Boundary, Identity},
    files::watch::{revision, Watch},
    lifecycle::Sessions,
};
use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
};
use tempfile::tempdir;

#[test]
fn ws2_permissions_links_case_and_moves_have_stable_identity() {
    let d = tempdir().unwrap();
    fs::write(d.path().join("Example.ts"), "a").unwrap();
    fs::create_dir(d.path().join("private")).unwrap();
    symlink(d.path(), d.path().join("private/loop")).unwrap();
    let b = Boundary::select(d.path()).unwrap();
    assert!(b.dir("private/loop").is_err());
    let fid = |path: &str| {
        b.file(path)
            .ok()
            .map(|f| Identity::from(&f.metadata().unwrap()))
    };
    let old = fid("Example.ts").unwrap();
    if let Some(alias) = fid("example.ts") {
        assert_eq!(alias, old)
    }
    fs::rename(
        d.path().join("Example.ts"),
        d.path().join("private/file.ts"),
    )
    .unwrap();
    assert_eq!(fid("private/file.ts"), Some(old));
    fs::set_permissions(d.path().join("private"), fs::Permissions::from_mode(0o000)).unwrap();
    let denied = b.dir("private").is_err();
    fs::set_permissions(d.path().join("private"), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(denied);
}
#[test]
fn ws1_ws2_equal_root_names_are_isolated_and_watch_gaps_rescan() {
    let d = tempdir().unwrap();
    let paths = [d.path().join("a/src"), d.path().join("b/src")];
    for path in &paths {
        fs::create_dir_all(path).unwrap()
    }
    let sessions = Sessions::new(d.path().join("data"));
    let state = sessions.open("main", 0, paths.to_vec(), false).unwrap();
    assert_eq!(state.roots[0].name, state.roots[1].name);
    assert_ne!(state.roots[0].ticket.root, state.roots[1].ticket.root);
    let grant = sessions
        .grant("main", &state.roots[0].ticket, Access::Browse)
        .unwrap();
    let watch = Watch::default();
    let known = vec![Observe {
        path: String::new(),
        revision: revision(&grant.boundary.dir("").unwrap()).unwrap(),
    }];
    let first = watch.poll(&grant, &known, 0).unwrap();
    assert!(!first.overflow && first.changed.is_empty());
    fs::write(paths[1].join("x"), "x").unwrap();
    let second = watch.poll(&grant, &known, first.sequence).unwrap();
    assert!(second.changed.is_empty());
    fs::write(paths[0].join("x"), "x").unwrap();
    let third = watch.poll(&grant, &known, second.sequence).unwrap();
    assert_eq!(third.changed, vec![""]);
    assert!(watch.poll(&grant, &known, first.sequence).unwrap().overflow);
    assert!(watch
        .poll(&grant, &vec![known[0].clone(); 129], third.sequence)
        .is_err());
}

#[test]
fn ws2_visible_pages_sort_naturally_and_reject_obsolete_continuation() {
    use eddie_core::{
        files::{Listing, Visibility},
        workspace::Location,
    };
    use eddie_host::files::directory::Directories;
    let d = tempdir().unwrap();
    let root = d.path().join("project");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::create_dir_all(root.join("ignored")).unwrap();
    fs::write(root.join(".gitignore"), "ignored/\n*.tmp\n!kept.tmp\n").unwrap();
    fs::write(root.join("skipped.tmp"), "a").unwrap();
    fs::write(root.join("kept.tmp"), "a").unwrap();
    for i in 0..280 {
        fs::write(root.join(format!("file{i}")), b"").unwrap()
    }
    let sessions = Sessions::new(d.path().join("data"));
    let ws = sessions.open("main", 0, vec![root.clone()], false).unwrap();
    let ticket = ws.roots[0].ticket.clone();
    let grant = sessions.grant("main", &ticket, Access::Browse).unwrap();
    let mut q = Listing {
        location: Location {
            ticket,
            path: String::new(),
        },
        visibility: Visibility::default(),
        offset: 0,
        revision: None,
        reverse: false,
    };
    let service = Directories::default();
    let page = service.page(&grant, &q).unwrap();
    assert_eq!(page.total, 282);
    assert_eq!(page.entries.len(), 256);
    assert_eq!(page.entries[0].name, "sub");
    assert_eq!(page.entries[11].name, "file10");
    assert_eq!(service.count().unwrap(), (1, 282));
    q.offset = 256;
    q.revision = Some(page.revision);
    let last = service.page(&grant, &q).unwrap();
    assert_eq!(last.entries.last().unwrap().name, "kept.tmp");
    fs::write(root.join("new"), "").unwrap();
    assert!(matches!(
        service.page(&grant, &q),
        Err(eddie_core::commands::Fault::Changed)
    ));
    q.offset = 0;
    q.visibility.ignored = true;
    let visible = service.page(&grant, &q).unwrap();
    assert_eq!(visible.total, 285);
    assert_eq!(visible.entries[0].name, "ignored");
    service.clear(&grant.ticket.token).unwrap();
    assert_eq!(service.count().unwrap(), (0, 0));
}
