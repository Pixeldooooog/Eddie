//! Bounded Content-Length framing shared by language and debug adapters.
//! The child owns a new process group. Its output is never logged.
use eddie_core::commands::{Fault, Result};
use serde_json::Value;
use std::{
    fs::File,
    io::{ErrorKind, Read, Write},
    os::unix::net::UnixListener,
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::{Child, Command, Stdio},
    time::Instant,
};

const LIMIT: usize = 8 * 1024 * 1024;
const HEADER: usize = 8192;
fn ready(io: &impl AsRawFd, events: i16, until: Instant) -> Result<bool> {
    let mut wait = libc::pollfd {
        fd: io.as_raw_fd(),
        events,
        revents: 0,
    };
    let millis = until
        .saturating_duration_since(Instant::now())
        .as_millis()
        .min(30) as i32;
    // The pipe remains owned by its ChildStdin/Stdout handle across poll.
    let n = unsafe { libc::poll(&mut wait, 1, millis) };
    if n < 0 && std::io::Error::last_os_error().kind() != ErrorKind::Interrupted {
        return Err(Fault::Unavailable);
    }
    Ok(n > 0)
}
fn nonblocking(fd: &impl AsRawFd) -> Result<()> {
    // No other reader or writer shares this end of the pipe.
    if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
        return Err(Fault::Unavailable);
    }
    Ok(())
}
pub struct Channel {
    child: Child,
    input: File,
    output: File,
    buffer: Vec<u8>,
    body: Option<(usize, usize)>,
}
impl Channel {
    pub fn spawn(command: &mut Command) -> Result<Self> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|_| Fault::Unavailable)?;
        let input = child.stdin.take().ok_or(Fault::Unavailable)?;
        let output = child.stdout.take().ok_or(Fault::Unavailable)?;
        Self::open(
            child,
            std::os::fd::OwnedFd::from(input).into(),
            std::os::fd::OwnedFd::from(output).into(),
        )
    }
    fn open(child: Child, input: File, output: File) -> Result<Self> {
        let io = Self {
            child,
            input,
            output,
            buffer: vec![],
            body: None,
        };
        nonblocking(&io.input)?;
        nonblocking(&io.output)?;
        Ok(io)
    }
    /// Delve dials our private socket. No TCP listener and no unauthenticated peer.
    pub fn local(
        command: &mut Command,
        listener: UnixListener,
        until: Instant,
        cancel: impl Fn() -> bool,
    ) -> Result<Self> {
        listener.set_nonblocking(true).map_err(crate::io)?;
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|_| Fault::Unavailable)?;
        let accept = || -> Result<(File, File)> {
            while Instant::now() < until {
                if cancel() {
                    return Err(Fault::Cancelled);
                }
                if !ready(&listener, libc::POLLIN, until)? {
                    continue;
                }
                let (stream, _) = listener.accept().map_err(crate::io)?;
                let mut pid = 0_i32;
                let mut len = std::mem::size_of::<i32>() as libc::socklen_t;
                // Darwin identifies the process that established this Unix stream.
                let code = unsafe {
                    libc::getsockopt(
                        stream.as_raw_fd(),
                        libc::SOL_LOCAL,
                        libc::LOCAL_PEERPID,
                        (&mut pid as *mut i32).cast(),
                        &mut len,
                    )
                };
                if code != 0 || pid != child.id() as i32 {
                    return Err(Fault::Forbidden);
                }
                let input = File::from(std::os::fd::OwnedFd::from(stream));
                let output = input.try_clone().map_err(crate::io)?;
                return Ok((input, output));
            }
            Err(Fault::Timeout)
        };
        match accept() {
            Ok((input, output)) => Self::open(child, input, output),
            Err(e) => {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.wait();
                Err(e)
            }
        }
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    pub fn send(&mut self, value: &Value, until: Instant) -> Result<()> {
        let data = serde_json::to_vec(value).map_err(|_| Fault::Invalid)?;
        if data.len() > LIMIT {
            return Err(Fault::Limit);
        }
        let header = format!("Content-Length: {}\r\n\r\n", data.len());
        for mut bytes in [header.as_bytes(), &data] {
            while !bytes.is_empty() {
                if Instant::now() >= until {
                    return Err(Fault::Timeout);
                }
                match self.input.write(bytes) {
                    Ok(0) => return Err(Fault::Unavailable),
                    Ok(n) => bytes = &bytes[n..],
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        ready(&self.input, libc::POLLOUT, until)?;
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => (),
                    Err(_) => return Err(Fault::Unavailable),
                }
            }
        }
        Ok(())
    }
    fn parse(&mut self) -> Result<Option<Value>> {
        if self.body.is_none() {
            let Some(end) = self.buffer.windows(4).position(|w| w == b"\r\n\r\n") else {
                if self.buffer.len() > HEADER {
                    return Err(Fault::Limit);
                }
                return Ok(None);
            };
            if end > HEADER {
                return Err(Fault::Limit);
            }
            let h = std::str::from_utf8(&self.buffer[..end]).map_err(|_| Fault::Invalid)?;
            let mut count = None;
            for field in h.split("\r\n") {
                let (name, value) = field.split_once(':').ok_or(Fault::Invalid)?;
                if name.eq_ignore_ascii_case("content-length") {
                    if count.is_some() {
                        return Err(Fault::Invalid);
                    }
                    let n = value.trim().parse::<usize>().map_err(|_| Fault::Invalid)?;
                    if n > LIMIT {
                        return Err(Fault::Limit);
                    }
                    count = Some(n)
                }
            }
            let length = count.ok_or(Fault::Invalid)?;
            self.body = Some((end + 4, end + 4 + length));
        }
        let (start, end) = self.body.ok_or(Fault::Invalid)?;
        if self.buffer.len() < end {
            return Ok(None);
        }
        let value = serde_json::from_slice::<Value>(&self.buffer[start..end])
            .map_err(|_| Fault::Invalid)?;
        if !value.is_object() {
            return Err(Fault::Invalid);
        }
        self.buffer.drain(..end);
        self.body = None;
        Ok(Some(value))
    }
    pub fn receive(&mut self, until: Instant) -> Result<Option<Value>> {
        let mut chunk = [0u8; 16384];
        loop {
            if let Some(value) = self.parse()? {
                return Ok(Some(value));
            }
            if !ready(&self.output, libc::POLLIN, until)? {
                return Ok(None);
            }
            match self.output.read(&mut chunk) {
                Ok(0) => return Err(Fault::Unavailable),
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => (),
                Err(_) => return Err(Fault::Unavailable),
            }
            if Instant::now() >= until {
                return self.parse();
            }
        }
    }
}
impl Drop for Channel {
    fn drop(&mut self) {
        // The leader is still unreaped, so its process group cannot be reused.
        unsafe {
            libc::kill(-(self.pid() as i32), libc::SIGKILL);
        }
        let _ = self.child.wait();
    }
}
