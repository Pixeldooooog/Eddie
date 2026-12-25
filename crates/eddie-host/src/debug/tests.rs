use super::{client::Client, peer::Peer, Command};
use crate::{files::operations::Operations, framing::Channel, lifecycle::Sessions};
use eddie_core::{commands::Fault, workspace::Access};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

#[test]
fn r9_scripted_adapter_requires_current_stop_and_rejects_reverse_launch() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("src");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("order.c"), "int main(){\nreturn 1;\n}\n").unwrap();
    let ops = Operations::new(temp.path().join("trash"));
    let s = Sessions::new(temp.path().join("state"));
    let ws = s.open("window", 0, vec![root], false).unwrap();
    let ticket = &ws.roots[0].ticket;
    s.trust("window", ticket, true).unwrap();
    let g = s.grant("window", ticket, Access::Execute).unwrap();
    let mut cmd = std::process::Command::new("/usr/bin/python3");
    cmd.env_clear().args([
        "-I",
        "-S",
        "-c",
        include_str!("../../../../tests/integration/terminal-debug/adapter.py"),
    ]);
    let transport = Channel::spawn(&mut cmd).unwrap();
    let pid = transport.pid();
    let peer = Peer::new(transport, &g, Arc::default(), tempfile::tempdir().unwrap());
    let mut c = Client::connect(
        peer,
        json!({}),
        BTreeMap::from([(
            "order.c".into(),
            vec![json!({"line":2,"condition":"counter == 7"})],
        )]),
    )
    .unwrap();
    let until = Instant::now() + Duration::from_secs(3);
    let first = loop {
        let val = c.request(&ops, Command::Poll).unwrap();
        if val["state"] == "stopped" {
            break val;
        }
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(first["breakpoints"][0]["verified"], true);
    assert_eq!(first["output"], "start\n");
    let mut run = |query: Value| c.request(&ops, serde_json::from_value(query).unwrap());
    let ask = |query: Value| json!({"kind":"inspect","stop":1,"query":query});
    let stack = run(ask(json!({"kind":"stack","thread":null}))).unwrap();
    assert_eq!(stack["frames"][0]["path"], "order.c");
    assert!(stack["frames"][1]["path"].is_null());
    assert_eq!(
        run(ask(json!({"kind":"scopes","frame":2}))),
        Err(Fault::Invalid)
    );
    let scopes = run(ask(json!({"kind":"scopes","frame":11}))).unwrap();
    assert_eq!(scopes[0]["reference"], 7);
    let vars = run(ask(json!({"kind":"variables","reference":7,"start":0}))).unwrap();
    assert_eq!(vars[0]["value"], "7");
    assert_eq!(
        run(ask(
            json!({"kind":"evaluate","frame":11,"expression":"counter"})
        ))
        .unwrap()[0]["value"],
        "7"
    );
    for (i, step) in ["next", "into", "out", "continue", "pause"]
        .iter()
        .enumerate()
    {
        let stop = 1 + i.min(3);
        let after = run(json!({"kind":"move","step":step,"stop":stop})).unwrap();
        assert_eq!(
            after["state"],
            if *step == "continue" {
                "running"
            } else {
                "stopped"
            }
        );
        assert_eq!(
            run(ask(json!({"kind":"scopes","frame":11}))),
            Err(Fault::Stale)
        );
    }
    assert_eq!(
        run(json!({"kind":"inspect","stop":5,"query":{"kind":"scopes","frame":11}})),
        Err(Fault::Stale)
    );
    s.trust("window", ticket, false).unwrap();
    assert_eq!(run(json!({"kind":"poll"})), Err(Fault::Cancelled));
    drop(c);
    assert_eq!(unsafe { libc::kill(pid as i32, 0) }, -1);
}
