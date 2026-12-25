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
