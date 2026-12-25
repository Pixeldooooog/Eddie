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
