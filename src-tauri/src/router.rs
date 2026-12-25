use eddie_core::documents::{Edit, Encoding, Format};
use eddie_core::{
    commands::{Fault, Result},
    workspace::Ticket,
};
use eddie_core::{documents::Mode, workspace::Location};
use eddie_core::{
    files::{Listing, Observe},
    workspace::Access,
};
use eddie_host::documents::disk;
use eddie_host::documents::Documents;
use eddie_host::files::directory::Directories;
use eddie_host::files::operations::{Operation, Operations};
use eddie_host::search::{Query, Searches};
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
    directories: Directories,
    operations: Operations,
    searches: Searches,
    documents: Documents,
    pending: AtomicUsize,
}
impl Host {
    fn release(&self, workspace: &eddie_core::workspace::Workspace) {
        for root in &workspace.roots {
            let token = &root.ticket.token;
            let _ = self.directories.clear(token);
            let _ = self.searches.release(token);
            let _ = self.operations.release(token);
            let _ = self.documents.release(token);
        }
    }
    pub fn destroy(&self, window: &str) {
        if let Ok(workspace) = self.sessions.current(window) {
            self.sessions.remove(window);
            self.release(&workspace);
        }
    }
    pub fn new(data: std::path::PathBuf, home: std::path::PathBuf) -> Self {
        Self {
            sessions: Sessions::new(data),
            settings: settings::Service::desktop(home.clone()),
            directories: Directories::default(),
            operations: Operations::new(home.join(".Trash")),
            searches: Searches::default(),
            documents: Documents::default(),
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
    ExportCopy {
        text: String,
        format: Format,
    },
    Save {
        edit: Edit,
    },
    SaveAs {
        location: Location,
        text: String,
        format: Format,
    },
    Stamp {
        location: Location,
    },
    Read {
        location: Location,
        mode: Mode,
        encoding: Option<Encoding>,
    },
    Mark {
        ticket: Ticket,
        lease: String,
        version: u32,
        dirty: bool,
    },
    Release {
        ticket: Ticket,
        lease: String,
    },
    SearchStart {
        ticket: Ticket,
        query: Query,
    },
    SearchNext {
        ticket: Ticket,
        id: String,
    },
    SearchCancel {
        ticket: Ticket,
        id: String,
    },
    FileOperation {
        ticket: Ticket,
        operation: Operation,
    },
    Directory(Listing),
    Watch {
        ticket: Ticket,
        known: Vec<Observe>,
        last: u32,
    },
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
    let old = if matches!(
        body,
        Request::Choose { .. }
            | Request::Reopen { .. }
            | Request::Close { .. }
            | Request::Trust { enabled: false, .. }
    ) {
        Some(s.current(label)?)
    } else {
        None
    };
    let response = match body {
        Request::Settings { context, request } => host.settings.run(s, label, context, request),
        Request::Directory(q) => {
            let grant = s.grant(label, &q.location.ticket, Access::Browse)?;
            output(host.directories.page(&grant, &q)?)
        }
        Request::Watch {
            ticket,
            known,
            last,
        } => {
            let grant = s.grant(label, &ticket, Access::Browse)?;
            let event = host.directories.watch.poll(&grant, &known, last)?;
            if event.overflow || !event.changed.is_empty() {
                host.directories.clear(&ticket.token)?;
                host.searches.invalidate(&ticket.token)?;
            }
            output(event)
        }
        Request::FileOperation { ticket, operation } => {
            let grant = s.grant(label, &ticket, Access::Edit)?;
            host.operations.apply(&grant, operation)?;
            host.searches.invalidate(&ticket.token)?;
            host.directories.clear(&ticket.token)?;
            output(true)
        }
        Request::SearchStart { ticket, query } => {
            host.searches
                .start(s.grant(label, &ticket, Access::Browse)?, query)?;
            output(true)
        }
        Request::SearchNext { ticket, id } => output(
            host.searches
                .next(&s.grant(label, &ticket, Access::Browse)?, &id)?,
        ),
        Request::SearchCancel { ticket, id } => {
            host.searches
                .cancel(&s.grant(label, &ticket, Access::Browse)?, &id)?;
            output(true)
        }
        Request::Read {
            location,
            mode,
            encoding,
        } => {
            let grant = s.grant(label, &location.ticket, Access::Browse)?;
            output(
                host.documents
                    .read_as(&grant, &location.path, mode, encoding)?,
            )
        }
        Request::Mark {
            ticket,
            lease,
            version,
            dirty,
        } => {
            let grant = s.grant(label, &ticket, Access::Browse)?;
            host.documents
                .mark(&grant, &lease, version, dirty, &host.operations)?;
            output(true)
        }
        Request::Release { ticket, lease } => {
            let grant = s.grant(label, &ticket, Access::Browse)?;
            host.documents.close(&grant, &lease, &host.operations)?;
            output(true)
        }
        Request::Save { edit } => {
            let grant = s.grant(label, &edit.location.ticket, Access::Edit)?;
            output(host.documents.save(&grant, &edit)?)
        }
        Request::SaveAs {
            location,
            text,
            format,
        } => {
            let grant = s.grant(label, &location.ticket, Access::Edit)?;
            host.documents
                .save_as(&grant, &location.path, &text, format, &host.operations)?;
            host.searches.invalidate(&location.ticket.token)?;
            output(true)
        }
        Request::Stamp { location } => {
            let grant = s.grant(label, &location.ticket, Access::Browse)?;
            output(disk::stamp(&grant.boundary.file(&location.path)?)?)
        }
        Request::ExportCopy { text, format } => {
            let path = super::picker::destination(&window)?;
            eddie_host::documents::export_copy(&path, &text, format)?;
            output(true)
        }
        Request::Commands => output(eddie_core::catalog::commands()),
        Request::Workspace => output(s.current(label)?),
        Request::Recent => output(s.recent()?),
        Request::Choose { generation, append } => {
            output(s.open(label, generation, super::picker::select(&window)?, append)?)
        }
        Request::Reopen { generation, id } => output(s.reopen(label, generation, &id)?),
        Request::Close { generation } => output(s.close(label, generation)?),
        Request::Trust { ticket, enabled } => output(s.trust(label, &ticket, enabled)?),
    };
    if let Some(old) = old {
        if s.current(label)?.generation != old.generation {
            host.release(&old);
        }
    }
    response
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
