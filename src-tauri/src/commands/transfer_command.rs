//! B54. Resolve the active explorer before touching its remote tree or files.
use super::workspace_command::{with_tool, Response, ServerTool, Shared};
use tauri::AppHandle;

use crate::services::fs_service::{
    delete_remote as svc_delete_remote, get_home_dir_remote, list_remote_dir as svc_list_remote,
    mkdir_remote as svc_mkdir_remote, move_remote as svc_move_remote, FsEntry,
};
use crate::services::transfer_service::{
    check_download_conflicts as svc_check_download, check_upload_conflicts as svc_check_upload,
    download_to_local as svc_download, upload_to_remote as svc_upload, ConflictItem,
    ConflictPolicy,
};

#[tauri::command]
pub async fn check_upload_conflicts(
    state: Shared<'_>,
    id: String,
    local_paths: Vec<String>,
    remote_dir: String,
) -> Response<Vec<ConflictItem>> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_check_upload(&local_paths, &remote_dir)
    })
    .await
}

#[tauri::command]
pub async fn check_download_conflicts(
    state: Shared<'_>,
    id: String,
    remote_paths: Vec<String>,
    local_dir: String,
) -> Response<Vec<ConflictItem>> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_check_download(&remote_paths, &local_dir)
    })
    .await
}

#[tauri::command]
pub async fn upload_to_remote(
    state: Shared<'_>,
    id: String,
    local_paths: Vec<String>,
    remote_dir: String,
    policy: ConflictPolicy,
    app: AppHandle,
) -> Response<String> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_upload(local_paths, remote_dir, policy, app)
    })
    .await
}

#[tauri::command]
pub async fn download_to_local(
    state: Shared<'_>,
    id: String,
    remote_paths: Vec<String>,
    local_dir: String,
    policy: ConflictPolicy,
    app: AppHandle,
) -> Response<String> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_download(remote_paths, local_dir, policy, app)
    })
    .await
}

#[tauri::command]
pub async fn list_remote_dir(
    state: Shared<'_>,
    id: String,
    path: String,
) -> Response<Vec<FsEntry>> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_list_remote(&path)
    })
    .await
}

#[tauri::command]
pub async fn delete_remote_paths(
    state: Shared<'_>,
    id: String,
    paths: Vec<String>,
) -> Response<()> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_delete_remote(&paths)
    })
    .await
}

#[tauri::command]
pub async fn move_remote_path(
    state: Shared<'_>,
    id: String,
    src: String,
    dst: String,
) -> Response<()> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_move_remote(&src, &dst)
    })
    .await
}

#[tauri::command]
pub async fn mkdir_remote_path(state: Shared<'_>, id: String, path: String) -> Response<()> {
    with_tool(state, id, ServerTool::Explorer, move || {
        svc_mkdir_remote(&path)
    })
    .await
}

#[tauri::command]
pub async fn remote_home_dir(state: Shared<'_>, id: String) -> Response<String> {
    with_tool(state, id, ServerTool::Explorer, get_home_dir_remote).await
}
