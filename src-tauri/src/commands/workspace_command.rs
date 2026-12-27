//! CMS-04, CMS-05. Keep blocking SFTP and disk I/O off the webview thread.
use crate::services::{
    config_service,
    file_service::{after_manual_save, FileSystemNode, PostSave},
    plugin_service::after_event,
    tree_service::{self, ContentTree},
    workspace_service::{self, OpenedWorkspace, SavedSite},
};
use crate::types::plugin::HookEvent;
use anyhow::{Context, Result};
use im_not_notion::workspace::{
    Conflict, FolderDocument, FolderScan, FolderStats, Workspace, WorkspaceDocument, WorkspaceMatch,
};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{command, State};
use typeshare::typeshare;

#[derive(Default)]
pub struct WorkspaceState {
    active: Mutex<Option<Workspace>>,
    // B192. Closing the dialog stops further SFTP reads without waiting on I/O.
    folder_request: Mutex<Option<String>>,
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

// B54. The opened workspace is the authority for server tools too. Waiting
// for I/O must not let a subsequent connection inherit a previous request.
#[derive(Clone, Copy)]
pub(super) enum ServerTool {
    Terminal,
    Explorer,
    Plugins,
    Restart,
    Visitors,
    Community,
    Notifications,
}

impl ServerTool {
    pub(super) fn check(self, workspace: &Workspace) -> Result<()> {
        let caps = &workspace.info.capabilities;
        let supported = match self {
            Self::Terminal => caps.terminal,
            Self::Explorer => caps.file_explorer,
            Self::Plugins => caps.plugins,
            Self::Restart => caps.server_restart,
            Self::Visitors => caps.visitor_stats,
            Self::Community => caps.community,
            Self::Notifications => caps.notifications,
        };
        anyhow::ensure!(supported, "이 연결에서 지원하지 않는 서버 도구입니다.");
        Ok(())
    }
}

pub(super) async fn with_tool<T: Send + 'static>(
    state: Shared<'_>,
    id: String,
    tool: ServerTool,
    task: impl FnOnce() -> Result<T> + Send + 'static,
) -> Response<T> {
    with_workspace(state, id, move |workspace| {
        tool.check(workspace)?;
        task()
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
        crate::services::pty_service::stop_pty(Some(&id))?;
        *active = None;
        config_service::disconnect();
        Ok(())
    })
    .await
}

// B54. Resolve the tree backend only after checking the workspace ID.
async fn with_tree<T: Send + 'static>(
    state: Shared<'_>,
    id: String,
    task: impl FnOnce(&Workspace, &dyn ContentTree) -> Result<T> + Send + 'static,
) -> Response<T> {
    with_workspace(state, id, move |w| {
        tree_service::with_tree(w, |tree| task(w, tree))
    })
    .await
}

