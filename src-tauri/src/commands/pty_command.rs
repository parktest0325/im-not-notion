//! B54. The terminal is an SSH capability of the active workspace.
use super::workspace_command::{with_tool, Response, ServerTool, Shared};
use crate::services::{config_service::get_app_config, pty_service};
use crate::utils::IntoInvokeError;
use anyhow::Context;
use tauri::ipc::{Channel, InvokeError};

#[tauri::command]
pub async fn start_pty_cmd(
    state: Shared<'_>,
    id: String,
    cols: u32,
    rows: u32,
    on_event: Channel<String>,
) -> Response<()> {
    with_tool(state, id.clone(), ServerTool::Terminal, move || {
        let ssh = get_app_config()?
            .get_active_ssh_config()
            .context("SSH 연결을 확인하세요.")?;
        pty_service::start_pty(
            id,
            &ssh,
            cols,
            rows,
            Box::new(move |text| on_event.send(text).is_ok()),
        )
    })
    .await
}

// PTY input and resize use the dedicated I/O thread. Avoid waiting behind a
// long SFTP operation. The handle checks its owner before accepting messages.
#[tauri::command]
pub fn write_pty_cmd(id: &str, data: String) -> Result<(), InvokeError> {
    pty_service::write_pty(id, data.as_bytes()).into_invoke_err()
}

#[tauri::command]
pub fn resize_pty_cmd(id: &str, cols: u32, rows: u32) -> Result<(), InvokeError> {
    pty_service::resize_pty(id, cols, rows).into_invoke_err()
}

#[tauri::command]
pub fn stop_pty_cmd(id: &str) -> Result<(), InvokeError> {
    pty_service::stop_pty(Some(id)).into_invoke_err()
}
