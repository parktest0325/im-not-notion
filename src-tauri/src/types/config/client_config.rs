use anyhow::{Context, Result};
#[cfg(not(test))]
use dirs_next::home_dir;
use rand::{distributions::Alphanumeric, thread_rng, Rng};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::PathBuf;

use super::{ServerEntry, SshConfig};

// B170. The ordinary client writer and a filter-only update both publish one
// local file. Keep visit data out of AppConfig, IPC settings and ServerConfig.
static CLIENT_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

// B195. The interval belongs to the client, independently of saved connections.
const AUTOSAVE_KEY: &str = "autosave_seconds";
const SAVE_ON_EXIT_KEY: &str = "save_on_exit";
const DEFAULT_AUTOSAVE: u32 = 5;
const AUTOSAVE_RANGE: std::ops::RangeInclusive<u32> = 1..=3600;

// B195, B197. Update both controls in one local write, independently of servers.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct SaveSettings {
    pub autosave_seconds: u32,
    pub save_on_exit: bool,
}

impl Default for SaveSettings {
    fn default() -> Self {
        Self {
            autosave_seconds: DEFAULT_AUTOSAVE,
            save_on_exit: false,
        }
    }
}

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
    pub fn new(
        active_server: String,
        servers: Vec<ServerEntry>,
        plugin_local_path: String,
    ) -> Self {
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
        let home = PathBuf::from(
            std::env::var_os("WORKSPACE_TEST_HOME")
                .context("Use tests/loopback_sftp.py for server settings tests")?,
        );
        Ok(home.join(".inn_config.json"))
    }

    pub fn load_from_file() -> Result<Self> {
        let config_file_path = Self::get_config_path()?;
        let file = File::open(&config_file_path).context(format!(
            "Failed to open config file: {:?}",
            config_file_path
        ))?;
        let mut config: ClientConfig = serde_json::from_reader(file)
            .context("Failed to deserialize ClientConfig from JSON")?;

        // 마이그레이션: 기존 단일 ssh_config → servers 배열로 변환
        if config.servers.is_empty() && !config.ssh_config.host.is_empty() {
            config.ssh_config.decrypt_password();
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
                    server.ssh_config.decrypt_password();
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
                s.ssh_config.prepare_for_save().context(format!(
                    "Failed to encrypt credentials for server '{}'",
                    s.name
                ))?
            };
            servers.push(ServerEntry {
                ssh_config,
                ..s.clone()
            });
        }
        let save_config = ClientConfig {
            active_server: self.active_server.clone(),
            servers,
            plugin_local_path: self.plugin_local_path.clone(),
            download_path: self.download_path.clone(),
            ssh_config: SshConfig::default(),
        };

        let _guard = CLIENT_WRITE.lock().unwrap_or_else(|p| p.into_inner());
        let config_file_path = Self::get_config_path()?;
        let mut data = serde_json::to_value(&save_config)?;
        // Preserve preferences when changing connections, but forget deleted IDs.
        if config_file_path.try_exists()? {
            let mut previous: serde_json::Value =
                serde_json::from_reader(File::open(&config_file_path)?)?;
            // B195, B197. A later server edit must retain the latest local preferences.
            for key in [AUTOSAVE_KEY, SAVE_ON_EXIT_KEY] {
                if let Some(value) = previous.get(key) {
                    data[key] = value.clone();
                }
            }
            if let Some(filters) = previous
                .get_mut("visit_filters")
                .and_then(|v| v.as_object_mut())
            {
                filters.retain(|id, _| self.servers.iter().any(|s| s.id == *id));
                if !filters.is_empty() {
                    data["visit_filters"] = previous["visit_filters"].take();
                }
            }
        }
        Self::publish(config_file_path, &data)
    }

    // B195, B197. Reads never rewrite a missing or malformed client file.
    pub(crate) fn save_settings(update: Option<SaveSettings>) -> Result<SaveSettings> {
        let _guard = CLIENT_WRITE.lock().unwrap_or_else(|p| p.into_inner());
        Self::save_settings_at(Self::get_config_path()?, update)
    }

    fn save_settings_at(path: PathBuf, update: Option<SaveSettings>) -> Result<SaveSettings> {
        if update.is_none() && !path.try_exists()? {
            return Ok(SaveSettings::default());
        }
        // A workspace has a client file. Never recreate an empty server list
        // if that file disappeared while the settings dialog was open.
        let mut data: serde_json::Value = serde_json::from_reader(File::open(&path)?)?;
        anyhow::ensure!(data.is_object(), "클라이언트 설정 형식을 확인하세요.");
        let seconds = data[AUTOSAVE_KEY]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| AUTOSAVE_RANGE.contains(n));
        let on_exit = data[SAVE_ON_EXIT_KEY].as_bool();
        let Some(settings) = update else {
            return Ok(SaveSettings {
                autosave_seconds: seconds.unwrap_or(DEFAULT_AUTOSAVE),
                save_on_exit: on_exit.unwrap_or(false),
            });
        };
        anyhow::ensure!(
            AUTOSAVE_RANGE.contains(&settings.autosave_seconds),
            "자동저장 간격은 1초부터 3600초까지 입력하세요."
        );
        if seconds != Some(settings.autosave_seconds) || on_exit != Some(settings.save_on_exit) {
            data[AUTOSAVE_KEY] = settings.autosave_seconds.into();
            data[SAVE_ON_EXIT_KEY] = settings.save_on_exit.into();
            Self::publish(path, &data)?;
        }
        Ok(settings)
    }

    // B170. Patch only the selected preference in the latest client file.
    // Never decrypt, rotate or replace saved login credentials for a filter.
    pub(crate) fn visit_filters(
        id: &str,
        site: &str,
        update: Option<serde_json::Value>,
    ) -> Result<Option<serde_json::Value>> {
        use serde_json::{json, Value};
        let _guard = CLIENT_WRITE.lock().unwrap_or_else(|p| p.into_inner());
        let path = Self::get_config_path()?;
        let mut data: Value = serde_json::from_reader(File::open(&path)?)?;
        anyhow::ensure!(
            data["servers"]
                .as_array()
                .is_some_and(|servers| servers.iter().any(|s| s["id"] == id)),
            "저장된 연결을 찾을 수 없습니다."
        );
        let old = &data["visit_filters"][id];
        let Some(filters) = update else {
            return Ok((old["site"] == site).then(|| old["filters"].clone()));
        };
        if filters.as_object().is_some_and(|v| v.is_empty()) {
            if let Some(all) = data["visit_filters"].as_object_mut() {
                if all.remove(id).is_none() {
                    return Ok(None);
                }
                if all.is_empty() {
                    data.as_object_mut()
                        .context("클라이언트 설정 형식을 확인하세요.")?
                        .remove("visit_filters");
                }
            } else {
                return Ok(None);
            }
        } else {
            let entry = json!({"site":site, "filters":filters});
            if old == &entry {
                return Ok(None);
            }
            if !data["visit_filters"].is_object() {
                data["visit_filters"] = json!({});
            }
            data["visit_filters"][id] = entry;
        }
        Self::publish(path, &data)?;
        Ok(None)
    }

    fn publish(config_file_path: PathBuf, data: &serde_json::Value) -> Result<()> {
        let parent = config_file_path
            .parent()
            .context("설정 폴더를 확인하세요.")?;
        let mut pending = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(&mut pending, data)?;
        pending.as_file().sync_all()?;
        pending.persist(config_file_path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{ClientConfig, SaveSettings};
    use serde_json::{json, Value};
    use std::fs;

    #[test]
    fn b197_one_close_preference_is_local_and_opt_in() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("client.json");
        let settings = |value| ClientConfig::save_settings_at(path.clone(), value);
        assert_eq!(settings(None)?, SaveSettings::default());
        for bad in [json!(null), json!("true"), json!(1)] {
            let raw = serde_json::to_vec(&json!({"autosave_seconds": 45, "save_on_exit": bad}))?;
            fs::write(&path, &raw)?;
            assert_eq!(
                settings(None)?,
                SaveSettings {
                    autosave_seconds: 45,
                    save_on_exit: false
                }
            );
            assert_eq!(fs::read(&path)?, raw);
        }
        fs::write(&path, r#"{"servers":[{"id":"one"}]}"#)?;
        for save_on_exit in [true, false] {
            let update = SaveSettings {
                autosave_seconds: 30,
                save_on_exit,
            };
            assert_eq!(settings(Some(update))?, settings(None)?);
            assert_eq!(
                serde_json::from_slice::<Value>(&fs::read(&path)?)?,
                json!({"servers":[{"id":"one"}], "autosave_seconds":30, "save_on_exit":save_on_exit})
            );
        }
        Ok(())
    }

    #[test]
    fn b195_autosave_updates_only_its_own_local_setting() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("client.json");
        let seconds = |value: Option<u32>| {
            ClientConfig::save_settings_at(
                path.clone(),
                value.map(|autosave_seconds| SaveSettings {
                    autosave_seconds,
                    save_on_exit: false,
                }),
            )
            .map(|s| s.autosave_seconds)
        };
        assert_eq!(seconds(None)?, 5);
        assert!(!path.exists());
        assert!(seconds(Some(60)).is_err());
        let mut previous = json!({
            "servers":[{"id":"one","opaque":"unchanged"}],
            "visit_filters":{"one":{"filters":{"example":true}}},
            "other":17,
        });
        for invalid in [
            json!(0),
            json!(3601),
            json!(2.5),
            json!("extra"),
            Value::Null,
        ] {
            previous["autosave_seconds"] = invalid;
            let raw = serde_json::to_vec(&previous)?;
            fs::write(&path, &raw)?;
            assert_eq!(seconds(None)?, 5);
            assert!(seconds(Some(0)).is_err());
            assert!(seconds(Some(3601)).is_err());
            assert_eq!(fs::read(&path)?, raw);
        }
        for value in [1, 3600, 5] {
            assert_eq!(seconds(Some(value))?, value);
            assert_eq!(seconds(None)?, value);
            previous["autosave_seconds"] = json!(value);
            previous["save_on_exit"] = json!(false);
            assert_eq!(
                serde_json::from_slice::<Value>(&fs::read(&path)?)?,
                previous
            );
        }
        for corrupt in ["[", "[]", "null"] {
            fs::write(&path, corrupt)?;
            assert!(seconds(Some(5)).is_err());
            assert_eq!(fs::read_to_string(&path)?, corrupt);
        }
        Ok(())
    }
}
