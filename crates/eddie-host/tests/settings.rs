use eddie_core::{catalog::Scope, commands::Fault};
use eddie_host::{
    lifecycle::Sessions,
    settings::{Context, Request, Service},
};
use serde_json::json;
use std::fs;
use tempfile::tempdir;

#[test]
fn ot2_readonly_preview_and_checked_undo() {
    let d = tempdir().unwrap();
    let sessions = Sessions::new(d.path().join("data"));
    let root = d.path().join("project");
    fs::create_dir(&root).unwrap();
    let state = sessions.open("w", 0, vec![root.clone()], false).unwrap();
    let ticket = state.roots[0].ticket.clone();
    let svc = Service::new(d.path().to_owned(), vec![]);
    let run = |request| {
        svc.run(
            &sessions,
            "w",
            Context {
                generation: 1,
                ticket: Some(ticket.clone()),
            },
            request,
        )
    };
    let preview = || {
        run(Request::Preview {
            key: "editor.tabSize".into(),
            scope: Scope::Project,
            value: Some(json!(4)),
        })
    };
    assert_eq!(preview().err(), Some(Fault::Forbidden));
    sessions.trust("w", &ticket, true).unwrap();
    let value = preview().unwrap();
    let file = root.join(".eddie/settings.json");
    assert!(!file.exists());
    let apply = || {
        run(Request::Apply {
            token: value["token"].as_str().unwrap().to_owned(),
        })
    };
    let receipt = apply().unwrap();
    assert_eq!(receipt["result"]["effective"]["value"], 4);
    assert_eq!(apply().err(), Some(Fault::Stale));
    fs::write(&file, r#"{"editor.tabSize":4,"unrelated":[1,2]}"#).unwrap();
    let undo = run(Request::Undo {
        token: receipt["undo"].as_str().unwrap().into(),
    })
    .unwrap();
    assert_eq!(undo["result"]["effective"]["scope"], "default");
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(raw, json!({"unrelated":[1,2]}));
}
#[test]
fn ot2_intervening_write_and_unsupported_scopes() {
    let d = tempdir().unwrap();
    let sessions = Sessions::new(d.path().join("data"));
    let svc = Service::new(d.path().to_owned(), vec![]);
    let run = |request| {
        svc.run(
            &sessions,
            "w",
            Context {
                generation: 0,
                ticket: None,
            },
            request,
        )
    };
    let preview = |scope| {
        run(Request::Preview {
            scope,
            key: "editor.fontSize".into(),
            value: Some(json!(26)),
        })
    };
    assert_eq!(preview(Scope::Environment).err(), Some(Fault::Forbidden));
    let a = preview(Scope::User).unwrap();
    let b = preview(Scope::User).unwrap();
    for (p, ok) in [(a, true), (b, false)] {
        assert_eq!(
            run(Request::Apply {
                token: p["token"].as_str().unwrap().into()
            })
            .is_ok(),
            ok
        );
    }
    assert_eq!(
        run(Request::Inspect).unwrap()["items"][1]["effective"]["value"],
        26
    );
}

#[test]
fn ot2_real_settings_undo_conflict_and_cross_window_replay() {
    let d = tempdir().unwrap();
    let sessions = Sessions::new(d.path().join("data"));
    let svc = Service::new(d.path().to_owned(), vec![]);
    let run = |window: &str, request| {
        svc.run(
            &sessions,
            window,
            Context {
                generation: 0,
                ticket: None,
            },
            request,
        )
    };
    let preview = run(
        "a",
        Request::Preview {
            scope: Scope::User,
            key: "editor.fontSize".into(),
            value: Some(json!(17)),
        },
    )
    .unwrap();
    let apply = || Request::Apply {
        token: preview["token"].as_str().unwrap().into(),
    };
    assert_eq!(run("b", apply()), Err(Fault::Stale));
    let receipt = run("a", apply()).unwrap();
    assert_eq!(run("a", apply()), Err(Fault::Stale));
    let path = d.path().join(".eddie/settings.json");
    fs::write(&path, r#"{"editor.fontSize":22}"#).unwrap();
    let undo = || Request::Undo {
        token: receipt["undo"].as_str().unwrap().into(),
    };
    assert_eq!(run("a", undo()), Err(Fault::Stale));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        r#"{"editor.fontSize":22}"#
    );
    fs::write(&path, r#"{"editor.fontSize":17}"#).unwrap();
    assert_eq!(run("a", undo()), Err(Fault::Stale));
}
