mod picker;
mod system_open;
mod windows;
use std::sync::Arc;
use tauri::Manager;
mod router;
use eddie_core::commands::Fault;
use tauri::{plugin::Builder, Url};

fn allowed(label: &str, url: &Url) -> bool {
    (label == "main"
        || label
            .strip_prefix("editor-")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())))
        && matches!(
            url.as_str(),
            "tauri://localhost/" | "tauri://localhost/index.html"
        )
}
fn main() {
    let context = tauri::generate_context!();
    if std::env::args().nth(1).as_deref() == Some("--check-assets") {
        for name in ["index.html", "main.js", "icon.png"] {
            assert!(context
                .assets()
                .get(&name.into())
                .is_some_and(|data| !data.is_empty()));
        }
        println!("Embedded Eddie assets verified without opening a window.");
        println!(
            "Eddie {} otto={}",
            env!("CARGO_PKG_VERSION"),
            eddie_host::otto::bundled()
        );
        return;
    }
    let mut pending = system_open::Pending::default();
    tauri::Builder::default()
        .plugin(
            Builder::<tauri::Wry>::new("local")
                .on_navigation(|view, url| allowed(view.label(), url))
                .build(),
        )
        .setup(|app| {
            let data = app.path().app_local_data_dir()?.join("private");
            app.manage(Arc::new(router::Host::new(data, app.path().home_dir()?)));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if windows::confirm(window.app_handle(), window.label()) {
                    api.prevent_close();
                }
            }
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<Arc<router::Host>>().destroy(window.label());
            }
        })
        .invoke_handler(tauri::generate_handler![router::request])
        .build(context)
        .expect("Unable to open Eddie")
        .run(move |app, event| {
            if let tauri::RunEvent::Opened { ref urls } = event {
                pending.receive(urls);
            }
            if matches!(
                event,
                tauri::RunEvent::Opened { .. } | tauri::RunEvent::Ready
            ) {
                pending.flush(app);
            }
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                let mut pending = false;
                for label in app.webview_windows().keys() {
                    pending |= windows::confirm(app, label);
                }
                if pending {
                    api.prevent_exit();
                }
            }
        });
}

fn caller(window: &tauri::WebviewWindow) -> Result<&str, Fault> {
    if window.url().is_ok_and(|url| allowed(window.label(), &url)) {
        Ok(window.label())
    } else {
        Err(Fault::Forbidden)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ws7_reject_remote_content_and_arbitrary_windows() {
        let local = Url::parse("tauri://localhost/").unwrap();
        assert!(allowed("main", &local));
        assert!(allowed("editor-2", &local));
        assert!(!allowed("editor-extra", &local));
        for address in [
            "https://localhost/",
            "tauri://localhost.evil/",
            "tauri://localhost/trial.html",
            "tauri://localhost/?input=x",
            "file:///tmp/example",
        ] {
            assert!(!allowed("main", &Url::parse(address).unwrap()));
        }
    }
}
