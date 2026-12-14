use super::workspace_command::{background, with_workspace, Response, ServerTool, Shared};
use crate::services::plugin_service;
use crate::services::plugin_service::{CronScheduler, PluginSite};
use crate::types::plugin::{PluginInfo, PluginResult};
use crate::utils::IntoInvokeError;
use serde_json::Value;
use tauri::ipc::InvokeError;

// B55. Resolve the engine and site root only while the initiating workspace is current.
pub(super) async fn with_plugins<T: Send + 'static>(
    state: Shared<'_>,
    id: String,
    task: impl FnOnce(&PluginSite) -> anyhow::Result<T> + Send + 'static,
) -> Response<T> {
    with_workspace(state, id, move |w| {
        ServerTool::Plugins.check(w)?;
        task(&PluginSite::opened(w)?)
    })
    .await
}

#[tauri::command]
pub async fn list_plugins(
    state: Shared<'_>,
    id: Option<String>,
    local_path: String,
    compare: Option<bool>,
) -> Response<Vec<PluginInfo>> {
    // B53. On startup the tree and plugin shortcuts share the same SSH session.
    // B68. The settings dialog uses its own temporary connection.
    let load = move |site: &PluginSite| {
        plugin_service::list_all_plugins(site, &local_path, compare.unwrap_or(false))
    };
    match id {
        Some(id) => with_plugins(state, id, load).await,
        None => background(plugin_service::settings_plugins).await,
    }
}

#[tauri::command]
pub async fn install_plugin(
    state: Shared<'_>,
    id: String,
    local_path: String,
    name: String,
    sync_key: String,
) -> Response<()> {
    with_plugins(state, id, move |site| {
        plugin_service::synchronize(site, &local_path, &name, &sync_key, true)
    })
    .await
}

#[tauri::command]
pub async fn uninstall_plugin(state: Shared<'_>, id: String, name: String) -> Response<()> {
    with_plugins(state, id, move |site| {
        plugin_service::uninstall_plugin(site, &name)
    })
    .await
}

#[tauri::command]
pub async fn enable_plugin(state: Shared<'_>, id: String, name: String) -> Response<()> {
    with_plugins(state, id, move |site| {
        plugin_service::enable_plugin(site, &name)
    })
    .await
}

#[tauri::command]
pub async fn disable_plugin(state: Shared<'_>, id: String, name: String) -> Response<()> {
    with_plugins(state, id, move |site| {
        plugin_service::disable_plugin(site, &name)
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
    with_plugins(state, id, move |site| {
        plugin_service::execute_plugin(site, &name, &input)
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
    trigger_id: String,
) -> Response<()> {
    with_plugins(state, id, move |site| {
        CronScheduler(site).toggle(&name, &trigger_id, true)
    })
    .await
}

#[tauri::command]
pub async fn unregister_plugin_cron(
    state: Shared<'_>,
    id: String,
    name: String,
    trigger_id: String,
) -> Response<()> {
    with_plugins(state, id, move |site| {
        CronScheduler(site).toggle(&name, &trigger_id, false)
    })
    .await
}

#[tauri::command]
pub async fn list_registered_crons(state: Shared<'_>, id: String) -> Response<Vec<String>> {
    with_plugins(state, id, |site| CronScheduler(site).list()).await
}

#[tauri::command]
pub async fn pull_plugin(
    state: Shared<'_>,
    id: String,
    local_path: String,
    name: String,
    sync_key: String,
) -> Response<()> {
    with_plugins(state, id, move |site| {
        plugin_service::synchronize(site, &local_path, &name, &sync_key, false)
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
