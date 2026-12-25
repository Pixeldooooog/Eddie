use eddie_core::{commands::Fault, files::Visibility, workspace::Access};
use eddie_host::{
    lifecycle::{Grant, Sessions},
    search::{scan, Mode, Query},
};
use std::{
    fs,
    path::Path,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};
use tempfile::tempdir;

fn grant(base: &Path, name: &str) -> Grant {
    let hub = Sessions::new(base.join("data"));
    let ws = hub.open("w", 0, vec![base.join(name)], false).unwrap();
    hub.grant("w", &ws.roots[0].ticket, Access::Browse).unwrap()
}
fn query(term: &str) -> Query {
    Query {
        id: "request-1".into(),
        term: term.into(),
        mode: Mode::Text,
        pattern: true,
        case_sensitive: true,
        visibility: Visibility::default(),
        path: String::new(),
        limit: 1000,
        buffers: Default::default(),
    }
}

#[test]
fn ws2_s2_regex_counts_and_stops_at_budget() {
    let d = tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built=Command::new("bun").current_dir(root)
  .args(["-e","import {generate} from './benchmarks/fixtures/generate.ts'; generate(process.argv[1],'S2')"])
  .arg(d.path()).status().unwrap();
    assert!(built.success());
    let grant = grant(d.path(), "S2");
    let cancel = AtomicBool::default();
    let mut q = query("EDDIE_N[E]{2}DLE");
    let mut hits = vec![];
    let result = scan(&grant, &q, &cancel, |h| {
        hits.push(h);
        Ok(())
    })
    .unwrap();
    assert_eq!(hits.len(), 25);
    assert_eq!(result.scanned, 10000);
    assert!(!result.truncated);
    q.limit = 2;
    let limited = scan(&grant, &q, &cancel, |_| Ok(())).unwrap();
    assert!(limited.truncated && limited.scanned < 10000);
}

#[test]
fn ws4_overlay_utf16_invalid_pattern_ignored_binary_and_cancel() {
    let d = tempdir().unwrap();
    fs::create_dir_all(d.path().join("src/logs")).unwrap();
    for (file, bytes) in [
        (".gitignore", "logs/\n"),
        ("logs/debug", "MATCH"),
        ("a", "disk"),
        ("b", "MATCH\0"),
    ] {
        fs::write(d.path().join("src").join(file), bytes).unwrap();
    }
    let g = grant(d.path(), "src");
    let mut q = query("MATCH");
    let cancel = AtomicBool::default();
    q.buffers.insert("a".into(), "中文🐕MATCH\r\n".into());
    let mut hits = Vec::new();
    let result = scan(&g, &q, &cancel, |hit| {
        hits.push(hit);
        Ok(())
    })
    .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].column, 4);
    assert_eq!(hits[0].source, "buffer");
    assert_eq!(result.skipped, 1);
    q.visibility.ignored = true;
    let mut count = 0;
    assert_eq!(
        scan(&g, &q, &cancel, |_| {
            count += 1;
            cancel.store(true, Ordering::Release);
            Ok(())
        })
        .err(),
        Some(Fault::Cancelled)
    );
    assert_eq!(count, 1);
    cancel.store(false, Ordering::Release);
    q.term = "[".into();
    assert_eq!(
        scan(&g, &q, &cancel, |_| Ok(())).err(),
        Some(Fault::Invalid)
    );
}

#[test]
fn ws4_batches_bind_to_a_root_and_can_cancel_while_the_producer_is_blocked() {
    use eddie_host::search::Searches;
    let d = tempdir().unwrap();
    fs::create_dir(d.path().join("app")).unwrap();
    fs::write(d.path().join("app/a.ts"), "x".repeat(9999)).unwrap();
    let g = grant(d.path(), "app");
    let service = Searches::default();
    let mut q = query("x");
    q.limit = 9999;
    let id = q.id.clone();
    service.start(g.clone(), q).unwrap();
    let first = service.next(&g, &id).unwrap();
    assert_eq!(first.query, id);
    service.cancel(&g, &id).unwrap();
    assert_eq!(service.next(&g, &id).err(), Some(Fault::Cancelled));
    let mut q = query("a.ts");
    q.mode = Mode::Files;
    service.start(g.clone(), q).unwrap();
    let mut hits = vec![];
    loop {
        let next = service.next(&g, &id).unwrap();
        hits.extend(next.hits);
        if next.done {
            break;
        }
    }
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "a.ts");
}
