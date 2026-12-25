use eddie_core::{commands::Fault, workspace::Access};
use eddie_host::{
    lifecycle::Sessions,
    lsp::{
        peer::{diagnostics_current, Peer},
        uri,
    },
};
use serde_json::json;
use std::{fs, process::Command, time::Duration};
use tempfile::tempdir;

fn server() -> Peer {
    let mut command = Command::new("/usr/bin/python3");
    command
        .env_clear()
        .args(["-I", "-S", "-u", "-c", include_str!("server.py")]);
    Peer::spawn(&mut command).unwrap()
}
#[test]
fn ls4_accept_only_matching_response_and_diagnostics_deny_commands_and_edits() {
    let mut seen = vec![];
    let reply = server()
        .ask(
            "observe",
            json!({"uri":"file:///test"}),
            Duration::from_secs(3),
            || false,
            |event, body| {
                if event == "textDocument/publishDiagnostics" && diagnostics_current(body, 9) {
                    seen.push(body["version"].clone());
                }
            },
        )
        .unwrap();
    assert_eq!(seen, [9]);
    assert_eq!(reply, "正确🍎");
}
#[test]
fn ls3_server_error_crash_malformed_header_limit_and_timeout_are_bounded() {
    for (method, fault) in [
        ("error", Fault::Invalid),
        ("crash", Fault::Unavailable),
        ("oversized", Fault::Limit),
        ("malformed", Fault::Invalid),
        ("sleep", Fault::Timeout),
    ] {
        let budget = if method == "sleep" {
            Duration::from_millis(125)
        } else {
            Duration::from_secs(3)
        };
        let result = server().ask(method, json!({}), budget, || false, |_, _| {});
        assert_eq!(result, Err(fault), "{method}");
    }
    assert_eq!(
        server().ask(
            "sleep",
            json!({}),
            Duration::from_secs(2),
            || true,
            |_, _| {}
        ),
        Err(Fault::Cancelled)
    );
}
#[test]
fn ls5_no_cross_root_links_urls_or_git_metadata() {
    let temp = tempdir().unwrap();
    let roots = ["left", "right"].map(|name| {
        let dir = temp.path().join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("中文 #.rs"), "synthetic").unwrap();
        fs::create_dir(dir.join(".git")).unwrap();
        fs::write(dir.join(".git/index"), "synthetic").unwrap();
        dir
    });
    std::os::unix::fs::symlink(roots[1].join("中文 #.rs"), roots[0].join("link")).unwrap();
    let s = Sessions::new(temp.path().join("state"));
    let ws = s.open("win", 0, roots.to_vec(), false).unwrap();
    let a = s.grant("win", &ws.roots[0].ticket, Access::Browse).unwrap();
    let b = s.grant("win", &ws.roots[1].ticket, Access::Browse).unwrap();
    let inside = uri::file(&a, "中文 #.rs").unwrap();
    assert_eq!(uri::resolve(&a, &inside).unwrap(), "中文 #.rs");
    assert!(uri::resolve(&b, &inside).is_err());
    assert!(uri::file(&a, "link").is_err());
    assert!(uri::file(&a, ".git/index").is_err());
    for s in [
        "https://example.invalid",
        "file://another/test",
        "file:///outside",
        "command:forbidden",
    ] {
        assert!(uri::resolve(&a, s).is_err())
    }
}
