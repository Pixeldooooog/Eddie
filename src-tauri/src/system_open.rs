//! Finder is the only source of these paths. Untrusted roots always open in a
//! fresh workspace, never by replacing an editor with outstanding changes.
use crate::router::Host;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
use tauri::{AppHandle, Manager, Url, WebviewWindowBuilder};
fn local(url: &Url) -> Option<PathBuf> {
    if url.scheme() != "file"
        || url.host_str().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let path = url.to_file_path().ok()?;
    path.is_absolute().then_some(path)
}
#[derive(Default)]
pub struct Pending {
    paths: Vec<PathBuf>,
    invalid: bool,
}
impl Pending {
    pub fn receive(&mut self, urls: &[Url]) {
        for url in urls {
            if self.paths.len() >= 32 {
                self.invalid = true;
                break;
            }
            if let Some(file) = local(url) {
                self.paths.push(file)
            } else {
                self.invalid = true;
            }
        }
    }
    pub fn flush(&mut self, app: &AppHandle) {
        let Some(host) = app.try_state::<Arc<Host>>() else {
            return;
        };
        if self.paths.is_empty() && !self.invalid {
            return;
        }
        let batch = std::mem::take(self);
        if batch.invalid || !open(app, &host, batch.paths) {
            if let Some(w) = app.webview_windows().values().next() {
                let _=w.eval("document.getElementById('notice').textContent='无法打开系统传入的文件，请用 ⌘O 重新选择（最多 32 项）'");
            }
        }
    }
}
fn open(app: &AppHandle, host: &Host, paths: Vec<PathBuf>) -> bool {
    static NEXT: AtomicUsize = AtomicUsize::new(1_000_000);
    if app.webview_windows().len() >= 12 {
        return false;
    }
    let Some(mut cfg) = app.config().app.windows.first().cloned() else {
        return false;
    };
    cfg.label = format!("editor-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    if host.sessions.open(&cfg.label, 0, paths, false).is_err() {
        host.destroy(&cfg.label);
        return false;
    }
    match WebviewWindowBuilder::from_config(app, &cfg).and_then(|b| b.build()) {
        Ok(w) => {
            let _ = w.set_focus();
            true
        }
        Err(_) => {
            host.destroy(&cfg.label);
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allow_local_paths_without_web_or_remote_authority() {
        let file = local(&Url::parse("file:///tmp/%E7%8C%AB%20A.rs").unwrap()).unwrap();
        assert_eq!(file, PathBuf::from("/tmp/猫 A.rs"));
        for url in [
            "https://example.invalid/file",
            "file://example.invalid/a",
            "file:///tmp/a?x",
            "file:///tmp/a#target",
        ] {
            assert!(local(&Url::parse(url).unwrap()).is_none());
        }
    }
}
