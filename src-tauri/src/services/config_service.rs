//! CMS-03/05. A saved SSH entry and a remote site's settings have separate lifetimes.
use crate::services::file_service::move_file;
use crate::services::ssh_service::{connect_ssh_with_config, disconnect_ssh, get_sftp_session};
use crate::types::config::{
    cms_config::{HugoConfig, SiteEngine},
    AppConfig, ClientConfig, CmsConfig, ServerConfig, ServerEntry,
};
use anyhow::{ensure, Context, Result};
use once_cell::sync::Lazy;
use rand::{distributions::Alphanumeric, thread_rng, Rng};
use std::{collections::HashSet, path::Path, sync::Mutex};

pub mod preview;

static APP_CONFIG: Lazy<Mutex<Option<AppConfig>>> = Lazy::new(|| Mutex::new(None));

// B63. Each connection can bind a different site under a shared SFTP home.
fn relative_site_dir(value: Option<&str>) -> Result<Option<&str>> {
    let raw = value.unwrap_or_default().trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let dir = raw.trim_end_matches('/');
    ensure!(
        !dir.contains(['\\', ':'])
            && !dir.chars().any(char::is_control)
            && dir.split('/').all(|part| !matches!(part, "" | "." | "..")),
        "사이트 설정 폴더를 SSH 홈 기준 상대 경로로 입력하세요."
    );
    Ok(Some(dir))
}

fn site_directory(sftp: &ssh2::Sftp, config: &AppConfig) -> Result<String> {
    let entry = config
        .servers
        .iter()
        .find(|entry| entry.id == config.active_server && entry.local.is_none())
        .context("선택한 SSH 연결을 찾지 못했습니다.")?;
    let home = sftp.realpath(Path::new("."))?;
    let mut dir = home
        .to_str()
        .context("서버 홈 경로를 읽을 수 없습니다.")?
        .trim_end_matches('/')
        .to_owned();
    if let Some(relative) = relative_site_dir(entry.remote_site_dir.as_deref())? {
        for part in relative.split('/') {
            dir.push('/');
            dir.push_str(part);
            let meta = sftp
                .lstat(Path::new(&dir))
                .with_context(|| format!("사이트 설정 폴더를 확인하세요: {dir}"))?;
            ensure!(meta.is_dir(), "사이트 설정은 실제 폴더를 지정하세요: {dir}");
        }
    }
    Ok(dir)
}

// Read the client file once. Listing servers, opening settings or opening a local folder
// must never initiate a network connection. Legacy single-server IDs stay stable in memory.
pub fn get_app_config() -> Result<AppConfig> {
    let mut guard = APP_CONFIG.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(config) = guard.as_ref() {
        return Ok(config.clone());
    }
    let client = if ClientConfig::get_config_path()?.try_exists()? {
        ClientConfig::load_from_file()?
    } else {
        crate::local_preview::initial_client()?
    };
    let config = AppConfig {
        last_opened: client.active_server.clone(),
        active_server: client.active_server,
        servers: client.servers,
        plugin_local_path: client.plugin_local_path,
        download_path: client.download_path,
        ..AppConfig::default()
    };
    *guard = Some(config.clone());
    Ok(config)
}

fn cache(config: AppConfig) {
    *APP_CONFIG.lock().unwrap_or_else(|p| p.into_inner()) = Some(config);
}

pub fn disconnect() {
    disconnect_ssh();
    if let Some(cfg) = APP_CONFIG
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_mut()
    {
        cfg.site_source = None;
        cfg.cms_config = CmsConfig::default();
        cfg.shortcuts.clear();
    }
}

