//! The test executable uses a real PTY without invoking a language model or user's shell profile.
use eddie_core::{
    commands::Fault,
    panels::{Insert, Launch, Link, Panel, Provider, Reference, Source},
    workspace::Access,
};
use eddie_host::{
    lifecycle::Sessions,
    panels::{locate, Panels},
};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    thread,
    time::{Duration, Instant},
};
use tempfile::tempdir;

#[test]
fn aw1_to_aw5_real_pty_preserves_target_and_never_adds_return() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("project");
    let script = temp.path().join("echo-agent");
    fs::write(
        &script,
        "#!/bin/sh\n/bin/stty raw -echo\nprintf '\\033[?2004hready'\nexec /bin/cat\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/order.go"), "第一行\n第二行\n").unwrap();
    fs::write(root.join(".env.test"), "SYNTHETIC\n").unwrap();
    let s = Sessions::new(temp.path().join("private"));
    let ws = s.open("test", 0, vec![root.clone()], false).unwrap();
    let ticket = ws.roots[0].ticket.clone();
    let panels = Panels::default();
    let launch = || {
        panels.launch(
            &s,
            "test",
            Launch {
                ticket: ticket.clone(),
                provider: Provider::Custom,
                cols: 120,
                rows: 35,
                cwd: String::new(),
                custom: None,
                resume: false,
            },
            Some(&script),
        )
    };
    assert!(matches!(launch(), Err(Fault::Untrusted)));
    s.trust("test", &ticket, true).unwrap();
    let grant = s.grant("test", &ticket, Access::Execute).unwrap();
    let first = launch().unwrap();
    let other = launch().unwrap();
    let read = |panel: &Panel, end: &[u8]| {
        let start = Instant::now();
        let mut table = Vec::new();
        while start.elapsed() < Duration::from_secs(3) {
            table.extend(panels.pull(&grant, panel).unwrap().data);
            if table.ends_with(end) {
                return table;
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("no complete response")
    };
    for target in [&first, &other] {
        assert_eq!(read(target, b"ready"), b"\x1b[?2004hready");
    }
    let link = Link {
        panel: first.clone(),
        path: "src/order.go".into(),
        line: 1,
        column: 0,
    };
    for _ in 0..100 {
        let hit = locate::resolve(&grant, &link).unwrap();
        assert_eq!(hit.paths, ["src/order.go"]);
        assert_eq!(hit.line, 1);
    }
    assert!(panels.pull(&grant, &first).unwrap().data.is_empty());
    let mut input = Insert {
        panel: first.clone(),
        source: Source::Selection,
        references: vec![Reference {
            path: "src/order.go".into(),
            directory: false,
            start: Some(1),
            end: Some(2),
            disk: None,
        }],
        text: None,
        bracketed: true,
        sensitive: false,
        large: false,
        multiline: false,
    };
    let mut all = Vec::new();
    for text in [None, Some("第一行\n第二行🍎")] {
        input.text = text.map(str::to_owned);
        panels.insert(&grant, &input).unwrap();
        let bytes = read(&first, b"\x1b[201~");
        assert_eq!(
            bytes,
            format!("\x1b[200~{}\x1b[201~", text.unwrap_or("src/order.go:1-2")).into_bytes()
        );
        all.extend(bytes);
    }
    assert_eq!(all.iter().filter(|&&b| b == b'\r').count(), 0);
    // R12 and R28. These same payloads are produced from nonadjacent UI
    // selections in the browser-package test. The second PTY must stay empty.
    let source: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../tool-sources/selection.json")).unwrap();
    for item in source {
        let mut body = item.clone();
        body["panel"] = serde_json::json!(first);
        body["bracketed"] = serde_json::json!(true);
        body["large"] = serde_json::json!(false);
        body["sensitive"] = serde_json::json!(false);
        let mut selected: Insert = serde_json::from_value(body).unwrap();
        panels.insert(&grant, &selected).unwrap();
        let text = item["text"].as_str().unwrap();
        assert_eq!(
            read(&first, b"\x1b[201~"),
            format!("\x1b[200~{text}\x1b[201~").as_bytes()
        );
        assert!(panels.pull(&grant, &other).unwrap().data.is_empty());
        selected.references.push(Reference {
            path: "src/order.go".into(),
            directory: false,
            start: None,
            end: None,
            disk: None,
        });
        assert_eq!(panels.insert(&grant, &selected), Err(Fault::Invalid));
    }
    input.text = Some("one\r".into());
    assert!(panels.insert(&grant, &input).is_err());
    input.text = None;
    input.references[0].path = ".env.test".into();
    assert_eq!(panels.insert(&grant, &input), Err(Fault::Forbidden));
    input.references[0].path = "../escape".into();
    assert!(panels.insert(&grant, &input).is_err());
    input.references[0].path = "src/order.go".into();
    panels.stop(&first).unwrap();
    assert_eq!(panels.insert(&grant, &input), Err(Fault::Stale));
    assert!(panels.pull(&grant, &other).unwrap().data.is_empty());
    panels.stop(&other).unwrap();
}
