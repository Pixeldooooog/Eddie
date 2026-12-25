use eddie_core::commands::{Fault, Result};
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder};

pub fn confirm(app: &AppHandle, label: &str) -> bool {
    if let Some(w) = app.get_webview_window(label) {
        if super::caller(&w).is_ok() {
            let _ = w.eval("window.dispatchEvent(new Event('eddie-close-request'))");
            return true;
        }
    }
    false
}

pub fn new_editor(window: &WebviewWindow) -> Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(2);
    let app = window.app_handle();
    if app.webview_windows().len() >= 12 {
        return Err(Fault::Limit);
    }
    let mut config = app
        .config()
        .app
        .windows
        .first()
        .cloned()
        .ok_or(Fault::Unavailable)?;
    config.label = format!("editor-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    WebviewWindowBuilder::from_config(app, &config)
        .map_err(|_| Fault::Unavailable)?
        .build()
        .map_err(|_| Fault::Unavailable)?;
    Ok(())
}
pub fn focus(window: &WebviewWindow, owner: &str) -> Result<()> {
    let other = window
        .app_handle()
        .get_webview_window(owner)
        .ok_or(Fault::Missing)?;
    super::caller(&other)?;
    other.set_focus().map_err(|_| Fault::Unavailable)
}
