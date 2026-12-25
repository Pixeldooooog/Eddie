use crate::{launch::Provider, pty::Pty};
use std::{path::PathBuf, sync::Mutex};
use tauri::{ipc::Response, Manager, State, WebviewWindow};

#[derive(Default)]
pub struct Slot {
    serial: u32,
    last: Option<Provider>,
    process: Option<Pty>,
}
pub struct Panel {
    pub shop: PathBuf,
    pub slot: Mutex<Slot>,
}
impl Panel {
    pub fn running(&self) -> bool {
        self.slot.lock().is_ok_and(|slot| slot.process.is_some())
    }
}

pub fn local(window: &WebviewWindow) -> Result<(), &'static str> {
    let url = window.url().map_err(|_| "origin")?;
    if window.label() != "main" || url.scheme() != "tauri" || url.host_str() != Some("localhost") {
        return Err("origin");
    }
    Ok(())
}

#[tauri::command]
pub fn requested(window: WebviewWindow) -> Result<Provider, &'static str> {
    local(&window)?;
    crate::launch::requested()
}

#[tauri::command]
pub fn start(
    window: WebviewWindow,
    panel: State<'_, Panel>,
    provider: Provider,
    resume: bool,
    cols: u16,
    rows: u16,
) -> Result<u32, &'static str> {
    local(&window)?;
    if crate::launch::requested()? != provider {
        return Err("cli.unknown");
    }
    let mut slot = panel.slot.lock().map_err(|_| "panel.lock")?;
    if slot.process.is_some() {
        return Err("panel.busy");
    }
    if resume && slot.last != Some(provider) {
        return Err("panel.noSession");
    }
    if crate::launch::sample()? != panel.shop {
        return Err("sample.changed");
    }
    if let Some(shop) = window.try_state::<crate::trial::Trial>() {
        shop.check_root()?;
    }
    let serial = slot.serial.checked_add(1).ok_or("panel.limit")?;
    let mut cmd = provider.command(&panel.shop, resume)?;
    slot.process = Some(Pty::spawn(&mut cmd, cols, rows).map_err(|_| "cli.launch")?);
    slot.serial = serial;
    slot.last = Some(provider);
    Ok(serial)
}

impl Slot {
    fn target(&mut self, id: u32) -> Result<&mut Pty, &'static str> {
        if self.serial != id {
            return Err("panel.stale");
        }
        self.process.as_mut().ok_or("terminal.exited")
    }
}

#[tauri::command]
pub fn pull(
    window: WebviewWindow,
    panel: State<'_, Panel>,
    id: u32,
) -> Result<Response, &'static str> {
    local(&window)?;
    let mut slot = panel.slot.lock().map_err(|_| "panel.lock")?;
    match slot.target(id)?.read() {
        Ok(bytes) => Ok(Response::new(bytes)),
        Err(_) => {
            slot.process.take();
            Err("terminal.exited")
        }
    }
}

#[tauri::command]
pub fn resize(
    window: WebviewWindow,
    panel: State<'_, Panel>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), &'static str> {
    local(&window)?;
    panel
        .slot
        .lock()
        .map_err(|_| "panel.lock")?
        .target(id)?
        .resize(cols, rows)
        .map_err(|_| "terminal.size")
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Input {
    Paste { text: String, bracketed: bool },
    Keyboard { data: String },
    Return,
}
fn send(pty: &mut Pty, input: Input) -> Result<(), &'static str> {
    match input {
        Input::Paste { text, bracketed } => pty.paste(&text, bracketed),
        Input::Keyboard { data } => {
            if data.is_empty() || data.len() > 4096 || data.contains(['\r', '\n']) {
                return Err("keyboard.invalid");
            }
            pty.write(data.as_bytes()).map_err(|_| "terminal.write")
        }
        Input::Return => pty.write(b"\r").map_err(|_| "terminal.write"),
    }
}

#[tauri::command]
pub fn input(
    window: WebviewWindow,
    panel: State<'_, Panel>,
    id: u32,
    input: Input,
) -> Result<(), &'static str> {
    local(&window)?;
    send(
        panel.slot.lock().map_err(|_| "panel.lock")?.target(id)?,
        input,
    )
}

#[tauri::command]
pub fn stop(window: WebviewWindow, panel: State<'_, Panel>, id: u32) -> Result<(), &'static str> {
    local(&window)?;
    let mut slot = panel.slot.lock().map_err(|_| "panel.lock")?;
    slot.target(id)?;
    slot.process.take();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ag1_rejects_closed_and_stale_panels() {
        let mut slot = Slot {
            serial: 4,
            ..Default::default()
        };
        assert_eq!(slot.target(3).err(), Some("panel.stale"));
        assert_eq!(slot.target(4).err(), Some("terminal.exited"));
    }
    #[test]
    fn ag2_does_not_allow_return_flag_on_paste() {
        let forged = r#"{"type":"paste","text":"line","bracketed":true,"submit":true}"#;
        assert!(serde_json::from_str::<Input>(forged).is_err());
    }
}
