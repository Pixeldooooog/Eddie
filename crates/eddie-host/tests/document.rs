use eddie_core::{
    documents::{Mode, Opened},
    workspace::Access,
};
use eddie_host::{documents::Documents, files::operations::Operations, lifecycle::Sessions};
use std::fs;
use tempfile::tempdir;

#[test]
fn ws3_second_window_opens_readonly_until_the_first_releases_the_lease() {
    let d = tempdir().unwrap();
    let root = d.path().join("src");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("order.ts"), "订单🐕\r\n").unwrap();
    let sessions = Sessions::new(d.path().join("data"));
    let ops = Operations::new(d.path().join("private"));
    let documents = Documents::default();
    let grant = |w: &str| {
        let ws = sessions.open(w, 0, vec![root.clone()], false).unwrap();
        sessions
            .grant(w, &ws.roots[0].ticket, Access::Browse)
            .unwrap()
    };
    let a = grant("a");
    let b = grant("b");
    let open = |g| match documents.open(g, "order.ts", Mode::Preview).unwrap() {
        Opened::Text { document } => document,
        _ => panic!("expected text"),
    };
    let first = open(&a);
    assert_eq!(first.text, "订单🐕\r\n");
    let ro = open(&b);
    assert!(ro.lease.is_none());
    assert_eq!(ro.owner.as_deref(), Some("a"));
    let lease = first.lease.unwrap();
    assert!(documents.close(&b, &lease, &ops).is_err());
    documents.mark(&a, &lease, 1, true, &ops).unwrap();
    assert!(ops.protected(&root.canonicalize().unwrap()).unwrap());
    documents.close(&a, &lease, &ops).unwrap();
    assert!(open(&b).lease.is_some());
}

use eddie_core::{commands::Fault, documents::Edit, workspace::Location};
#[test]
fn ws5_save_verify_bom_crlf_repeated_and_conflicts() {
    for single in [false, true] {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("source");
        fs::create_dir(&dir).unwrap();
        let path = dir.join("order.ts");
        fs::write(&path, b"\xef\xbb\xbfA\r\n").unwrap();
        let sessions = Sessions::new(temp.path().join("data"));
        let ws = sessions
            .open(
                "a",
                0,
                vec![if single { path.clone() } else { dir.clone() }],
                false,
            )
            .unwrap();
        let ticket = ws.roots[0].ticket.clone();
        sessions.trust("a", &ticket, true).unwrap();
        let grant = sessions.grant("a", &ticket, Access::Edit).unwrap();
        let docs = Documents::default();
        let Opened::Text { document: doc } = docs.open(&grant, "order.ts", Mode::Pinned).unwrap()
        else {
            panic!()
        };
        let ops = Operations::new(temp.path().join("trash"));
        let mut edit = Edit {
            location: Location {
                ticket,
                path: "order.ts".into(),
            },
            disk: doc.disk,
            document_version: 1,
            lease: doc.lease.unwrap(),
            format: doc.format,
            text: "B\r\n".into(),
        };
        assert!(doc.format.bom);
        let saved = docs.save(&grant, &edit).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"\xef\xbb\xbfB\r\n");
        assert!(matches!(docs.save(&grant, &edit), Err(Fault::Changed)));
        edit.disk = saved.disk;
        edit.document_version = 2;
        edit.text = "C\r\n".into();
        edit.disk = docs.save(&grant, &edit).unwrap().disk;
        edit.document_version = 1;
        assert!(matches!(docs.save(&grant, &edit), Err(Fault::Stale)));
        let copy = || docs.save_as(&grant, "new.ts", &edit.text, edit.format, &ops);
        if single {
            assert_eq!(copy(), Err(Fault::Denied))
        } else {
            copy().unwrap();
            assert!(copy().is_err());
            assert_eq!(fs::read(dir.join("new.ts")).unwrap(), b"\xef\xbb\xbfC\r\n");
        }
        edit.document_version = 3;
        fs::write(&path, b"\xef\xbb\xbfD\r\n").unwrap();
        assert!(matches!(docs.save(&grant, &edit), Err(Fault::Changed)));
        assert_eq!(fs::read(&path).unwrap(), b"\xef\xbb\xbfD\r\n");
        fs::remove_file(&path).unwrap();
        assert!(docs.save(&grant, &edit).is_err());
        assert!(!path.exists());
        sessions.remove("a");
        assert!(matches!(docs.save(&grant, &edit), Err(Fault::Expired)));
    }
}
