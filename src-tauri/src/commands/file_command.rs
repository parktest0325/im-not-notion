use super::workspace_command::{with_workspace, Response, Shared};
use crate::services::file_service::{self, FileSystemNode};
use anyhow::ensure;

#[tauri::command]
pub async fn get_file_tree(state: Shared<'_>, id: String) -> Response<Vec<FileSystemNode>> {
    // B53. Keep section scans off the UI thread and tied to the active workspace.
    with_workspace(state, id, file_service::build_file_tree).await
}

#[tauri::command]
pub async fn new_content_for_hugo(
    state: Shared<'_>,
    id: String,
    file_path: String,
) -> Response<String> {
    with_workspace(state, id, move |w| {
        ensure!(w.info.hugo_tools, "등록된 Hugo 연결이 필요합니다.");
        inn_agent::validate(file_path.trim_start_matches('/'))?;
        let path = file_service::create_content(&file_path)?;
        w.update_hugo_cache(&path, None);
        Ok(path)
    })
    .await
}

#[tauri::command]
pub async fn remove_file(state: Shared<'_>, id: String, path: String) -> Response<()> {
    with_workspace(state, id, move |w| {
        ensure!(w.info.hugo_tools, "등록된 Hugo 연결이 필요합니다.");
        inn_agent::validate(path.trim_start_matches('/'))?;
        file_service::remove_content(&path)?;
        w.update_hugo_cache(&path, None);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn move_file_or_folder(
    state: Shared<'_>,
    id: String,
    src: String,
    dst: String,
) -> Response<()> {
    with_workspace(state, id, move |w| {
        inn_agent::validate(src.trim_start_matches('/'))?;
        inn_agent::validate(dst.trim_start_matches('/'))?;
        file_service::move_content(w, &src, &dst)?;
        w.update_hugo_cache(&src, Some(&dst));
        Ok(())
    })
    .await
}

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
pub fn download_remote_files(items: Vec<(String, String)>) -> Vec<Result<(), String>> {
    file_service::download_remote_batch(items)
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
