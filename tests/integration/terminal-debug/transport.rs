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
