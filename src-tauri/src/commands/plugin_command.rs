use super::workspace_command::{while_closed, with_tool, Response, ServerTool, Shared};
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
        Some(id) => with_tool(state, id, ServerTool::Plugins, load).await,
        None => while_closed(state, load).await,
    }
}

#[tauri::command]
pub async fn install_plugin(
    state: Shared<'_>,
    id: String,
    local_path: String,
    name: String,
) -> Response<()> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::install_plugin(&local_path, &name)
    })
    .await
}

#[tauri::command]
pub async fn uninstall_plugin(state: Shared<'_>, id: String, name: String) -> Response<()> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::uninstall_plugin(&name)
    })
    .await
}

#[tauri::command]
pub async fn enable_plugin(state: Shared<'_>, id: String, name: String) -> Response<()> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::enable_plugin(&name)
    })
    .await
}

#[tauri::command]
pub async fn disable_plugin(state: Shared<'_>, id: String, name: String) -> Response<()> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::disable_plugin(&name)
    })
    .await
}

#[tauri::command]
pub async fn run_plugin(
    state: Shared<'_>,
    id: String,
    name: String,
    input: String,
) -> Response<PluginResult> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::execute_plugin(&name, &input)
    })
    .await
}

// A prompt reply has its own request ID. It must be able to unblock a running
// plugin without trying to reacquire the workspace lock it is holding.
#[tauri::command]
pub async fn respond_to_plugin_prompt(id: String, value: Value) -> Result<(), InvokeError> {
    plugin_service::respond_to_prompt(&id, value).into_invoke_err()
}

#[tauri::command]
pub async fn register_plugin_cron(
    state: Shared<'_>,
    id: String,
    name: String,
    schedule: String,
    entry: String,
    label: String,
) -> Response<()> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::register_cron(&name, &schedule, &entry, &label)
    })
    .await
}

#[tauri::command]
pub async fn unregister_plugin_cron(
    state: Shared<'_>,
    id: String,
    name: String,
    label: String,
) -> Response<()> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::unregister_single_cron(&name, &label)
    })
    .await
}

#[tauri::command]
pub async fn list_registered_crons(state: Shared<'_>, id: String) -> Response<Vec<String>> {
    with_tool(
        state,
        id,
        ServerTool::Plugins,
        plugin_service::list_registered_crons,
    )
    .await
}

#[tauri::command]
pub async fn pull_plugin(
    state: Shared<'_>,
    id: String,
    local_path: String,
    name: String,
) -> Response<()> {
    with_tool(state, id, ServerTool::Plugins, move || {
        plugin_service::pull_plugin(&local_path, &name)
    })
    .await
}

#[tauri::command]
pub fn open_plugin_in_editor(local_path: &str, name: &str) -> Result<(), InvokeError> {
    let dir = std::path::Path::new(local_path).join(name);
    let dir_str = dir.to_string_lossy().to_string();
    // Try VS Code first, fallback to system open
    if std::process::Command::new("code")
        .arg(&dir_str)
        .spawn()
        .is_ok()
    {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg(&dir_str)
        .spawn()
        .map_err(|e| InvokeError::from(e.to_string()))?;
    #[cfg(target_os = "windows")]
    std::process::Command::new("explorer")
        .arg(&dir_str)
        .spawn()
        .map_err(|e| InvokeError::from(e.to_string()))?;
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open")
        .arg(&dir_str)
        .spawn()
        .map_err(|e| InvokeError::from(e.to_string()))?;
    Ok(())
}
