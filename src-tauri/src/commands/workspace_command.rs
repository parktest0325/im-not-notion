//! CMS-04, CMS-05. Keep blocking SFTP and disk I/O off the webview thread.
use crate::services::{
    config_service,
    file_service::after_hugo_save,
    workspace_service::{self, OpenedWorkspace, SavedSite},
};
use anyhow::{Context, Result};
use im_not_notion::workspace::{
    Conflict, Workspace, WorkspaceDocument, WorkspaceEntry, WorkspaceMatch,
};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{command, State};
use typeshare::typeshare;

#[derive(Default)]
pub struct WorkspaceState {
    active: Mutex<Option<Workspace>>,
}

pub(super) type Shared<'a> = State<'a, Arc<WorkspaceState>>;

#[typeshare]
#[derive(Serialize)]
pub struct WorkspaceError {
    message: String,
    conflict: bool,
}

impl From<anyhow::Error> for WorkspaceError {
    fn from(error: anyhow::Error) -> Self {
        let conflict = error.is::<Conflict>();
        Self {
            message: if conflict {
                error.to_string()
            } else {
                format!("{error:#}")
            },
            conflict,
        }
    }
}

pub(super) type Response<T> = std::result::Result<T, WorkspaceError>;

pub(super) async fn background<T: Send + 'static>(
    task: impl FnOnce() -> Result<T> + Send + 'static,
) -> Response<T> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .context("작업을 완료하지 못했습니다.")?
        .map_err(Into::into)
}

fn current<'a>(active: &'a Option<Workspace>, id: &str) -> Result<&'a Workspace> {
    active
        .as_ref()
        .filter(|w| w.info.id == id)
        .context("작업 폴더가 변경되었습니다. 다시 열어 주세요.")
}

pub(super) async fn with_workspace<T: Send + 'static>(
    state: Shared<'_>,
    id: String,
    task: impl FnOnce(&Workspace) -> Result<T> + Send + 'static,
) -> Response<T> {
    let shared = Arc::clone(&state);
    background(move || {
        let active = shared.active.lock().unwrap_or_else(|p| p.into_inner());
        let workspace = current(&active, &id)?;
        task(workspace)
    })
    .await
}

// All site edits and connections share this lock with the editor. A late settings
// request cannot repoint an open document at a different server.
pub(super) async fn while_closed<T: Send + 'static>(
    state: Shared<'_>,
    task: impl FnOnce() -> Result<T> + Send + 'static,
) -> Response<T> {
    let shared = Arc::clone(&state);
    background(move || {
        let active = shared.active.lock().unwrap_or_else(|p| p.into_inner());
        ensure_closed(&active)?;
        task()
    })
    .await
}

fn ensure_closed(active: &Option<Workspace>) -> Result<()> {
    anyhow::ensure!(active.is_none(), "현재 작업을 닫은 후 서버를 변경하세요.");
    Ok(())
}

#[command]
pub async fn workspace_sites(state: Shared<'_>) -> Response<Vec<SavedSite>> {
    // B45. A temporary SSH login for the settings dialog ends when we return to the editor.
    while_closed(state, || {
        config_service::disconnect();
        workspace_service::available_sites()
    })
    .await
}

async fn open(
    state: Shared<'_>,
    task: impl FnOnce() -> Result<(Workspace, OpenedWorkspace)> + Send + 'static,
) -> Response<OpenedWorkspace> {
    let shared = Arc::clone(&state);
    background(move || {
        let mut active = shared.active.lock().unwrap_or_else(|p| p.into_inner());
        ensure_closed(&active)?;
        let (workspace, opened) = task()?;
        *active = Some(workspace);
        Ok(opened)
    })
    .await
}

#[command]
pub async fn workspace_open_server(
    state: Shared<'_>,
    server_id: String,
) -> Response<OpenedWorkspace> {
    open(state, move || workspace_service::open_server(&server_id)).await
}

#[command]
pub async fn workspace_close(state: Shared<'_>, id: String) -> Response<()> {
    let shared = Arc::clone(&state);
    background(move || {
        let mut active = shared.active.lock().unwrap_or_else(|p| p.into_inner());
        current(&active, &id)?;
        *active = None;
        config_service::disconnect();
        Ok(())
    })
    .await
}

