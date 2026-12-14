use super::workspace_command::{while_closed, with_workspace, Response, Shared};
use crate::services::plugin_service;
use crate::types::plugin::{PluginInfo, PluginResult};
use crate::utils::IntoInvokeError;
use serde_json::Value;
use tauri::ipc::InvokeError;

#[tauri::command]
pub async fn list_plugins(
    state: Shared<'_>,
    id: Option<String>,
    local_path: String,
    compare: Option<bool>,
) -> Response<Vec<PluginInfo>> {
    // B53. On startup the tree and plugin shortcuts share the same SSH session.
    // The settings dialog has its own temporary connection while the workspace is closed.
    let load = move || plugin_service::list_all_plugins(&local_path, compare.unwrap_or(false));
    match id {
        Some(id) => with_workspace(state, id, move |_| load()).await,
        None => while_closed(state, load).await,
    }
}

#[tauri::command]
pub async fn install_plugin(local_path: String, name: String) -> Result<(), InvokeError> {
    // tar 생성/업로드/해제 동안 UI가 멈추지 않도록 blocking pool에서 실행
    tauri::async_runtime::spawn_blocking(move || {
        plugin_service::install_plugin(&local_path, &name)
    })
    .await
    .map_err(|e| InvokeError::from(format!("Install task panicked: {}", e)))?
    .into_invoke_err()
}

#[tauri::command]
pub fn uninstall_plugin(name: &str) -> Result<(), InvokeError> {
    plugin_service::uninstall_plugin(name).into_invoke_err()
}

#[tauri::command]
pub fn enable_plugin(name: &str) -> Result<(), InvokeError> {
    plugin_service::enable_plugin(name).into_invoke_err()
}

#[tauri::command]
pub fn disable_plugin(name: &str) -> Result<(), InvokeError> {
    plugin_service::disable_plugin(name).into_invoke_err()
}

#[tauri::command]
pub async fn run_plugin(name: String, input: String) -> Result<PluginResult, InvokeError> {
    // Run on the blocking pool — execute_plugin blocks on SSH reads and
    // on prompt responses, which would otherwise freeze the Tauri main
    // thread and stop respond_to_plugin_prompt from ever running.
    tauri::async_runtime::spawn_blocking(move || {
        plugin_service::execute_plugin(&name, &input)
    })
    .await
    .map_err(|e| InvokeError::from(format!("Plugin task panicked: {}", e)))?
    .into_invoke_err()
}

#[tauri::command]
pub async fn respond_to_plugin_prompt(id: String, value: Value) -> Result<(), InvokeError> {
    plugin_service::respond_to_prompt(&id, value).into_invoke_err()
}

#[tauri::command]
pub fn register_plugin_cron(name: &str, schedule: &str, entry: &str, label: &str) -> Result<(), InvokeError> {
    plugin_service::register_cron(name, schedule, entry, label).into_invoke_err()
}

#[tauri::command]
pub fn unregister_plugin_cron(name: &str, label: &str) -> Result<(), InvokeError> {
    plugin_service::unregister_single_cron(name, label).into_invoke_err()
}

#[tauri::command]
pub async fn list_registered_crons(state: Shared<'_>, id: String) -> Response<Vec<String>> {
    with_workspace(state, id, |_| plugin_service::list_registered_crons()).await
}

#[tauri::command]
pub async fn pull_plugin(local_path: String, name: String) -> Result<(), InvokeError> {
    tauri::async_runtime::spawn_blocking(move || {
        plugin_service::pull_plugin(&local_path, &name)
    })
    .await
    .map_err(|e| InvokeError::from(format!("Pull task panicked: {}", e)))?
    .into_invoke_err()
}

#[tauri::command]
pub fn open_plugin_in_editor(local_path: &str, name: &str) -> Result<(), InvokeError> {
    let dir = std::path::Path::new(local_path).join(name);
    let dir_str = dir.to_string_lossy().to_string();
    // Try VS Code first, fallback to system open
    if std::process::Command::new("code").arg(&dir_str).spawn().is_ok() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(&dir_str).spawn()
        .map_err(|e| InvokeError::from(e.to_string()))?;
    #[cfg(target_os = "windows")]
    std::process::Command::new("explorer").arg(&dir_str).spawn()
        .map_err(|e| InvokeError::from(e.to_string()))?;
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(&dir_str).spawn()
        .map_err(|e| InvokeError::from(e.to_string()))?;
    Ok(())
}
