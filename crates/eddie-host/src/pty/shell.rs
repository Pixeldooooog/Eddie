//! Interactive shell sessions belong to the same PTY registry as assistant
//! sessions, but are never eligible as destinations for editor insertions.
use super::Pty;
use crate::{
    executable::Environment,
    lifecycle::{Grant, Sessions},
    panels::Panels,
};
use eddie_core::{
    commands::{Fault, Result},
    panels::{Launch, Panel, Provider},
    workspace::Access,
};
use serde::Serialize;
use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::Path};

impl Pty {
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    fn cwd(&self) -> Option<std::path::PathBuf> {
        let mut info = std::mem::MaybeUninit::<libc::proc_vnodepathinfo>::zeroed();
        let size = std::mem::size_of_val(&info) as i32;
        // Only the PID of our own unreaped shell. Ignore root, FDs, arguments and environment.
        let n = unsafe {
            libc::proc_pidinfo(
                self.pid() as i32,
                libc::PROC_PIDVNODEPATHINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        if n != size {
            return None;
        }
        let info = unsafe { info.assume_init() };
        let path = info
            .pvi_cdir
            .vip_path
            .iter()
            .flatten()
            .map(|&c| c as u8)
            .take_while(|&c| c != 0)
            .collect::<Vec<_>>();
        Some(std::path::PathBuf::from(OsStr::from_bytes(&path)))
    }
    pub(crate) fn status(&self, g: &Grant) -> Info {
        let dir = self
            .cwd()
            .and_then(|p| {
                p.strip_prefix(g.boundary.path())
                    .ok()?
                    .to_str()
                    .map(str::to_owned)
            })
            .filter(|p| g.boundary.dir(p).is_ok());
        let other = self
            .jobs()
            .into_iter()
            .filter(|&pid| {
                pid > 1
                    && pid != self.pid() as i32
                    && unsafe { libc::getsid(pid) } == self.pid() as i32
            })
            .count();
        Info {
            pid: self.pid(),
            cwd: dir,
            jobs: other,
        }
    }
}
#[derive(Serialize)]
pub struct Info {
    pub pid: u32,
    pub cwd: Option<String>,
    pub jobs: usize,
}
impl Panels {
    pub fn shell(&self, s: &Sessions, label: &str, config: Launch) -> Result<Panel> {
        if config.provider != Provider::Shell || config.resume || config.custom.is_some() {
            return Err(Fault::Forbidden);
        }
        let grant = s.grant(label, &config.ticket, Access::Execute)?;
        let env = Environment::for_window(s, label)?;
        let mut command = env.command(Path::new("/bin/zsh"))?;
        command
            .env_clear()
            .env("PATH", env.path()?)
            .env("LANG", "en_US.UTF-8")
            .env("SHELL", "/bin/zsh")
            .env("TERM_PROGRAM", "Eddie")
            .env("HISTFILE", "/dev/null")
            .env("SAVEHIST", "0")
            .args(["-f", "-i"]);
        for key in [
            "USER",
            "HOME",
            "TMPDIR",
            "LOGNAME",
            "DEVELOPER_DIR",
            "SDKROOT",
        ] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        self.spawn(&grant, config, &mut command)
    }
    pub fn info(&self, g: &Grant, panel: &Panel) -> Result<Info> {
        if panel.provider != Provider::Shell {
            return Err(Fault::Forbidden);
        }
        self.with(g, panel, |p| Ok(p.status(g)))
    }
}
