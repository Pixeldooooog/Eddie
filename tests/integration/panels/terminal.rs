//! Only deterministic local programs. No CLI config, credentials or shell startup files.
#[path = "../../live/src/paste.rs"]
mod paste;
#[path = "../../live/src/pty.rs"]
mod pty;
use pty::Pty;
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
