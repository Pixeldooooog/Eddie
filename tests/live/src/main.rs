mod launch;
mod panel;
mod paste;
mod pty;
mod public_help;

use tauri::Manager;

fn confirm_stop(app: &tauri::AppHandle) -> bool {
    if !app.state::<panel::Panel>().running() {
        return false;
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.eval("window.dispatchEvent(new Event('confirm-stop'))");
        return true;
    }
    false
}

fn main() {
    let shop = launch::sample().expect("Use the synthetic S7 launcher");
    if std::env::args().nth(1).as_deref() == Some("--public-help") {
        public_help::run(&shop).expect("Public CLI help probe failed");
        return;
    }
    let panel = panel::Panel {
        shop,
        slot: Default::default(),
    };
    tauri::Builder::default()
        .manage(panel)
        .invoke_handler(tauri::generate_handler![
            panel::requested,
            panel::start,
            panel::pull,
            panel::resize,
            panel::input,
            panel::stop
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if confirm_stop(window.app_handle()) {
                    api.prevent_close();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Terminal window failed")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                if confirm_stop(app) {
                    api.prevent_exit();
                }
            }
        });
}
