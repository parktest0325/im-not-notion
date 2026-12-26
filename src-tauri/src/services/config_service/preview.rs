//! B68. Reading another site's settings must not release an open article or its tools.
use super::{get_app_config, site_directory, update_entries, AppConfig, ServerConfig, ServerEntry};
use crate::services::ssh_service;
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use ssh2::Session;
use std::sync::Mutex;

struct Preview {
    token: String,
    config: AppConfig,
    session: Session,
}

// There is one settings editor. A late close notification must only drop its own session.
static EDITING: Mutex<Option<Preview>> = Mutex::new(None);

#[derive(Serialize)]
pub struct SitePreview {
    token: String,
    site: ServerConfig,
}

pub fn inspect(entry: ServerEntry) -> Result<SitePreview> {
    ensure!(entry.local.is_none(), "SSH 연결을 선택하세요.");
    let mut config = update_entries(AppConfig::default(), vec![entry])?;
    let ssh = config
        .get_active_ssh_config()
        .context("SSH 연결을 확인하세요.")?;
    let session = ssh_service::open_session(&ssh, std::time::Duration::from_secs(3))?;
    let sftp = session
        .sftp()
        .context("사이트 설정에 연결하지 못했습니다.")?;
    let dir = site_directory(&sftp, &config)?;
    config.load_server_config(&sftp, &dir)?;
    let token = uuid::Uuid::new_v4().to_string();
    let site = config.to_server_config();
    *EDITING.lock().unwrap_or_else(|p| p.into_inner()) = Some(Preview {
        token: token.clone(),
        config,
        session,
    });
    Ok(SitePreview { token, site })
}

pub fn close(token: &str) {
    let mut editing = EDITING.lock().unwrap_or_else(|p| p.into_inner());
    if editing.as_ref().is_some_and(|p| p.token == token) {
        *editing = None;
    }
}

// B186. Only the current settings dialog may read its own site's layout.
pub(crate) fn session_for(token: &str) -> Result<Session> {
    EDITING
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .filter(|preview| preview.token == token)
        .map(|preview| preview.session.clone())
        .context("사이트 설정을 다시 열어 주세요.")
}

pub fn connection() -> Result<(Session, crate::types::config::CmsConfig)> {
    let editing = EDITING.lock().unwrap_or_else(|p| p.into_inner());
    let preview = editing
        .as_ref()
        .context("사이트 설정을 다시 열어 주세요.")?;
    Ok((preview.session.clone(), preview.config.cms_config.clone()))
}

// Called under while_closed, only after the editor accepted the requested transition.
// Preserve the exact bytes observed on entry so ServerConfig can reject a concurrent write.
pub fn save(id: &str, token: &str, site: ServerConfig) -> Result<AppConfig> {
    let mut config = get_app_config()?;
    let editing = EDITING.lock().unwrap_or_else(|p| p.into_inner());
    let preview = editing
        .as_ref()
        .filter(|p| p.token == token && p.config.active_server == id)
        .context("사이트 설정을 다시 여세요.")?;
    let entry = config
        .servers
        .iter()
        .find(|s| s.id == id)
        .context("연결 목록을 확인하세요.")?;
    ensure!(
        serde_json::to_value(entry)? == serde_json::to_value(&preview.config.servers[0])?,
        "접속 정보가 바뀌었습니다. 사이트 설정을 다시 여세요."
    );
    config.active_server = id.to_owned();
    config.site_source.clone_from(&preview.config.site_source);
    config.cms_config.clone_from(&preview.config.cms_config);
    config.shortcuts.clone_from(&preview.config.shortcuts);
    ssh_service::use_session(preview.session.clone());
    drop(editing);
    super::cache(config);
    super::save_site(id, site)
}
