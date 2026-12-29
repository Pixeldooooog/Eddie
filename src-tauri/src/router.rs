mod message;
use eddie_core::{
    commands::{Fault, Result},
    workspace::Access,
};
use eddie_host::documents::disk;
use eddie_host::documents::Documents;
use eddie_host::files::directory::Directories;
use eddie_host::files::operations::Operations;
use eddie_host::panels;
use eddie_host::recovery;
use eddie_host::search::Searches;
use eddie_host::{lifecycle::Sessions, settings};
pub use message::Request;
use serde::Serialize;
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
    recovery: recovery::Store,
    panels: panels::Panels,
    changes: eddie_host::changes::Service,
    symbols: eddie_host::symbols::Symbols,
    lsp: eddie_host::lsp::Service,
    git: eddie_host::git::Service,
    debug: eddie_host::debug::Service,
    otto: eddie_host::otto::Service,
    pending: AtomicUsize,
}
impl Host {
    fn release(&self, workspace: &eddie_core::workspace::Workspace) {
        let _ = self.otto.cancel(&workspace.window);
        for root in &workspace.roots {
            let token = &root.ticket.token;
            let _ = self.directories.clear(token);
            let _ = self.searches.release(token);
            let _ = self.symbols.release(token);
            let _ = self.lsp.release(token);
            let _ = self.debug.release(token);
            let _ = self.operations.release(token);
            let _ = self.documents.release(token);
            let _ = self.panels.release(token);
            let _ = self.changes.release(token);
            let _ = self.git.release(token);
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
            sessions: Sessions::new(data.clone()),
            settings: settings::Service::desktop(home.clone()),
            directories: Directories::default(),
            operations: Operations::new(home.join(".Trash")),
            searches: Searches::default(),
            documents: Documents::default(),
            recovery: recovery::Store::new(data.join("recovery")),
            panels: panels::Panels::default(),
            changes: eddie_host::changes::Service::new(data.join("changes")),
            symbols: eddie_host::symbols::Symbols::default(),
            lsp: eddie_host::lsp::Service::default(),
            git: eddie_host::git::Service::default(),
            debug: eddie_host::debug::Service::default(),
            otto: eddie_host::otto::Service::default(),
            pending: AtomicUsize::new(0),
        }
    }
}
pub fn output<T: Serialize>(data: T) -> Result<Value> {
    serde_json::to_value(data).map_err(|_| Fault::Invalid)
}
fn dispatch(host: &Host, window: WebviewWindow, body: Request) -> Result<Value> {
    let label = super::caller(&window)?;
    let s = &host.sessions;
    let old = match &body {
        Request::Choose { discard, .. }
        | Request::Close { discard, .. }
        | Request::Reopen { discard, .. }
        | Request::Trust {
            enabled: false,
            discard,
            ..
        } => {
            if discard.len() > 512 {
                return Err(Fault::Limit);
            }
            Some((s.current(label)?, discard.clone()))
        }
        _ => None,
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
        Request::Recovery(action) => host.recovery.run(s, &host.documents, label, action),
        Request::NewWindow => {
            super::windows::new_editor(&window)?;
            output(true)
        }
        Request::FocusWindow { owner } => {
            super::windows::focus(&window, &owner)?;
            output(true)
        }
        Request::FinishWindow => {
            window.destroy().map_err(|_| Fault::Unavailable)?;
            output(true)
        }
        Request::Slice(q) => {
            let grant = s.grant(label, &q.location.ticket, Access::Browse)?;
            output(eddie_host::files::large::read(&grant, &q)?)
        }
        Request::Panel(action) => host.panels.run(s, label, action),
        Request::Providers => output(panels::launch::discover(s, label)?),
        Request::Launch { config, choose } => {
            let picked = if choose {
                let paths = super::picker::select(&window)?;
                if paths.len() != 1 || !paths[0].is_file() {
                    return Err(Fault::InvalidPath);
                }
                paths.into_iter().next()
            } else {
                None
            };
            output(host.panels.launch(s, label, config, picked.as_deref())?)
        }
        Request::Locate(mut q) => {
            let g = s.grant(label, &q.panel.ticket, Access::Browse)?;
            if q.panel.provider == eddie_core::panels::Provider::Shell && !q.path.starts_with('/') {
                let exec = s.grant(label, &q.panel.ticket, Access::Execute)?;
                match host.panels.info(&exec, &q.panel) {
                    Ok(info) => q.panel.cwd = info.cwd.ok_or(Fault::InvalidPath)?,
                    // Exited shells allow the user to inspect the last visible output.
                    Err(Fault::Stale) => (),
                    Err(e) => return Err(e),
                }
            }
            output(panels::locate::resolve(&g, &q)?)
        }
        Request::ReadExternal(q) => {
            let g = s.grant(label, &q.panel.ticket, Access::Browse)?;
            let paths = super::picker::select(&window)?;
            if paths.len() != 1 {
                return Err(Fault::InvalidPath);
            }
            output(panels::locate::external(&g, &q, &paths[0])?)
        }
        Request::Git(q) => {
            let g = s.grant(label, &q.ticket, Access::Execute)?;
            eddie_host::git::inspect(&g, q)
        }
        Request::Changes(q) => {
            let token = q.ticket.token.clone();
            let writes = matches!(q.query, eddie_host::changes::Action::Apply { .. });
            let outcome = host
                .changes
                .run(s, label, &host.documents, &host.operations, q);
            if writes {
                let _ = host.directories.clear(&token);
                let _ = host.searches.invalidate(&token);
            }
            outcome
        }
        Request::TextDiff {
            ticket,
            original,
            local,
        } => {
            let g = s.grant(label, &ticket, Access::Edit)?;
            if original.len() + local.len() > 32 * 1024 * 1024 {
                return Err(Fault::Limit);
            }
            let diff = eddie_core::review::diff::hunks(&original, &local)?;
            g.check()?;
            output(diff)
        }
        Request::Symbols { ticket, query } => output(
            host.symbols
                .outline(&s.grant(label, &ticket, Access::Browse)?, query)?,
        ),
        Request::Lsp(q) => host.lsp.run(s, label, &host.changes, q),
        Request::GitEdit(q) => {
            let g = s.grant(label, &q.ticket, Access::Execute)?;
            let writes = matches!(q.query, eddie_host::git::Action::Apply { .. });
            let outcome = host.git.run(&g, &host.operations, q);
            if writes {
                let _ = host.directories.clear(&g.ticket.token);
                let _ = host.searches.invalidate(&g.ticket.token);
            }
            outcome
        }
        Request::Shell(config) => output(host.panels.shell(s, label, config)?),
        Request::Debug(q) => host.debug.run(s, label, &host.operations, q),
        Request::Otto(q) => output(host.otto.run(s, label, q)?),
        Request::Resources => output(eddie_host::diagnostics::inspect(
            label,
            &host.lsp,
            &host.panels,
            &host.debug,
        )?),
        Request::RecoveryCenter => host.recovery.center(s, &host.documents, &host.changes),
        Request::Reconcile { ticket, id } => output(
            host.changes
                .reconcile(&s.grant(label, &ticket, Access::Browse)?, &id)?,
        ),
        Request::ForgetRecord(q) => {
            output(q.apply(s, &host.documents, &host.recovery, &host.changes)?)
        }
        Request::DiagnosticReport => output(
            eddie_host::diagnostics::inspect(label, &host.lsp, &host.panels, &host.debug)?
                .sanitized()?,
        ),
        Request::Zoom { percent } => {
            if !(70..=200).contains(&percent) {
                return Err(Fault::Invalid);
            }
            window
                .set_zoom(f64::from(percent) / 100.0)
                .map_err(|_| Fault::Unavailable)?;
            output(true)
        }
        Request::Commands => output(eddie_core::catalog::commands()),
        Request::Workspace => output(s.current(label)?),
        Request::Recent => output(s.recent()?),
        Request::Choose {
            generation, append, ..
        } => output(s.open(label, generation, super::picker::select(&window)?, append)?),
        Request::Reopen { generation, id, .. } => output(s.reopen(label, generation, &id)?),
        Request::Close { generation, .. } => output(s.close(label, generation)?),
        Request::Trust {
            ticket, enabled, ..
        } => output(s.trust(label, &ticket, enabled)?),
    };
    if let Some((old, discard)) = old {
        if s.current(label)?.generation != old.generation {
            for root in &old.roots {
                let _ = host
                    .documents
                    .retire(&host.recovery, &root.ticket, &discard);
            }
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
