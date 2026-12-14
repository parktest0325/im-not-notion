use super::workspace_command::{with_workspace, Response, ServerTool, Shared};
use crate::services::server_service;

// B70. Keep the workspace lock across process selection, validation and restart.
#[tauri::command]
pub async fn restart_server(state: Shared<'_>, id: String) -> Response<()> {
    with_workspace(state, id, |workspace| {
        ServerTool::Restart.check(workspace)?;
        server_service::control(workspace, true).map(drop)
    })
    .await
}

#[tauri::command]
pub async fn check_server(state: Shared<'_>, id: String) -> Response<String> {
    with_workspace(state, id, |workspace| {
        ServerTool::Restart.check(workspace)?;
        server_service::control(workspace, false)
    })
    .await
}
