//! Only deterministic local programs. No CLI config, credentials or shell startup files.
use eddie_host::pty::Pty;
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

fn mock(script: &str) -> Pty {
    let mut cmd = Command::new("/bin/sh");
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args(["-c", script]);
    Pty::spawn(&mut cmd, 88, 26).unwrap()
}
fn next(p: &mut Pty, ready: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let start = Instant::now();
    let mut all = Vec::new();
    while start.elapsed() < Duration::from_secs(10) {
        let Ok(bytes) = p.read() else {
            break;
        };
        assert!(bytes.len() <= 16384);
        if bytes.is_empty() {
            thread::sleep(Duration::from_millis(2));
        }
        all.extend(bytes);
        if ready(&all) {
            break;
        }
    }
    all
}

#[test]
fn ag2_redraw_resize_utf8_and_nonzero_exit() {
    let mut p = mock(
        r#"stty raw -echo; printf '\033[2J\033[H宽🍎'; stty size
 dd bs=1 count=1 >/dev/null 2>/dev/null
 printf '\r\033[K下单'; stty size; exit 23"#,
    );
    assert_eq!(
        next(&mut p, |v| v.ends_with(b"\n")),
        "\x1b[2J\x1b[H宽🍎26 88\n".as_bytes()
    );
    p.resize(119, 33).unwrap();
    p.write(b"x").unwrap();
    assert_eq!(next(&mut p, |_| false), "\r\x1b[K下单33 119\n".as_bytes());
    assert!(!p.succeeded());
    assert_eq!(p.exit_code(), Some(23));
    assert!(p.write(b"x").is_err());
}

#[test]
fn ag1_slow_reader_receives_ten_mib_without_loss() {
    let mut p = mock("stty raw -echo; dd if=/dev/zero bs=65536 count=160 2>/dev/null; printf END");
    thread::sleep(Duration::from_millis(35));
    let data = next(&mut p, |_| false);
    assert_eq!(data.len(), 10 * 1024 * 1024 + 3);
    assert!(data[..data.len() - 3].iter().all(|&b| b == 0));
    assert!(data.ends_with(b"END"));
    assert!(p.succeeded());
}

#[test]
fn ag1_stop_reaps_only_the_started_group() {
    let mut first = mock("stty raw -echo; echo $$; exec sleep 12");
    let mut second = mock("stty raw -echo; echo ready; exec cat");
    let pid = String::from_utf8(next(&mut first, |v| v.ends_with(b"\n")))
        .unwrap()
        .trim()
        .parse::<i32>()
        .unwrap();
    assert!(pid > 1);
    assert_eq!(next(&mut second, |v| v.ends_with(b"\n")), b"ready\n");
    first.stop();
    first.stop();
    // Signal zero checks existence without delivering a signal.
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
    second.write(b"alive").unwrap();
    assert_eq!(next(&mut second, |v| v.ends_with(b"alive")), b"alive");
    second.stop();
}

use eddie_core::{
    commands::Fault,
    panels::{Keyboard, Launch, Provider},
    workspace::Access,
};
use eddie_host::{
    lifecycle::Sessions,
    panels::{Action, Panels},
};
#[test]
fn ag1_pty_registry_isolates_windows_and_invalidates_retired_tickets() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    std::fs::create_dir(&root).unwrap();
    let s = Sessions::new(d.path().join("state"));
    let ws = s.open("a", 0, vec![root], false).unwrap();
    let ticket = ws.roots[0].ticket.clone();
    assert!(s.grant("a", &ticket, Access::Execute).is_err());
    s.trust("a", &ticket, true).unwrap();
    let g = s.grant("a", &ticket, Access::Execute).unwrap();
    let registry = Panels::default();
    let spawn = || {
        let mut cmd = Command::new("/bin/sh");
        cmd.env_clear()
            .env("PATH", "/bin:/usr/bin")
            .args(["-c", "stty raw -echo; printf ready; exec cat"]);
        registry
            .spawn(
                &g,
                Launch {
                    ticket: ticket.clone(),
                    provider: Provider::Custom,
                    resume: false,
                    cwd: "".into(),
                    custom: None,
                    cols: 80,
                    rows: 26,
                },
                &mut cmd,
            )
            .unwrap()
    };
    let a = spawn();
    let b = spawn();
    assert_ne!(a.id, b.id);
    assert!(registry
        .run(&s, "other", Action::Pull { panel: a.clone() })
        .is_err());
    let mut stale = a.clone();
    stale.serial += 1;
    assert_eq!(registry.pull(&g, &stale).err(), Some(Fault::Stale));
    let read = |p, limit: usize| {
        let mut data = vec![];
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) && data.len() < limit {
            let part = registry.pull(&g, p).unwrap();
            assert!(!part.exited);
            data.extend(&part.data);
            thread::sleep(Duration::from_millis(2));
        }
        String::from_utf8(data).unwrap()
    };
    assert_eq!(read(&a, 5), "ready");
    assert_eq!(read(&b, 5), "ready");
    let key = |v: &str| {
        registry.run(
            &s,
            "a",
            Action::Input {
                panel: a.clone(),
                key: Keyboard::Key { data: v.into() },
            },
        )
    };
    assert!(key("bad\r").is_err());
    assert!(key("\n").is_err());
    key("订单").unwrap();
    assert_eq!(read(&a, 6), "订单");
    assert!(registry.pull(&g, &b).unwrap().data.is_empty());
    s.close("a", ws.generation).unwrap();
    assert!(key("late").is_err());
    registry.release(&ticket.token).unwrap();
    assert_eq!(registry.stop(&a), Err(Fault::Stale));
    assert_eq!(registry.stop(&b), Err(Fault::Stale));
}
