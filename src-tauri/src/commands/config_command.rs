use super::workspace_command::{background, while_closed, with_workspace, Response, Shared};
use crate::services::config_service::{
    self, get_download_path as get_dl_path, save_download_path as save_dl_path,
    save_plugin_local_path as save_plugin_path,
};
use crate::types::config::{
    client_config::SaveSettings, AppConfig, ClientConfig, ServerConfig, ServerEntry,
};
use crate::utils::IntoInvokeError;
use tauri::{command, ipc::InvokeError};

/// CMS-05. The full list is needed only in the settings dialog.
#[command]
pub async fn load_config() -> Response<AppConfig> {
    // B45. This is a read-only snapshot. Mutations still require a closed workspace.
    background(config_service::get_app_config).await
}

#[command]
pub async fn save_servers(state: Shared<'_>, servers: Vec<ServerEntry>) -> Response<AppConfig> {
    while_closed(state, move || config_service::save_servers(servers)).await
}

#[command]
pub async fn inspect_site(entry: ServerEntry) -> Response<config_service::preview::SitePreview> {
    background(move || config_service::preview::inspect(entry)).await
}

// B186. The preview session is independent of the workspace holding unsaved edits.
#[command]
pub async fn inspect_explorer(
    root: String,
    config: String,
    token: Option<String>,
) -> Response<crate::services::workspace_service::ExplorerSource> {
    background(move || crate::services::workspace_service::inspect_explorer(root, config, token))
        .await
}

#[command]
pub fn validate_explorer(
    sections: Vec<crate::types::config::cms_config::ExplorerSection>,
    root: Option<crate::types::config::cms_config::ExplorerRoot>,
    folders_only: Option<bool>,
    hugo_hidden: Option<String>,
) -> Result<(), InvokeError> {
    use crate::types::config::cms_config::{validate_layout, CmsConfig};
    let Some(hidden) = hugo_hidden else {
        return validate_layout(&sections, root.as_ref(), folders_only).into_invoke_err();
    };
    let mut cms = CmsConfig {
        explorer_sections: sections,
        explorer_root: root,
        explorer_folders_only: folders_only,
        ..Default::default()
    };
    cms.hugo_config.hidden_path = hidden.trim().to_owned();
    cms.validate_explorer().into_invoke_err()
}

#[command]
pub async fn close_site_preview(token: String) -> Response<()> {
    background(move || {
        config_service::preview::close(&token);
        Ok(())
    })
    .await
}

#[command]
pub async fn save_config(
    state: Shared<'_>,
    server_id: String,
    site: ServerConfig,
    token: String,
) -> Response<AppConfig> {
    while_closed(state, move || {
        config_service::preview::save(&server_id, &token, site)
    })
    .await
}

/// 플러그인 로컬 경로 저장 (ClientConfig만 업데이트)
#[command]
pub fn save_plugin_local_path(path: String) -> Result<(), InvokeError> {
    save_plugin_path(path).into_invoke_err()
}

// B195, B197. Save preferences apply to every workspace on this client.
#[command]
pub async fn client_save_settings(settings: Option<SaveSettings>) -> Response<SaveSettings> {
    background(move || ClientConfig::save_settings(settings)).await
}

/// 다운로드 경로 저장
#[command]
pub fn save_download_path(path: String) -> Result<(), InvokeError> {
    save_dl_path(path).into_invoke_err()
}

/// 다운로드 경로 조회 (빈 값이면 OS 기본 ~/Downloads)
#[command]
pub fn get_download_path() -> String {
    get_dl_path()
}

/// SSH 연결 상태 확인
#[command]
pub async fn check_connection(state: Shared<'_>, id: String) -> Response<bool> {
    with_workspace(state, id, |w| {
        Ok(!w.info.remote || crate::services::ssh_service::is_ssh_connected())
    })
    .await
}
