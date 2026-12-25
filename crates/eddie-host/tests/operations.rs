use eddie_core::{commands::Fault, workspace::Access};
use eddie_host::{
    boundary::Identity,
    files::operations::{Operation, Operations},
    lifecycle::Sessions,
};
use std::fs;
use tempfile::tempdir;
#[test]
fn ws8_moves_require_current_identity_clean_descendants_and_recyclability() {
    let d = tempdir().unwrap();
    let root = d.path().join("work");
    fs::create_dir(&root).unwrap();
    let s = Sessions::new(d.path().join("data"));
    let w = s.open("w", 0, vec![root.clone()], false).unwrap();
    let t = &w.roots[0].ticket;
    s.trust("w", t, true).unwrap();
    let grant = s.grant("w", t, Access::Edit).unwrap();
    let trash = d.path().canonicalize().unwrap().join("trash");
    let op = Operations::new(trash.clone());
    let create = |name: &str, dir| {
        op.apply(
            &grant,
            Operation::Create {
                path: name.into(),
                directory: dir,
            },
        )
    };
    create("a", true).unwrap();
    create("a/x", false).unwrap();
    create("b", true).unwrap();
    assert_eq!(create("a/x", false), Err(Fault::Changed));
    let id = Identity::from(&fs::metadata(root.join("a")).unwrap()).key();
    let rename = |to: &str| {
        op.apply(
            &grant,
            Operation::Move {
                path: "a".into(),
                to: to.into(),
                directory: true,
                id: id.clone(),
            },
        )
    };
    op.mark(&grant, "a/x", true).unwrap();
    assert_eq!(rename("b/t"), Err(Fault::Busy));
    op.mark(&grant, "a/x", false).unwrap();
    assert!(rename("b").is_err());
    assert!(rename("../escape").is_err());
    rename("b/t").unwrap();
    let recycle = || {
        op.apply(
            &grant,
            Operation::Trash {
                path: "b/t".into(),
                directory: true,
                id: id.clone(),
            },
        )
    };
    assert_eq!(recycle(), Err(Fault::Unavailable));
    assert!(root.join("b/t/x").exists());
    fs::create_dir(&trash).unwrap();
    recycle().unwrap();
    assert!(trash.join("t/x").exists());
    assert!(!root.join("b/t").exists());
}