fn update_entries(mut config: AppConfig, mut servers: Vec<ServerEntry>) -> Result<AppConfig> {
    // B45. Local entries carry no SSH credentials, including in the in-memory settings.
    for entry in &mut servers {
        if let Some(folder) = &entry.local {
            ensure!(!folder.root.trim().is_empty(), "폴더를 선택하세요.");
            crate::types::config::cms_config::validate_layout(
                &folder.explorer_sections,
                folder.explorer_root.as_ref(),
                folder.explorer_folders_only,
            )?;
            ensure!(folder.port != Some(0), "미리보기 포트를 확인하세요.");
            entry.ssh_config = Default::default();
            entry.remote_site_dir = None;
        } else {
            // B89. IPC skips the original ciphertext. Preserve it only for the same login.
            if let Some(old) = config.servers.iter().find(|s| {
                s.id == entry.id && s.ssh_config.unreadable.is_some()
            }) {
                let ssh = &mut entry.ssh_config;
                if ssh.password.is_empty() {
                    ensure!(
                        (&ssh.host, &ssh.port, &ssh.username)
                            == (&old.ssh_config.host, &old.ssh_config.port, &old.ssh_config.username),
                        "접속 대상을 변경하려면 SSH 비밀번호를 다시 입력하세요."
                    );
                    ssh.unreadable.clone_from(&old.ssh_config.unreadable);
                } else {
                    ssh.unreadable = None;
                }
            }
            entry.remote_site_dir =
                relative_site_dir(entry.remote_site_dir.as_deref())?.map(str::to_owned);
        }
    }
    let mut ids = HashSet::new();
    ensure!(
        servers
            .iter()
            .all(|s| !s.id.is_empty() && ids.insert(&s.id)),
        "중복되거나 비어 있는 서버 ID입니다."
    );
    if !ids.contains(&config.active_server) {
        config.active_server = servers.first().map(|s| s.id.clone()).unwrap_or_default();
    }
    if !ids.contains(&config.last_opened) {
        config.last_opened.clear();
    }
    config.servers = servers;
    config.site_source = None;
    config.cms_config = CmsConfig::default();
    config.shortcuts.clear();
    Ok(config)
}

// Only write the local client file. An SSH edit must never copy settings from one
// server into the home directory of a different server, even if their IDs match.
pub fn save_servers(servers: Vec<ServerEntry>) -> Result<AppConfig> {
    let config = update_entries(get_app_config()?, servers)?;
    config.save_client_config()?;
    disconnect_ssh();
    cache(config.clone());
    Ok(config)
}

pub fn connect_saved_server(id: &str) -> Result<AppConfig> {
    let mut config = get_app_config()?;
    config.active_server = id.to_string();
    let ssh = config
        .get_active_ssh_config()
        .context("등록된 서버를 찾지 못했습니다.")?;
    ensure!(
        !id.is_empty() && !ssh.host.trim().is_empty(),
        "SSH 호스트를 확인하세요."
    );
    disconnect();
    let result = (|| -> Result<()> {
        connect_ssh_with_config(&ssh)?;
        let sftp = get_sftp_session()?;
        let dir = site_directory(&sftp, &config)?;
        config.load_server_config(&sftp, &dir)?;
        Ok(())
    })();
    if let Err(error) = result {
        disconnect();
        return Err(error.context("서버에 연결하거나 사이트 설정을 읽지 못했습니다."));
    }
    cache(config.clone());
    Ok(config)
}

// CMS-12, B45. Record only fully opened workspaces, including local folders.
pub fn remember_workspace(id: &str) -> Result<()> {
    let mut config = get_app_config()?;
    ensure!(
        config.servers.iter().any(|s| s.id == id),
        "연결이 삭제되었습니다."
    );
    config.active_server = id.to_owned();
    if config.last_opened != id || !ClientConfig::get_config_path()?.try_exists()? {
        config.last_opened = id.to_owned();
        config.save_client_config()?;
    }
    cache(config);
    Ok(())
}

pub fn save_site(server_id: &str, site: ServerConfig) -> Result<AppConfig> {
    let mut config = get_app_config()?;
    ensure!(
        !server_id.is_empty() && server_id == config.active_server,
        "서버가 변경되었습니다. 사이트 설정을 다시 여세요."
    );
    let sftp = get_sftp_session()?;
    let dir = site_directory(&sftp, &config)?;
    let mut cms = site.cms_config;
    // B186. Reject invalid layout edits before considering a Hugo hidden-folder move.
    cms.validate_explorer()?;
    cms.restart_service = cms.restart_service.trim().to_owned();
    super::server_service::validate_unit(&cms.restart_service)?;
    match cms.engine {
        SiteEngine::Hugo if cms.hugo_config.is_empty() => (),
        SiteEngine::Hugo => {
            let hugo = &mut cms.hugo_config;
            ensure!(!hugo.base_path.trim().is_empty(), "Hugo 폴더를 설정하세요.");
            // B186. Saving a view alone must not create, lowercase or move
            // the hidden directory of an existing Hugo installation.
            let old = &config.cms_config.hugo_config;
            if config.cms_config.engine != SiteEngine::Hugo
                || old.base_path != hugo.base_path
                || old.hidden_path != hugo.hidden_path
            {
                hugo.hidden_path = set_hidden_path(hugo.hidden_path.trim(), &hugo.base_path)?;
            }
        }
        SiteEngine::Innk => {
            crate::services::workspace_service::open_innk(&cms.innk_config, false)?;
        }
    }
    config.cms_config = cms;
    config.shortcuts = site.shortcuts;
    config.save_server_config(&sftp, &dir)?;
    cache(config.clone());
    Ok(config)
}

