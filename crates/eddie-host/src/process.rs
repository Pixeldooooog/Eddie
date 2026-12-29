//! Bounded non-interactive local tools. Never include output or arguments in an IPC error.
use crate::io;
use eddie_core::commands::{Fault, Result};
use std::{
    io::{Read, Seek, Write},
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::{Child, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

pub struct Report {
    pub status: ExitStatus,
    pub bytes: Vec<u8>,
}
struct Owner(Option<Child>);
impl Drop for Owner {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            // The child was launched into a fresh process group and is still unreaped.
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.wait();
        }
    }
}

pub fn capture(
    cmd: &mut Command,
    input: Option<&[u8]>,
    limit: usize,
    timeout: Duration,
) -> Result<Report> {
    capture_until(cmd, input, limit, timeout, || false)
}
pub fn capture_until(
    cmd: &mut Command,
    input: Option<&[u8]>,
    limit: usize,
    timeout: Duration,
    cancelled: impl Fn() -> bool,
) -> Result<Report> {
    if cancelled() {
        return Err(Fault::Cancelled);
    }
    let stdin = match input {
        None => Stdio::null(),
        Some(data) => {
            if data.len() > 16 * 1024 * 1024 {
                return Err(Fault::Limit);
            }
            let mut f = tempfile::tempfile().map_err(io)?;
            f.write_all(data).map_err(io)?;
            f.rewind().map_err(io)?;
            Stdio::from(f)
        }
    };
    let mut owner = Owner(Some(
        cmd.stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|_| Fault::Unavailable)?,
    ));
    let child = owner.0.as_mut().ok_or(Fault::Unavailable)?;
    let mut stdout = child.stdout.take().ok_or(Fault::Unavailable)?;
    let fd = stdout.as_raw_fd();
    // The handle remains owned by stdout. poll and nonblocking read share the same fd.
    if unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
        return Err(Fault::Unavailable);
    }
    let start = Instant::now();
    let mut bytes = Vec::new();
    let mut buf = [0; 16384];
    let mut wait = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    while start.elapsed() < timeout {
        if cancelled() {
            return Err(Fault::Cancelled);
        }
        match stdout.read(&mut buf) {
            Ok(0) => {
                if let Some(status) = child.try_wait().map_err(io)? {
                    owner.0.take();
                    return Ok(Report { status, bytes });
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(n) => {
                if bytes.len() + n > limit {
                    return Err(Fault::Limit);
                }
                bytes.extend_from_slice(&buf[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => unsafe {
                libc::poll(&mut wait, 1, 25);
            },
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            _ => return Err(Fault::Unavailable),
        }
    }
    Err(Fault::Timeout)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn r23_unknown_output_cannot_grow_or_block_without_limit() {
        let run = |line: &str| {
            capture(
                Command::new("/bin/sh").env_clear().args(["-c", line]),
                None,
                24,
                Duration::from_millis(250),
            )
        };
        assert!(matches!(
            run("printf 12345678901234567890123456789"),
            Err(Fault::Limit)
        ));
        assert!(matches!(run("/bin/sleep 3"), Err(Fault::Timeout)));
    }
}
