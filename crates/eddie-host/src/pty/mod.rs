mod paste;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

pub struct Pty {
    master: File,
    tty: u32,
    child: Child,
    mode: [u8; 8],
    bracketed: bool,
    closed: bool,
    status: Option<std::process::ExitStatus>,
}

fn size(cols: u16, rows: u16) -> io::Result<libc::winsize> {
    if !(2..=800).contains(&cols) || !(1..=300).contains(&rows) {
        return Err(io::Error::other("terminal.size"));
    }
    Ok(libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    })
}

fn open(mut dimensions: libc::winsize) -> io::Result<(File, File)> {
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: openpty writes two fresh fds on success. File owns them thereafter.
    unsafe {
        if libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut dimensions,
        ) < 0
        {
            return Err(io::Error::last_os_error());
        }
        let pair = (File::from_raw_fd(master), File::from_raw_fd(slave));
        if libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC) < 0
            || libc::fcntl(slave, libc::F_SETFD, libc::FD_CLOEXEC) < 0
            || libc::fcntl(master, libc::F_SETFL, libc::O_NONBLOCK) < 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(pair)
    }
}

impl Pty {
    pub fn spawn(command: &mut Command, cols: u16, rows: u16) -> io::Result<Self> {
        let (master, slave) = open(size(cols, rows)?)?;
        let tty = slave.metadata()?.rdev() as u32;
        command
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .stdin(slave.try_clone()?)
            .stdout(slave.try_clone()?)
            .stderr(slave);
        // SAFETY: after fork, use only session/terminal syscalls on the inherited stdin.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::c_ulong::from(libc::TIOCSCTTY), 0) < 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn()?;
        Ok(Self {
            master,
            tty,
            child,
            mode: [0; 8],
            bracketed: false,
            closed: false,
            status: None,
        })
    }

