//! Bounded host workload, never opens user repositories or model sessions.
use eddie_core::{
    documents::{Edit, Mode, Opened},
    workspace::{Access, Location},
};
use eddie_host::{
    diagnostics::sample, documents::Documents, lifecycle::Sessions, pty::Pty, recovery::Store,
};
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};
fn cycle(index: u32) -> u128 {
    let dir = tempfile::tempdir().unwrap();
    let sessions = Sessions::new(dir.path().join("data"));
    let store = Store::new(dir.path().join("db"));
    let docs = Documents::default();
    let mut roots = Vec::new();
    for n in 0..3 {
        let name = format!("editor-{n}");
        let folder = dir.path().join(&name);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("demo.ts"), "const a=1;").unwrap();
        let workspace = sessions.open(&name, 0, vec![folder], false).unwrap();
        let t = workspace.roots[0].ticket.clone();
        sessions.trust(&name, &t, true).unwrap();
        let g = sessions.grant(&name, &t, Access::Edit).unwrap();
        let Opened::Text { document: d } = docs.open(&g, "demo.ts", Mode::Pinned).unwrap() else {
            panic!()
        };
        let mut cmd = Command::new("/bin/cat");
        cmd.env_clear().arg(dir.path().join("stream"));
        if n == 0 {
            let mut stream = String::with_capacity(10 * 1024 * 1024);
            for i in 0..10240 {
                let line = format!("demo.ts:{}:1 ", i % 200 + 1);
                stream.push_str(&line);
                stream.push_str(&"a".repeat(1022 - line.len()));
                stream.push('\n');
            }
            fs::write(dir.path().join("stream"), stream).unwrap();
        }
        let p = Pty::spawn(&mut cmd, 120, 40).unwrap();
        roots.push((name, g, d, p, 0usize));
    }
    let start = Instant::now();
    let mut seq = 0;
    while roots.iter().any(|r| r.4 < 10 * 1024 * 1024) {
        assert!(start.elapsed() < Duration::from_secs(60), "output timeout");
        for (_, g, d, p, total) in &mut roots {
            if *total >= 10 * 1024 * 1024 {
                continue;
            }
            if seq % 160 == 0 {
                let edit = Edit {
                    location: Location {
                        ticket: g.ticket.clone(),
                        path: "demo.ts".into(),
                    },
                    disk: d.disk.clone(),
                    lease: d.lease.clone().unwrap(),
                    format: d.format,
                    document_version: seq + 1,
                    text: format!("// 编辑 {index}-{seq}"),
                };
                let ack = docs.checkpoint(g, &store, edit).unwrap();
                assert_eq!(store.get(&ack.id).unwrap().document_version, seq + 1);
            }
            let chunk = p.read().unwrap();
            if chunk.is_empty() {
                std::thread::sleep(Duration::from_micros(250))
            }
            *total += chunk.len();
        }
        seq += 1;
    }
    for (name, g, _, mut p, total) in roots {
        assert_eq!(total, 10 * 1024 * 1024);
        while p.exit_code().is_none() && start.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(1))
        }
        assert!(p.succeeded());
        assert!(sample(p.pid()).is_none());
        docs.release(&g.ticket.token).unwrap();
        sessions.remove(&name);
    }
    assert_eq!(store.list(None).unwrap().len(), 3);
    start.elapsed().as_millis()
}
fn main() {
    let full = match std::env::args().nth(1).as_deref() {
        Some("--eight-hours") => true,
        Some("--cycles") => false,
        _ => panic!("pass --cycles or --eight-hours"),
    };
    let start = Instant::now();
    for n in 0..if full { 481 } else { 35 } {
        if full {
            std::thread::sleep(Duration::from_secs(60 * n as u64).saturating_sub(start.elapsed()));
        }
        let elapsed = cycle(n);
        let mem = sample(std::process::id()).unwrap();
        println!(
            "{}",
            serde_json::json!({"index":n,"seconds":start.elapsed().as_secs_f64(),"ms":elapsed,"physical":mem.physical,"rss":mem.rss,"bytes":31457280,"windows":3,"exited":3})
        );
    }
}
