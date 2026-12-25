use eddie_core::commands::{Fault, Result};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
use std::path::PathBuf;
use std::sync::mpsc::sync_channel;
use tauri::WebviewWindow;

pub fn select(window: &WebviewWindow) -> Result<Vec<PathBuf>> {
    let (send, receive) = sync_channel(1);
    window
        .run_on_main_thread(move || {
            let _ = send.send(dialog());
        })
        .map_err(|_| Fault::Unavailable)?;
    receive
        .recv_timeout(std::time::Duration::from_secs(600))
        .map_err(|_| Fault::Timeout)?
}
fn dialog() -> Result<Vec<PathBuf>> {
    let mtm = MainThreadMarker::new().ok_or(Fault::Unavailable)?;
    let picker = NSOpenPanel::openPanel(mtm);
    picker.setCanChooseDirectories(true);
    picker.setCanChooseFiles(true);
    picker.setAllowsMultipleSelection(true);
    picker.setResolvesAliases(false);
    if picker.runModal() != NSModalResponseOK {
        return Err(Fault::Cancelled);
    }
    let urls = picker.URLs();
    if urls.count() > 32 {
        return Err(Fault::Limit);
    }
    (0..urls.count())
        .map(|i| {
            urls.objectAtIndex(i)
                .to_file_path()
                .ok_or(Fault::InvalidPath)
        })
        .collect()
}

pub fn destination(window: &WebviewWindow) -> Result<PathBuf> {
    let (send, receive) = sync_channel(1);
    window
        .run_on_main_thread(move || {
            let _ = send.send(save_dialog());
        })
        .map_err(|_| Fault::Unavailable)?;
    receive
        .recv_timeout(std::time::Duration::from_secs(600))
        .map_err(|_| Fault::Timeout)?
}
fn save_dialog() -> Result<PathBuf> {
    let mtm = MainThreadMarker::new().ok_or(Fault::Unavailable)?;
    let picker = objc2_app_kit::NSSavePanel::savePanel(mtm);
    if picker.runModal() != NSModalResponseOK {
        return Err(Fault::Cancelled);
    }
    picker
        .URL()
        .and_then(|url| url.to_file_path())
        .ok_or(Fault::InvalidPath)
}