    pub fn resize(&self, cols: u16, rows: u16) -> io::Result<()> {
        let dimensions = size(cols, rows)?;
        // SAFETY: the valid master and winsize are live for the ioctl.
        if unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &dimensions) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    // Pull one bounded chunk only when xterm is ready. Look only at terminal mode bytes.
    pub fn read(&mut self) -> io::Result<Vec<u8>> {
        let mut buf = [0; 16_384];
        let n = match self.master.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => 0,
            Err(e) if e.raw_os_error() == Some(libc::EIO) => 0,
            Err(e) => return Err(e),
        };
        if self.closed || n == 0 && self.finished()? {
            self.stop();
            return Err(io::Error::other("terminal.exited"));
        }
        for &byte in &buf[..n] {
            self.mode.rotate_left(1);
            self.mode[7] = byte;
            match &self.mode {
                b"\x1b[?2004h" => self.bracketed = true,
                b"\x1b[?2004l" => self.bracketed = false,
                _ => {}
            }
        }
        Ok(buf[..n].to_vec())
    }

    pub fn paste(&mut self, text: &str, view_bracketed: bool) -> Result<(), &'static str> {
        if self.bracketed != view_bracketed {
            return Err("paste.mode");
        }
        let encoded = paste::encode(text, self.bracketed)?;
        // Line discipline must not treat a pasted LF as the user's return key.
        if text.contains(['\n', '\t']) {
            let mut term = std::mem::MaybeUninit::uninit();
            // SAFETY: tcgetattr initializes termios on success.
            unsafe {
                if libc::tcgetattr(self.master.as_raw_fd(), term.as_mut_ptr()) != 0
                    || term.assume_init().c_lflag & libc::ICANON != 0
                {
                    return Err("paste.mode");
                }
            }
        }
        self.write(&encoded).map_err(|_| "terminal.write")
    }

    pub fn write(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        if self.closed || self.finished()? {
            return Err(io::Error::other("terminal.exited"));
        }
        let start = Instant::now();
        while !bytes.is_empty() && start.elapsed() < Duration::from_millis(350) {
            match self.master.write(bytes) {
                Ok(0) => break,
                Ok(n) => bytes = &bytes[n..],
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(2))
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        if !bytes.is_empty() {
            self.stop();
            return Err(io::Error::other("terminal.writeIncomplete"));
        }
        Ok(())
    }

    fn finished(&self) -> io::Result<bool> {
        // Do not reap the session leader until its group has been cleaned up.
        let mut info = unsafe { std::mem::zeroed::<libc::siginfo_t>() };
        let id = self.child.id();
        let result = unsafe {
            libc::waitid(
                libc::P_PID,
                id,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(info.si_pid == id as i32)
    }
    pub fn succeeded(&mut self) -> bool {
        self.exit_code() == Some(0)
    }
    pub fn exit_code(&mut self) -> Option<i32> {
        if self.status.is_none() && self.finished().ok()? {
            self.stop();
        }
        self.status.and_then(|s| s.code())
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    pub(crate) fn jobs(&self) -> Vec<i32> {
        // Darwin PROC_TTY_ONLY enumerates just this controlling terminal.
        // Session ownership is rechecked for every signal, including escalation.
        let mut jobs = vec![0_i32; 4096];
        let size = std::mem::size_of_val(&jobs[..]);
        let bytes =
            unsafe { libc::proc_listpids(3, self.tty, jobs.as_mut_ptr().cast(), size as i32) };
        jobs.truncate(bytes.max(0) as usize / std::mem::size_of::<i32>());
        jobs
    }
    fn signal(&self, what: i32, jobs: &[i32]) {
        let leader = self.pid() as i32;
        // The child's private session was created by setsid. The active tty job
        // can have its own group, so signal it only after checking this session.
        unsafe {
            for &pid in jobs {
                if pid > 1 && pid != leader && libc::getsid(pid) == leader {
                    libc::kill(pid, what);
                }
            }
            let active = libc::tcgetpgrp(self.master.as_raw_fd());
            if active > 1 && active != leader && libc::getsid(active) == leader {
                libc::kill(-active, what);
            }
            libc::kill(-leader, what);
        }
    }
    pub fn stop(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        let Ok(done) = self.finished() else { return };
        let mut jobs = self.jobs();
        if !done {
            self.signal(libc::SIGINT, &jobs);
            std::thread::sleep(Duration::from_millis(85));
        }
        jobs.extend(self.jobs());
        self.signal(libc::SIGHUP, &jobs);
        if !done {
            std::thread::sleep(Duration::from_millis(65));
        }
        jobs.extend(self.jobs());
        self.signal(libc::SIGKILL, &jobs);
        self.status = self.child.wait().ok();
    }
}
impl Drop for Pty {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    fn until(p: &mut Pty, end: &[u8]) -> Vec<u8> {
        let start = Instant::now();
        let mut received = Vec::new();
        while start.elapsed() < Duration::from_secs(3) {
            match p.read() {
                Ok(bytes) => received.extend(bytes),
                Err(_) => break,
            }
            if received.ends_with(end) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        received
    }
    #[test]
    fn ag2_real_pty_round_trips_unicode_and_framing_no_extra_return() {
        let mut cmd = Command::new("/bin/sh");
        cmd.env_clear()
            .args(["-c", "stty raw -echo; printf '\\033[?2004h'; exec /bin/cat"]);
        let mut p = Pty::spawn(&mut cmd, 80, 24).unwrap();
        assert_eq!(until(&mut p, b"h"), b"\x1b[?2004h");
        let data = paste::encode("api/orders/handler.go:42-61\n本地订单🍎", true).unwrap();
        assert_eq!(p.paste("a\nb", false), Err("paste.mode"));
        p.paste("api/orders/handler.go:42-61\n本地订单🍎", true)
            .unwrap();
        assert_eq!(until(&mut p, b"~"), data);
        p.stop();
        assert!(p.write(b"a").is_err());
    }
    #[test]
    fn ag1_resize_and_reap_real_process() {
        let mut cmd = Command::new("/bin/sh");
        cmd.env_clear().args([
            "-c",
            "stty raw -echo; stty size; dd bs=1 count=1 >/dev/null 2>/dev/null; stty size; exit 7",
        ]);
        let mut p = Pty::spawn(&mut cmd, 85, 24).unwrap();
        assert_eq!(until(&mut p, b"\n"), b"24 85\n");
        assert!(p.resize(65535, 0).is_err());
        p.resize(121, 37).unwrap();
        p.write(b"1").unwrap();
        assert_eq!(until(&mut p, b"\n"), b"37 121\n");
        p.stop();
        assert!(p.child.try_wait().unwrap().is_some());
    }
}