#[command]
pub async fn workspace_list(
    state: Shared<'_>,
    id: String,
    directory: String,
) -> Response<Vec<WorkspaceEntry>> {
    with_workspace(state, id, move |w| w.list(&directory)).await
}

// B46, CMS-13. Search has the same workspace ID check as file reads.
#[command]
pub async fn workspace_search(
    state: Shared<'_>,
    id: String,
    query: String,
    tags: Vec<String>,
    match_all: bool,
) -> Response<Vec<WorkspaceMatch>> {
    with_workspace(state, id, move |w| {
        workspace_service::search(w, &query, &tags, match_all)
    })
    .await
}

// B47, CMS-14. Files use workspace_move so a rename preserves their attachments.
#[command]
pub async fn workspace_mkdir(state: Shared<'_>, id: String, path: String) -> Response<()> {
    with_workspace(state, id, move |w| w.create_directory(&path)).await
}

#[command]
pub async fn workspace_move_folder(
    state: Shared<'_>,
    id: String,
    path: String,
    destination: String,
) -> Response<()> {
    with_workspace(state, id, move |w| w.move_directory(&path, &destination)).await
}

#[command]
pub async fn workspace_remove(
    state: Shared<'_>,
    id: String,
    path: String,
    directory: bool,
    revision: Option<String>,
) -> Response<()> {
    with_workspace(state, id, move |w| {
        w.remove_entry(&path, directory, revision.as_deref())
    })
    .await
}

#[command]
pub async fn workspace_read(
    state: Shared<'_>,
    id: String,
    path: String,
) -> Response<WorkspaceDocument> {
    with_workspace(state, id, move |w| w.read(&path)).await
}

#[command]
pub async fn workspace_create(
    state: Shared<'_>,
    id: String,
    path: String,
    title: String,
) -> Response<WorkspaceDocument> {
    with_workspace(state, id, move |w| w.create(&path, &title)).await
}

#[typeshare]
#[derive(Serialize)]
pub struct WorkspaceSave {
    pub revision: String,
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub synced: bool,
}

#[command]
pub async fn workspace_save(
    state: Shared<'_>,
    id: String,
    path: String,
    revision: String,
    edits: Vec<inn_agent::Edit>,
    manual: bool,
) -> Response<WorkspaceSave> {
    with_workspace(state, id, move |w| {
        // B53. The webview and workspace both retain the submitted text on success.
        let (mut document, submitted) = w.save_edits(&path, &revision, edits)?;
        let mut synced = true;
        if manual && w.info.hugo_tools {
            synced = match after_hugo_save(w, &document) {
                Ok(synced) => synced,
                Err(error) if error.is::<Conflict>() => return Err(error),
                Err(_) => false,
            };
            if synced {
                // The existing Hugo sync may update image references.
                document = w.read(&path)?;
            }
        }
        Ok(WorkspaceSave {
            text: (submitted != document.revision).then_some(document.text),
            revision: document.revision,
            hidden: document.hidden,
            page_url: document.page_url,
            synced,
        })
    })
    .await
}

#[command]
pub async fn workspace_move(
    state: Shared<'_>,
    id: String,
    path: String,
    revision: String,
    destination: String,
) -> Response<WorkspaceDocument> {
    with_workspace(state, id, move |w| {
        w.move_post(&path, &revision, &destination)
    })
    .await
}

#[command]
pub async fn workspace_image(
    state: Shared<'_>,
    id: String,
    path: String,
    link: String,
) -> Response<String> {
    with_workspace(state, id, move |w| w.image(&path, &link)).await
}

#[command]
pub async fn workspace_attach(
    state: Shared<'_>,
    id: String,
    path: String,
    revision: String,
    bytes: Vec<u8>,
) -> Response<String> {
    with_workspace(state, id, move |w| w.attach(&path, &revision, &bytes)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use im_not_notion::workspace::{Store, WorkspaceProfile};

    #[test]
    fn old_workspace_requests_never_apply_to_the_next_folder() {
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            Workspace::open(
                Store::local(dir.path()).unwrap(),
                WorkspaceProfile::Markdown,
                None,
            )
            .unwrap()
        };
        let old = open().info.id;
        let active = Some(open());
        assert!(ensure_closed(&active).is_err());
        assert!(ensure_closed(&None).is_ok());
        assert!(current(&active, &old).is_err());
        assert!(current(&active, &active.as_ref().unwrap().info.id).is_ok());
        assert!(current(&None, &old).is_err());
    }
}