/// 플러그인 로컬 경로만 저장 (ClientConfig만 업데이트, SSH 재연결 없음)
pub fn save_plugin_local_path(path: String) -> Result<()> {
    let mut guard = APP_CONFIG.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref mut config) = *guard {
        config.plugin_local_path = path;
        config.save_client_config()?;
    }
    Ok(())
}

/// 다운로드 경로 저장 (ClientConfig만 업데이트)
pub fn save_download_path(path: String) -> Result<()> {
    let mut guard = APP_CONFIG.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref mut config) = *guard {
        config.download_path = path;
        config.save_client_config()?;
    }
    Ok(())
}

/// 현재 다운로드 경로 반환 (빈 경우 OS 기본 Downloads 폴더)
pub fn get_download_path() -> String {
    let guard = APP_CONFIG.lock().unwrap_or_else(|p| p.into_inner());
    let configured = guard
        .as_ref()
        .map(|c| c.download_path.clone())
        .unwrap_or_default();
    if !configured.is_empty() {
        return configured;
    }
    dirs_next::download_dir()
        .or_else(dirs_next::home_dir)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub fn get_hugo_config() -> Result<HugoConfig> {
    let cms = get_app_config()?.cms_config;
    let mut hugo = cms.hugo()?.clone();
    // B180/B186. Coalesce nested paths in both old and new settings. This is
    // the scope of the file tree, independent of the plugin's registered paths.
    cms.validate_explorer()?;
    let existing = std::mem::take(&mut hugo.content_paths);
    for folder in existing
        .iter()
        .chain(cms.explorer_sections.iter().map(|s| &s.folder))
    {
        // The widest requested ancestor is sufficient even if a nested row
        // was placed above it. Never enumerate a directory twice.
        if hugo
            .content_paths
            .iter()
            .any(|root| folder == root || folder.starts_with(&format!("{root}/")))
        {
            continue;
        }
        hugo.content_paths
            .retain(|root| !root.starts_with(&format!("{folder}/")));
        hugo.content_paths.push(folder.clone());
    }
    Ok(hugo)
}

// 이전 설정 없을때 -> 새로운 설정도 없을때  : 랜덤하게 hidden 생성. move_file 없음
//                -> 새로운 설정 있을때   : 설정한 값으로 생성. move_file 없음
// 이전 설정 있을때 -> 새로운 설정도 없을때  : 랜덤하게 hidden 생성. 생성한 폴더로 move_file
//                -> 새로운 설정 있을때   : 설정한 값으로 생성. 생성한 폴더로 move_file
// 값이 동일할때 : 아무작업 안함
fn set_hidden_path(new_hidden_path: &str, new_base: &str) -> Result<String> {
    let final_hidden = if new_hidden_path.is_empty() {
        thread_rng()
            .sample_iter(&Alphanumeric)
            .take(10)
            .map(char::from)
            .collect::<String>()
            .to_lowercase()
    } else {
        new_hidden_path.to_lowercase()
    };

    // 1) 현재 Hugo 설정을 가져온다. 없으면 빈 값으로 처리
    let (old_hidden_path, base_path) = match get_hugo_config() {
        Ok(cfg) => (cfg.hidden_path, cfg.base_path),
        Err(_) => (String::new(), String::new()),
    };

    if base_path != new_base || old_hidden_path.is_empty() || old_hidden_path == final_hidden {
        return Ok(final_hidden);
    }

    // 2) 절대 경로 계산
    let old_hidden_abs = format!("{}/content/{}", base_path, old_hidden_path);
    let new_hidden_abs = format!("{}/content/{}", base_path, final_hidden);

    // 3) 디렉터리 이동 (SFTP) - 대상이 이미 존재하면 건너뜀
    let sftp = get_sftp_session()?;
    let new_path = Path::new(&new_hidden_abs);

    if sftp.stat(new_path).is_ok() {
        return Ok(final_hidden);
    }

    // 소스가 존재할 때만 이동
    let old_path = Path::new(&old_hidden_abs);
    if sftp.stat(old_path).is_ok() {
        move_file(&sftp, old_path, new_path)?;
    }

    Ok(final_hidden)
}

#[cfg(test)]
mod tests {
    use super::*;
    // B89. Simulate a full settings round trip without using the user's file.
    #[test]
    fn b89_unreadable_password_is_isolated() -> Result<()> {
        let mut entry = ServerEntry { id: "old".into(), ..Default::default() };
        entry.ssh_config.password = "unknown-ciphertext".into();
        entry.ssh_config.decrypt_password();
        let mut other = ServerEntry { id: "other".into(), ..Default::default() };
        other.ssh_config.password = "test-password".into();
        other.ssh_config = other.ssh_config.prepare_for_save()?;
        other.ssh_config.decrypt_password();
        assert_eq!(other.ssh_config.password, "test-password");
        let config = AppConfig { servers: vec![entry, other], ..Default::default() };
        let json = serde_json::to_string(&config.servers)?;
        assert!(!json.contains("unknown-ciphertext"));
        let mut entries: Vec<ServerEntry> = serde_json::from_str(&json)?;
        entries.reverse();
        let saved = update_entries(config, entries.clone())?;
        assert_eq!(saved.servers[1].ssh_config.prepare_for_save()?.password, "unknown-ciphertext");
        entries[1].ssh_config.host = "different".into();
        assert!(update_entries(saved.clone(), entries.clone()).is_err());
        entries[1].ssh_config.password = "replacement".into();
        let replaced = update_entries(saved, entries)?;
        let mut ssh = replaced.servers[1].ssh_config.prepare_for_save()?;
        assert_ne!(ssh.password, "replacement");
        ssh.decrypt_password();
        assert_eq!(ssh.password, "replacement");
        assert!(ssh.unreadable.is_none());
        Ok(())
    }

    // B63. Older clients have no folder and must still use the SFTP home.
    #[test]
    fn remote_settings_stay_in_the_selected_directory() {
        assert_eq!(relative_site_dir(None).unwrap(), None);
        assert_eq!(relative_site_dir(Some("  ")).unwrap(), None);
        assert_eq!(
            relative_site_dir(Some(" demo/한글 폴더/ ")).unwrap(),
            Some("demo/한글 폴더")
        );
        for bad in [
            "/",
            "/etc",
            "..",
            "demo/../x",
            "demo/.",
            "a//b",
            "x\\y",
            "c:/tmp",
            "a\nb",
        ] {
            assert!(relative_site_dir(Some(bad)).is_err(), "{bad:?}");
        }
        let old: ServerEntry = serde_json::from_str(r#"{"id":"legacy"}"#).unwrap();
        assert!(old.remote_site_dir.is_none());
        assert!(serde_json::to_value(old)
            .unwrap()
            .get("remote_site_dir")
            .is_none());
    }

    // B45. Removing the last successful connection must not sign in to an unrelated one.
    #[test]
    fn local_entry_validation_and_removing_the_recent_site() {
        use crate::types::config::server_entry::LocalFolder;
        let config = AppConfig {
            last_opened: "deleted".into(),
            ..Default::default()
        };
        let mut entry = ServerEntry {
            id: "notes".into(),
            local: Some(LocalFolder::default()),
            ..Default::default()
        };
        entry.ssh_config.host = "ignored".into();
        entry.remote_site_dir = Some("ignored".into());
        assert!(update_entries(config.clone(), vec![entry.clone()]).is_err());
        entry.local.as_mut().unwrap().root = "notes".into();
        entry.local.as_mut().unwrap().port = Some(0);
        assert!(update_entries(config.clone(), vec![entry.clone()]).is_err());
        entry.local.as_mut().unwrap().port = None;
        let config = update_entries(config, vec![entry]).unwrap();
        assert!(config.last_opened.is_empty());
        assert!(config.servers[0].ssh_config.host.is_empty());
        assert!(config.servers[0].remote_site_dir.is_none());
        assert!(config.get_active_ssh_config().is_none());
    }

    #[test]
    fn editing_connections_never_carries_site_data_to_a_different_host() {
        let mut original = AppConfig {
            active_server: "one".into(),
            ..AppConfig::default()
        };
        original.cms_config.engine = SiteEngine::Innk;
        original.cms_config.innk_config.base_path = "/site".into();
        original
            .shortcuts
            .insert("save".into(), vec!["Ctrl+S".into()]);
        let server = ServerEntry {
            id: "two".into(),
            ..ServerEntry::default()
        };
        assert!(update_entries(original.clone(), vec![server.clone(), server.clone()]).is_err());
        assert!(update_entries(original.clone(), vec![ServerEntry::default()]).is_err());
        let next = update_entries(original, vec![server]).unwrap();
        assert_eq!(next.active_server, "two");
        assert!(next.cms_config.innk_config.base_path.is_empty());
        assert!(next.shortcuts.is_empty());
        assert!(update_entries(next, Vec::new())
            .unwrap()
            .active_server
            .is_empty());
    }
}
