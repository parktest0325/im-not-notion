use super::workspace_command::{with_workspace, Response, ServerTool, Shared};
use crate::services::{server_service, visitor_service};
use crate::types::visits::{VisitQuery, VisitReport};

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

// B74. No path or query text supplied by the webview.
#[tauri::command]
pub async fn visitor_report(
    state: Shared<'_>,
    id: String,
    query: VisitQuery,
    map_country: Option<String>,
) -> Response<VisitReport> {
    with_workspace(state, id, move |workspace| {
        ServerTool::Visitors.check(workspace)?;
        visitor_service::report(workspace, query, map_country)
    })
    .await
}

// B170. A missing query reads local preferences. An empty set clears them.
#[tauri::command]
pub async fn visitor_filters(
    state: Shared<'_>,
    id: String,
    query: Option<VisitQuery>,
) -> Response<Option<VisitQuery>> {
    with_workspace(state, id, move |workspace| {
        ServerTool::Visitors.check(workspace)?;
        visitor_service::preferences(workspace, query)
    })
    .await
}

// B169. Resolve the historical URL and ID in the current workspace only.
#[tauri::command]
pub async fn visitor_post(
    state: Shared<'_>,
    id: String,
    path: String,
    post_id: Option<String>,
) -> Response<String> {
    with_workspace(state, id, move |workspace| {
        ServerTool::Visitors.check(workspace)?;
        visitor_service::post(workspace, &path, post_id.as_deref())
    })
    .await
}

// B93. The webview never supplies a management URL or a database path.
#[tauri::command]
pub async fn community(
    state: Shared<'_>,
    id: String,
    action: crate::services::community_service::Action,
) -> Response<serde_json::Value> {
    with_workspace(state, id, move |workspace| {
        ServerTool::Community.check(workspace)?;
        crate::services::community_service::run(workspace, action)
    })
    .await
}

// B151. The current workspace determines the site, config and loopback port.
#[tauri::command]
pub async fn notification_settings(
    state: Shared<'_>,
    id: String,
    action: serde_json::Value,
) -> Response<serde_json::Value> {
    with_workspace(state, id, move |workspace| {
        ServerTool::Notifications.check(workspace)?;
        crate::services::notification_service::run(workspace, action)
    })
    .await
}

// B153. An existing innk site connection can prepare an attribution-only redirect.
#[tauri::command]
pub async fn prepare_site_visit(state: Shared<'_>, id: String, path: String) -> Response<String> {
    with_workspace(state, id, move |workspace| {
        ServerTool::Visitors.check(workspace)?;
        crate::services::visitor_service::prepare_visit(workspace, path)
    })
    .await
}
