mod launch;
mod panel;
#[path = "../../../crates/eddie-host/src/pty/mod.rs"]
mod pty;
mod public_help;
#[path = "../../../apps/desktop/shop.rs"]
mod trial;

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
    let mode = std::env::args().nth(1);
    if mode.as_deref() == Some("--public-help") {
        public_help::run(&shop).expect("Public CLI help probe failed");
        return;
    }
    let mut context = tauri::generate_context!();
    let mut builder = tauri::Builder::default();
    if matches!(mode.as_deref(), Some("--trial" | "--check-trial")) {
        let trial = trial::Trial::open(&shop).expect("Missing S7 baseline");
        trial.verify().expect("Invalid S7 baseline");
        let window = &mut context.config_mut().app.windows[0];
        window.url = tauri::WebviewUrl::App("trial.html".into());
        window.title = "Eddie · shop".into();
        window.min_width = Some(1000.);
        window.min_height = Some(570.);
        for asset in [
            "trial.html",
            "trial.js",
            "trial.css",
            "reader.css",
            "sidebar.css",
            "xterm.css",
        ] {
            assert!(
                context
                    .assets()
                    .get(&asset.into())
                    .is_some_and(|bytes| !bytes.is_empty()),
                "Missing local trial asset"
            );
        }
        if mode.as_deref() == Some("--check-trial") {
            println!("T114: embedded assets, 7 S7 files, handler line 52, HEAD, index and worktree verified. No window or CLI started.");
            return;
        }
        builder = builder.manage(trial);
    }
    let panel = panel::Panel {
        shop,
        slot: Default::default(),
    };
    builder
        .manage(panel)
        .invoke_handler(tauri::generate_handler![
            panel::requested,
            panel::start,
            panel::pull,
            panel::resize,
            panel::input,
            panel::stop,
            trial::trial_open,
            trial::trial_read
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if confirm_stop(window.app_handle()) {
                    api.prevent_close();
                }
            }
        })
        .build(context)
        .expect("Terminal window failed")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                if confirm_stop(app) {
                    api.prevent_exit();
                }
            }
        });
}
