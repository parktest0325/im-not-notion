use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::PathBuf;
#[cfg(not(test))]
use dirs_next::home_dir;
use anyhow::{Result, Context};
use rand::{distributions::Alphanumeric, thread_rng, Rng};

use super::{SshConfig, ServerEntry};

/// 클라이언트(로컬)에 저장되는 설정
/// 일반 앱은 ~/.inn_config.json, 테스트 패키지는 실행 파일 옆 INN.local.client.json에 저장한다.
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct ClientConfig {
    #[serde(default)]
    pub active_server: String,
    #[serde(default)]
    pub servers: Vec<ServerEntry>,
    #[serde(default)]
    pub plugin_local_path: String,
    /// 다운로드 저장 위치. 빈 문자열이면 OS 기본 Downloads 폴더로 폴백.
    #[serde(default)]
    pub download_path: String,

    // 하위호환: 기존 단일 ssh_config → 마이그레이션용 (저장 시 제외)
    #[serde(default, skip_serializing)]
    ssh_config: SshConfig,
}

impl ClientConfig {
    pub fn new(active_server: String, servers: Vec<ServerEntry>, plugin_local_path: String) -> Self {
        ClientConfig {
            active_server,
            servers,
            plugin_local_path,
            download_path: String::new(),
            ssh_config: SshConfig::default(),
        }
    }

    pub fn get_config_path() -> Result<PathBuf> {
        // B44. Both modes use the full client, with independent server lists and preferences.
        if let Some(path) = crate::local_preview::client_config_path()? {
            return Ok(path);
        }
        #[cfg(not(test))]
        let home = home_dir().context("Failed to determine home directory")?;
        // Never open a developer's real server list from a unit test.
        #[cfg(test)]
        let home = PathBuf::from(std::env::var_os("WORKSPACE_TEST_HOME")
            .context("Use tests/loopback_sftp.py for server settings tests")?);
        Ok(home.join(".inn_config.json"))
    }

    pub fn load_from_file() -> Result<Self> {
        let config_file_path = Self::get_config_path()?;
        let file = File::open(&config_file_path)
            .context(format!("Failed to open config file: {:?}", config_file_path))?;
        let mut config: ClientConfig = serde_json::from_reader(file)
            .context("Failed to deserialize ClientConfig from JSON")?;

        // 마이그레이션: 기존 단일 ssh_config → servers 배열로 변환
        if config.servers.is_empty() && !config.ssh_config.host.is_empty() {
            config.ssh_config.decrypt_password()?;
            let id: String = thread_rng()
                .sample_iter(&Alphanumeric)
                .take(16)
                .map(char::from)
                .collect();
            let entry = ServerEntry {
                id: id.clone(),
                name: config.ssh_config.host.clone(),
                ssh_config: config.ssh_config.clone(),
                remote_site_dir: None,
                local: None,
            };
            config.servers.push(entry);
            config.active_server = id;
            config.ssh_config = SshConfig::default();
        } else {
            // 각 서버의 비밀번호 복호화
            for server in &mut config.servers {
                if server.local.is_none() {
                    server.ssh_config.decrypt_password()?;
                } else {
                    server.ssh_config = SshConfig::default();
                }
            }
        }

        Ok(config)
    }

    pub fn save_to_file(&self) -> Result<()> {
        // 암호화를 먼저 끝낸다 — 실패 시 기존 설정 파일을 건드리지 않아야 한다.
        // (암호화 실패를 default로 삼키면 저장된 접속정보가 통째로 소실된다)
        let mut servers = Vec::with_capacity(self.servers.len());
        for s in &self.servers {
            let ssh_config = if s.local.is_some() {
                SshConfig::default()
            } else {
                s.ssh_config.prepare_for_save()
                    .context(format!("Failed to encrypt credentials for server '{}'", s.name))?
            };
            servers.push(ServerEntry { ssh_config, ..s.clone() });
        }
        let save_config = ClientConfig {
            active_server: self.active_server.clone(),
            servers,
            plugin_local_path: self.plugin_local_path.clone(),
            download_path: self.download_path.clone(),
            ssh_config: SshConfig::default(),
        };

        let config_file_path = Self::get_config_path()?;
        let parent = config_file_path.parent().context("설정 폴더를 확인하세요.")?;
        let mut pending = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(&mut pending, &save_config)?;
        pending.as_file().sync_all()?;
        pending.persist(config_file_path)?;
        Ok(())
    }
}
