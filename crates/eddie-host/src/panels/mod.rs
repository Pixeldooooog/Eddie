//! Window-bound PTYs. A random ID, launch serial and the full ticket identify the target.
mod insert;
pub mod launch;
pub mod locate;
pub mod shell;
use crate::{
    lifecycle::{Grant, Sessions},
    lock, opaque,
    pty::Pty,
};
use eddie_core::{
    commands::{Fault, Result},
    panels::{Keyboard, Launch, Output, Panel},
    workspace::{Access, VERSION},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    process::Command,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex,
    },
};

struct Running {
    panel: Panel,
    pty: Mutex<Option<Pty>>,
}
#[derive(Default)]
pub struct Panels {
    active: Mutex<HashMap<String, Arc<Running>>>,
    serial: AtomicU32,
}
#[derive(Deserialize)]
#[serde(tag = "action", deny_unknown_fields, rename_all = "camelCase")]
pub enum Action {
    Insert {
        request: Box<eddie_core::panels::Insert>,
    },
    Info {
        panel: Panel,
    },
    Pull {
        panel: Panel,
    },
    Resize {
        panel: Panel,
        cols: u16,
        rows: u16,
    },
    Input {
        panel: Panel,
        key: Keyboard,
    },
    Stop {
        panel: Panel,
    },
}

impl Panels {
    pub fn inspect(&self, window: &str, out: &mut Vec<crate::diagnostics::Row>) -> Result<()> {
        for slot in lock(&self.active)?
            .values()
            .filter(|v| v.panel.ticket.window == window)
        {
            let pid = slot
                .pty
                .try_lock()
                .ok()
                .and_then(|h| h.as_ref().map(Pty::pid));
            let name = serde_json::to_value(slot.panel.provider).map_err(|_| Fault::Invalid)?;
            out.push(crate::diagnostics::Row::new(
                format!("{} #{}", name.as_str().unwrap_or("PTY"), slot.panel.serial),
                Some(slot.panel.ticket.root.clone()),
                pid,
            ));
        }
        Ok(())
    }
    /// The caller builds this command from a host-controlled executable and argv.
    pub fn spawn(&self, g: &Grant, config: Launch, cmd: &mut Command) -> Result<Panel> {
        if g.ticket != config.ticket {
            return Err(Fault::Expired);
        }
        let _live = g.guard(Access::Execute)?;
        let dir = g.boundary.dir(&config.cwd)?;
        let path = crate::boundary::real_path(&dir)?;
        let mut all = lock(&self.active)?;
        if all.len() >= 24
            || all
                .values()
                .filter(|entry| entry.panel.ticket.window == g.ticket.window)
                .count()
                >= 12
        {
            return Err(Fault::Limit);
        }
        let panel = Panel {
            version: VERSION,
            ticket: config.ticket,
            id: opaque(),
            serial: self
                .serial
                .fetch_add(1, Ordering::Relaxed)
                .checked_add(1)
                .ok_or(Fault::Limit)?,
            cwd: config.cwd,
            provider: config.provider,
        };
        cmd.current_dir(&path);
        // Use the pinned directory descriptor just before exec. No shell path interpolation.
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        unsafe {
            cmd.pre_exec(move || {
                if libc::fchdir(dir.as_raw_fd()) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let pty = Pty::spawn(cmd, config.cols, config.rows).map_err(|_| Fault::Unavailable)?;
        all.insert(
            panel.id.clone(),
            Arc::new(Running {
                panel: panel.clone(),
                pty: Mutex::new(Some(pty)),
            }),
        );
        Ok(panel)
    }
    fn find(&self, panel: &Panel) -> Result<Arc<Running>> {
        lock(&self.active)?
            .get(&panel.id)
            .filter(|slot| slot.panel == *panel)
            .cloned()
            .ok_or(Fault::Stale)
    }
    pub fn attached(&self, g: &Grant, panel: &Panel) -> Result<()> {
        if panel.ticket != g.ticket {
            return Err(Fault::Expired);
        }
        g.check()?;
        self.find(panel)?;
        Ok(())
    }
    pub(crate) fn with<T>(
        &self,
        g: &Grant,
        panel: &Panel,
        apply: impl FnOnce(&mut Pty) -> Result<T>,
    ) -> Result<T> {
        if panel.ticket != g.ticket {
            return Err(Fault::Expired);
        }
        let process = self.find(panel)?;
        let mut slot = lock(&process.pty)?;
        let _live = g.guard(Access::Execute)?;
        apply(slot.as_mut().ok_or(Fault::Stale)?)
    }
    pub fn pull(&self, g: &Grant, panel: &Panel) -> Result<Output> {
        let packet = self.with(g, panel, |p| {
            Ok(match p.read() {
                Ok(data) => Output {
                    data,
                    exited: false,
                    code: None,
                },
                Err(_) => Output {
                    data: vec![],
                    exited: true,
                    code: p.exit_code(),
                },
            })
        })?;
        if packet.exited {
            self.stop(panel)?;
        }
        Ok(packet)
    }
    pub fn stop(&self, panel: &Panel) -> Result<()> {
        let process = self.find(panel)?;
        lock(&self.active)?.remove(&panel.id);
        let child = lock(&process.pty)?.take();
        drop(child);
        Ok(())
    }
    pub fn release(&self, token: &str) -> Result<()> {
        let panels = lock(&self.active)?
            .values()
            .filter(|r| r.panel.ticket.token == token)
            .map(|r| r.panel.clone())
            .collect::<Vec<_>>();
        for panel in panels {
            let _ = self.stop(&panel);
        }
        Ok(())
    }
    pub fn run(&self, s: &Sessions, label: &str, action: Action) -> Result<Value> {
        let panel = match &action {
            Action::Insert { request } => &request.panel,
            Action::Info { panel }
            | Action::Pull { panel }
            | Action::Resize { panel, .. }
            | Action::Input { panel, .. }
            | Action::Stop { panel } => panel,
        };
        if panel.ticket.window != label {
            return Err(Fault::Forbidden);
        }
        if matches!(action, Action::Stop { .. }) {
            self.stop(panel)?;
            return Ok(Value::Bool(true));
        }
        let grant = s.grant(label, &panel.ticket, Access::Execute)?;
        match action {
            Action::Insert { request } => self.insert(&grant, &request)?,
            Action::Info { panel } => {
                return serde_json::to_value(self.info(&grant, &panel)?).map_err(|_| Fault::Invalid)
            }
            Action::Pull { panel } => {
                return serde_json::to_value(self.pull(&grant, &panel)?).map_err(|_| Fault::Invalid)
            }
            Action::Resize { panel, cols, rows } => self.with(&grant, &panel, |p| {
                p.resize(cols, rows).map_err(|_| Fault::Invalid)
            })?,
            Action::Input { panel, key } => self.with(&grant, &panel, |p| {
                let data = match key {
                    Keyboard::Return => "\r".to_owned(),
                    Keyboard::Key { data }
                        if !data.is_empty()
                            && data.len() <= 4096
                            && !data.contains(['\r', '\n']) =>
                    {
                        data
                    }
                    _ => return Err(Fault::Invalid),
                };
                p.write(data.as_bytes()).map_err(|_| Fault::TerminalWrite)
            })?,
            Action::Stop { .. } => return Err(Fault::Stale),
        }
        Ok(Value::Bool(true))
    }
}