#[command]
pub async fn workspace_list(
    state: Shared<'_>,
    id: String,
    directory: String,
) -> Response<Vec<FileSystemNode>> {
    with_tree(state, id, move |_, tree| tree.list(&directory)).await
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

// B47, B54. File and folder operations share one backend-specific policy.
#[command]
pub async fn workspace_move(
    state: Shared<'_>,
    id: String,
    path: String,
    destination: String,
    directory: bool,
    revision: Option<String>,
) -> Response<()> {
    with_tree(state, id, move |w, tree| {
        tree.move_entry(&path, &destination, directory, revision.as_deref())?;
        after_event(
            w,
            HookEvent::AfterFileMove,
            serde_json::json!({"src":format!("/{path}"), "dst":format!("/{destination}")}),
        );
        Ok(())
    })
    .await
}

#[command]
pub async fn workspace_remove(
    state: Shared<'_>,
    id: String,
    path: String,
    directory: bool,
    revision: Option<String>,
) -> Response<()> {
    with_tree(state, id, move |w, tree| {
        tree.remove(&path, directory, revision.as_deref())?;
        after_event(
            w,
            HookEvent::AfterFileDelete,
            serde_json::json!({"path": format!("/{path}")}),
        );
        Ok(())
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

// B161, B162. Only a directory is accepted. The workspace chooses the filename.
#[command]
pub async fn workspace_folder(
    state: Shared<'_>,
    id: String,
    directory: String,
) -> Response<FolderDocument> {
    with_workspace(state, id, move |w| w.folder(&directory)).await
}

#[command]
pub fn workspace_cancel_folder_stats(state: Shared<'_>, ticket: String) {
    let mut current = state
        .folder_request
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if current.as_ref() == Some(&ticket) {
        *current = None;
    }
}

// B192. A count never participates in opening or saving the folder policy.
#[command]
pub async fn workspace_folder_stats(
    state: Shared<'_>,
    id: String,
    directory: String,
    ticket: String,
) -> Response<FolderStats> {
    let shared = Arc::clone(&state);
    *shared
        .folder_request
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = Some(ticket.clone());
    background(move || {
        let mut scan = None;
        loop {
            let active = shared.active.lock().unwrap_or_else(|p| p.into_inner());
            let workspace = current(&active, &id)?;
            anyhow::ensure!(
                shared
                    .folder_request
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .as_ref()
                    == Some(&ticket),
                "폴더 집계를 취소했습니다."
            );
            if scan.is_none() {
                scan = Some(FolderScan::start(workspace, &directory)?);
            }
            if let Some(stats) = scan.as_mut().unwrap().advance(workspace)? {
                return Ok(stats);
            }
            drop(active);
            std::thread::yield_now();
        }
    })
    .await
}

#[command]
pub async fn workspace_save_folder(
    state: Shared<'_>,
    id: String,
    directory: String,
    revision: String,
    text: String,
) -> Response<()> {
    with_workspace(state, id, move |w| {
        w.save_folder(&directory, &revision, &text)
    })
    .await
}

// B79. Keep password hashing on a background thread in the desktop app.
#[command]
pub async fn workspace_hash_post_password(
    state: Shared<'_>,
    id: String,
    password: String,
) -> Response<String> {
    with_workspace(state, id, move |w| w.hash_post_password(&password)).await
}

#[command]
pub async fn workspace_create(
    state: Shared<'_>,
    id: String,
    path: String,
    directory: bool,
    title: Option<String>,
) -> Response<String> {
    with_tree(state, id, move |w, tree| {
        let created = tree.create(&path, directory, title.as_deref())?;
        after_event(
            w,
            HookEvent::AfterFileCreate,
            serde_json::json!({"path":format!("/{created}")}),
        );
        Ok(created)
    })
    .await
}

#[typeshare]
#[derive(Serialize)]
pub struct WorkspaceSave {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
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
        let (mut document, submitted, mut synced) = w.save_with_images(&path, &revision, edits)?;
        if manual
            && w.policy_directory(&path).is_none()
            && w.info.remote
            && (w.info.capabilities.sync_images || w.info.capabilities.plugins)
        {
            match after_manual_save(w, &document) {
                Ok(PostSave::Unchanged) => (),
                Ok(PostSave::Reload) => document = w.read(&path)?,
                Err(error) if error.is::<Conflict>() => return Err(error),
                Ok(PostSave::Incomplete) | Err(_) => synced = false,
            }
        }
        Ok(WorkspaceSave {
            title: document.title,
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
pub async fn workspace_discard_images(state: Shared<'_>, id: String, path: String) -> Response<()> {
    with_workspace(state, id, move |w| w.discard_images(&path)).await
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

    #[test]
    fn b54_tools_check_individual_capabilities_after_resolving_the_workspace() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut w = Workspace::open(Store::local(dir.path())?, WorkspaceProfile::Markdown, None)?;
        use ServerTool::*;
        for tool in [Explorer, Terminal, Plugins, Restart, Visitors, Community] {
            assert!(tool.check(&w).is_err());
        }
        // A future engine could supply plugin hooks without process management.
        w.info.capabilities.plugins = true;
        w.info.capabilities.file_explorer = true;
        Plugins.check(&w)?;
        Explorer.check(&w)?;
        assert!(Restart.check(&w).is_err());
        assert!(Terminal.check(&w).is_err());
        let id = w.info.id.clone();
        let active = Some(w);
        assert!(current(&active, "previous").is_err());
        Plugins.check(current(&active, &id)?)?;
        Ok(())
    }
}
