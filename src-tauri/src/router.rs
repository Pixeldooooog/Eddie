use eddie_core::{
    commands::{Fault, Result},
    workspace::Ticket,
};
use eddie_host::{lifecycle::Sessions, settings};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tauri::{Manager, WebviewWindow};

pub struct Host {
    pub sessions: Sessions,
    settings: settings::Service,
    pending: AtomicUsize,
}
impl Host {
    pub fn new(data: std::path::PathBuf, home: std::path::PathBuf) -> Self {
        Self {
            sessions: Sessions::new(data),
            settings: settings::Service::desktop(home),
            pending: AtomicUsize::new(0),
        }
    }
}
#[derive(Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "camelCase",
    tag = "service",
    content = "args"
)]
pub enum Request {
    Workspace,
    Commands,
    Settings {
        context: settings::Context,
        request: settings::Request,
    },
    Choose {
        generation: u32,
        append: bool,
    },
    Close {
        generation: u32,
    },
    Recent,
    Reopen {
        generation: u32,
        id: String,
    },
    Trust {
        ticket: Ticket,
        enabled: bool,
    },
}
pub fn output<T: Serialize>(data: T) -> Result<Value> {
    serde_json::to_value(data).map_err(|_| Fault::Invalid)
}
fn dispatch(host: &Host, window: WebviewWindow, body: Request) -> Result<Value> {
    let label = super::caller(&window)?;
    let s = &host.sessions;
    match body {
        Request::Settings { context, request } => host.settings.run(s, label, context, request),
        Request::Commands => output(eddie_core::catalog::commands()),
        Request::Workspace => output(s.current(label)?),
        Request::Recent => output(s.recent()?),
        Request::Choose { generation, append } => {
            output(s.open(label, generation, super::picker::select(&window)?, append)?)
        }
        Request::Reopen { generation, id } => output(s.reopen(label, generation, &id)?),
        Request::Close { generation } => output(s.close(label, generation)?),
        Request::Trust { ticket, enabled } => output(s.trust(label, &ticket, enabled)?),
    }
}

#[tauri::command]
pub async fn request(window: WebviewWindow, body: Request) -> Result<Value> {
    let host = window.state::<Arc<Host>>().inner().clone();
    host.pending
        .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
            (count < 48).then_some(count + 1)
        })
        .map_err(|_| Fault::Busy)?;
    let task = host.clone();
    let result = tauri::async_runtime::spawn_blocking(move || dispatch(&task, window, body)).await;
    host.pending.fetch_sub(1, Ordering::SeqCst);
    result.map_err(|_| Fault::Unavailable)?
}
