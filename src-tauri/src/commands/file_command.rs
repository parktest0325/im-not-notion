use super::plugin_command::with_plugins;
use super::workspace_command::{with_workspace, Response, Shared};
use crate::services::file_service;

#[tauri::command]
pub async fn toggle_hidden_file(
    shared: Shared<'_>,
    id: String,
    path: String,
    state: bool,
) -> Response<()> {
    with_workspace(shared, id, move |w| w.toggle_hugo_hidden(&path, state)).await
}

#[tauri::command]
pub async fn download_remote_files(
    state: Shared<'_>,
    id: String,
    items: Vec<(String, String)>,
) -> Response<Vec<Result<(), String>>> {
    // B57. Resolve the same installed site for downloads as for the run action.
    with_plugins(state, id, move |site| Ok(site.download(items))).await
}

#[tauri::command]
pub async fn sync_pasted_refs(
    state: Shared<'_>,
    id: String,
    file_path: String,
    pasted_text: String,
) -> Response<String> {
    with_workspace(state, id, move |w| {
        file_service::sync_pasted_refs(w, &file_path, &pasted_text)
    })
    .await
}
