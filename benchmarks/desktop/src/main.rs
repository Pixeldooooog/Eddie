mod samples;
mod timing;

use std::path::PathBuf;
use tauri::{ipc::Response, State, WebviewWindow};

fn local(window: &WebviewWindow) -> Result<(), &'static str> {
    let url = window.url().map_err(|_| "no URL")?;
    if window.label() == "main" && url.scheme() == "tauri" && url.host_str() == Some("localhost") {
        Ok(())
    } else {
        Err("unexpected origin")
    }
}

#[tauri::command]
fn scenario(
    window: WebviewWindow,
    fixture: State<'_, samples::Fixture>,
) -> Result<&'static str, &'static str> {
    local(&window)?;
    Ok(fixture.name)
}

#[tauri::command]
async fn read_part(
    window: WebviewWindow,
    fixture: State<'_, samples::Fixture>,
    index: usize,
    offset: u64,
) -> Result<Response, &'static str> {
    local(&window)?;
    let files = fixture.inner().clone();
    tauri::async_runtime::spawn_blocking(move || files.read(index, offset).map(Response::new))
        .await
        .map_err(|_| "read failed")?
}

#[tauri::command]
fn observe(window: WebviewWindow, event: timing::Observation) -> Result<(), &'static str> {
    local(&window)?;
    timing::observe(event)
}

fn main() {
    let Some(path) = std::env::var_os("EDDIE_SAMPLE_DIR") else {
        eprintln!("Use the benchmark launcher with S0, S1, S2 or S4.");
        std::process::exit(2);
    };
    let fixture = samples::Fixture::new(PathBuf::from(path)).unwrap_or_else(|e| {
        eprintln!("Invalid generated sample: {e}");
        std::process::exit(2);
    });
    tauri::Builder::default()
        .manage(fixture)
        .invoke_handler(tauri::generate_handler![scenario, read_part, observe])
        .run(tauri::generate_context!())
        .expect("desktop probe failed");
}
