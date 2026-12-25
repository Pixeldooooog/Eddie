//! R9, R28. Real PTY, controlled programs and a deliberately broken adapter.
//! Every synthetic descendant has its own deadline even when an assertion fails.
use eddie_host::{framing::Channel, pty::Pty};
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

fn script(body: &str) -> Command {
    let python = Command::new("/usr/bin/xcrun")
        .args(["--find", "python3"])
        .output()
        .unwrap();
    assert!(python.status.success());
    let mut c = Command::new(String::from_utf8(python.stdout).unwrap().trim());
    c.env_clear().args(["-I", "-S", "-c", body]);
    c
}
fn read_until(p: &mut Pty, end: &[u8]) -> Vec<u8> {
    let until = Instant::now() + Duration::from_secs(10);
    let mut data = Vec::new();
    while !data.ends_with(end) && Instant::now() < until {
        let Ok(part) = p.read() else { break };
        assert!(part.len() <= 16384);
        if part.is_empty() {
            thread::sleep(Duration::from_millis(2));
        }
        data.extend(part);
    }
    assert!(data.ends_with(end), "short read after {} bytes", data.len());
    data
}
fn gone(pid: i32) {
    assert!(pid > 1);
    for _ in 0..150 {
        // Only probe the synthetic PID. A signal of zero delivers nothing.
        if unsafe { libc::kill(pid, 0) } < 0
            && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("child still alive after closing the transport");
}
#[test]
fn r9_redraw_and_mode_changes_during_backpressure() {
    let mut p = Pty::spawn(
        &mut script(
            r#"
import tty,os,sys
tty.setraw(0)
for _ in range(1024):
    sys.stdout.buffer.write(("\x1b[1G目录🍎\x1b[K"*256).encode())
sys.stdout.buffer.write(b"\x1b[?20")
sys.stdout.flush()
os.read(0,1)
os.write(1,b"04h")
os.write(1,os.read(0,100))
os.write(1,b"\x1b[?2004l")
os.read(0,1)
"#,
        ),
        84,
        22,
    )
    .unwrap();
    thread::sleep(Duration::from_millis(65));
    let data = read_until(&mut p, b"\x1b[?20");
    assert_eq!(data.len(), "\x1b[1G目录🍎\x1b[K".len() * 1024 * 256 + 5);
    assert_eq!(p.paste("first\nsecond", true), Err("paste.mode"));
    p.write(b"n").unwrap();
    read_until(&mut p, b"04h");
    assert_eq!(p.paste("x\x1b[201~", true), Err("paste.control"));
    p.paste("one\ntwo", true).unwrap();
    assert_eq!(
        read_until(&mut p, b"\x1b[?2004l"),
        b"\x1b[200~one\ntwo\x1b[201~\x1b[?2004l"
    );
    assert!(p.paste("one\ntwo", false).is_err());
    p.stop();
}
#[test]
fn r9_terminal_job_control_background_group_is_reaped() {
    let mut p = Pty::spawn(
        &mut script(
            r#"
import os,signal,time,tty
tty.setraw(0)
signal.signal(signal.SIGINT,signal.SIG_IGN)
signal.signal(signal.SIGHUP,signal.SIG_IGN)
if not os.fork():
    os.setpgid(0,0)
    signal.signal(signal.SIGHUP,signal.SIG_IGN)
    signal.signal(signal.SIGINT,signal.SIG_IGN)
    print(os.getpid(),flush=True)
time.sleep(6)
"#,
        ),
        84,
        22,
    )
    .unwrap();
    let pid = String::from_utf8(read_until(&mut p, b"\n"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let start = Instant::now();
    p.stop();
    gone(pid);
    assert!(start.elapsed() < Duration::from_secs(3));
}
#[test]
fn r9_adapter_dies_during_response_and_closes_its_process_group() {
    let mut channel = Channel::spawn(&mut script(
        r#"
import os,time,json
pid=os.fork()
if pid==0:
    os.close(1)
    time.sleep(6)
    os._exit(0)
body=json.dumps({"type":"event","event":"process","body":{"systemProcessId":pid}}).encode()
os.write(1,b"Content-Length: %d\r\n\r\n"%len(body)+body+b"Content-Length: 120\r\n\r\n{")
os._exit(19)
"#,
    ))
    .unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    let pid = loop {
        assert!(Instant::now() < until);
        if let Some(v) = channel.receive(until).unwrap() {
            break v["body"]["systemProcessId"].as_i64().unwrap() as i32;
        }
    };
    while channel.receive(until).is_ok() {
        assert!(Instant::now() < until);
    }
    let leader = channel.pid() as i32;
    drop(channel);
    gone(leader);
    gone(pid);
}

#[test]
fn r9_two_real_shells_have_independent_cwd_jobs_and_clipboard_permissions() {
    use eddie_core::{
        commands::Fault,
        panels::{Insert, Keyboard, Launch, Panel, Provider, Source},
        workspace::Access,
    };
    use eddie_host::{
        lifecycle::Sessions,
        panels::{Action, Panels},
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("fixture");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let sessions = Sessions::new(temp.path().join("state"));
    let w = sessions.open("main", 0, vec![root], false).unwrap();
    let ticket = w.roots[0].ticket.clone();
    let panels = Panels::default();
    let start = |cwd: &str| {
        panels.shell(
            &sessions,
            "main",
            Launch {
                ticket: ticket.clone(),
                cwd: cwd.into(),
                provider: Provider::Shell,
                resume: false,
                custom: None,
                cols: 96,
                rows: 22,
            },
        )
    };
    assert!(matches!(start(""), Err(Fault::Untrusted)));
    sessions.trust("main", &ticket, true).unwrap();
    assert!(start("..").is_err());
    let g = sessions.grant("main", &ticket, Access::Execute).unwrap();
    let first = start("").unwrap();
    let second = start("src").unwrap();
    let read = |panel: &Panel| {
        let until = Instant::now() + Duration::from_secs(5);
        let mut output = vec![];
        while Instant::now() < until {
            let bytes = panels.pull(&g, panel).unwrap();
            assert!(!bytes.exited);
            output.extend(bytes.data);
            if output.windows(8).any(|b| b == b"\x1b[?2004h") {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("zsh did not enable bracketed paste");
    };
    read(&first);
    read(&second);
    let a = panels.info(&g, &first).unwrap();
    let b = panels.info(&g, &second).unwrap();
    assert_ne!(a.pid, b.pid);
    assert_eq!(a.cwd.as_deref(), Some(""));
    assert_eq!(b.cwd.as_deref(), Some("src"));
    let mut insert = Insert {
        panel: first.clone(),
        source: Source::Selection,
        references: vec![],
        text: Some("a\nb".into()),
        bracketed: true,
        sensitive: false,
        large: false,
        multiline: false,
    };
    assert_eq!(panels.insert(&g, &insert), Err(Fault::Forbidden));
    insert.source = Source::Clipboard;
    assert_eq!(panels.insert(&g, &insert), Err(Fault::Forbidden));
    // Synthetic key events for the local shell only. No assistant is started.
    let input = |key| {
        panels
            .run(
                &sessions,
                "main",
                Action::Input {
                    panel: first.clone(),
                    key,
                },
            )
            .unwrap()
    };
    input(Keyboard::Key {
        data: "cd src && /bin/sleep 6".into(),
    });
    input(Keyboard::Return);
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        // The UI continues draining its PTY while polling the owner.
        assert!(!panels.pull(&g, &first).unwrap().exited);
        let info = panels.info(&g, &first).unwrap();
        if info.jobs >= 1 && info.cwd.as_deref() == Some("src") {
            break;
        }
        assert!(
            Instant::now() < until,
            "job count {} cwd {:?}",
            info.jobs,
            info.cwd
        );
        thread::sleep(Duration::from_millis(10));
    }
    panels.stop(&first).unwrap();
    gone(a.pid as i32);
    assert_eq!(panels.info(&g, &second).unwrap().pid, b.pid);
    panels.release(&ticket.token).unwrap();
    gone(b.pid as i32);
}
