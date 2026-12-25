use eddie_core::{
    commands::{Fault, Result},
    workspace::{Workspace, VERSION},
};
use serde::Deserialize;
use serde_json::Value;
use tauri::WebviewWindow;

#[derive(Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "camelCase",
    tag = "service",
    content = "args"
)]
pub enum Request {
    Workspace,
}

#[tauri::command]
pub async fn request(window: WebviewWindow, body: Request) -> Result<Value> {
    let label = super::caller(&window)?;
    match body {
        Request::Workspace => serde_json::to_value(Workspace {
            version: VERSION,
            window: label.into(),
            id: "empty".into(),
            generation: 0,
            roots: vec![],
        })
        .map_err(|_| Fault::Invalid),
    }
}
