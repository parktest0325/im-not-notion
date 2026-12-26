use super::{cms_config::SiteEngine, CmsConfig};
use anyhow::{ensure, Context, Result};
use im_not_notion::{sftp_file::write_checked, workspace::Conflict};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ssh2::Sftp;
use std::{collections::HashMap, io::Read, path::Path};
use typeshare::typeshare;

const SERVER_CONFIG_PATH: &str = ".inn_server_config.json";

/// CMS-03/05, B63. Site settings in the selected folder or the SFTP home.
#[typeshare]
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct ServerConfig {
    #[serde(default)]
    pub cms_config: CmsConfig,
    #[serde(default)]
    pub shortcuts: HashMap<String, Vec<String>>,
}

impl ServerConfig {
    pub fn load_from_sftp(sftp: &Sftp, site_dir: &str) -> Result<(Self, Option<String>)> {
        let config_path = format!("{site_dir}/{SERVER_CONFIG_PATH}");
        let path = Path::new(&config_path);
        match sftp.lstat(path) {
            Err(error) if matches!(error.code(), ssh2::ErrorCode::SFTP(2 | 10)) => {
                return Ok((Self::default(), None))
            }
            Err(error) => return Err(error).context("서버 설정 파일을 확인할 수 없습니다."),
            Ok(meta) => ensure!(meta.is_file(), "사이트 설정은 일반 파일이어야 합니다."),
        }
        let mut content = String::new();
        sftp.open(path)?.read_to_string(&mut content)?;
        let config = serde_json::from_str(&content)
            .context("서버의 .inn_server_config.json 파일을 확인하세요.")?;
        Ok((config, Some(content)))
    }

    // Only change the selected engine and shortcuts. Preserve unrelated extension fields
    // and a previous engine's settings, but never apply them to the current workspace.
    fn encode(&self, previous: Option<&str>) -> Result<String> {
        let mut value: Value = previous
            .map(serde_json::from_str)
            .transpose()?
            .unwrap_or_else(|| json!({}));
        let cms = &mut value["cms_config"];
        cms["engine"] = serde_json::to_value(self.cms_config.engine)?;
        if self.cms_config.use_agent || cms.get("use_agent").is_some() {
            cms["use_agent"] = Value::Bool(self.cms_config.use_agent);
        }
        if !self.cms_config.restart_service.is_empty() || cms.get("restart_service").is_some() {
            cms["restart_service"] = Value::String(self.cms_config.restart_service.clone());
        }
        // B180. The empty list explicitly clears a previously saved set of labels.
        let sections = &self.cms_config.explorer_sections;
        self.cms_config.validate_explorer()?;
        if !sections.is_empty() || cms.get("explorer_sections").is_some() {
            cms["explorer_sections"] = serde_json::to_value(sections)?;
        }
        // B186. Remove this marker on a switch to registered Hugo.
        if let Some(root) = &self.cms_config.explorer_root {
            cms["explorer_root"] = serde_json::to_value(root)?;
        } else if let Some(object) = cms.as_object_mut() {
            object.remove("explorer_root");
        }
        // B187. Clearing this flag restores the default views for older clients.
        if self.cms_config.explorer_folders_only == Some(true) {
            cms["explorer_folders_only"] = serde_json::Value::Bool(true);
        } else if let Some(object) = cms.as_object_mut() {
            object.remove("explorer_folders_only");
        }
        let (name, fields) = match self.cms_config.engine {
            SiteEngine::Innk => (
                "innk_config",
                serde_json::to_value(&self.cms_config.innk_config)?,
            ),
            SiteEngine::Hugo => (
                "hugo_config",
                serde_json::to_value(&self.cms_config.hugo_config)?,
            ),
        };
        let selected = &mut cms[name];
        for (key, field) in fields.as_object().context("잘못된 사이트 설정입니다.")? {
            selected[key] = field.clone();
        }
        if self.cms_config.engine == SiteEngine::Hugo {
            if let Some(object) = selected.as_object_mut() {
                object.remove("content_path");
            }
        }
        value["shortcuts"] = serde_json::to_value(&self.shortcuts)?;
        Ok(serde_json::to_string_pretty(&value)?)
    }

    pub fn save_to_sftp(
        &self,
        sftp: &Sftp,
        site_dir: &str,
        previous: Option<&str>,
    ) -> Result<String> {
        let config_path = format!("{site_dir}/{SERVER_CONFIG_PATH}");
        let content = self.encode(previous)?;
        write_checked(
            sftp,
            Path::new(&config_path),
            content.as_bytes(),
            previous,
            0o600,
        )
        .map_err(|error| {
            if error.is::<Conflict>() {
                error.context("서버 설정이 변경되었습니다. 사이트 탭을 다시 여세요.")
            } else {
                error
            }
        })?;
        Ok(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b180_section_changes_preserve_site_preferences() -> Result<()> {
        let old = r#"{"other":1,"cms_config":{"hugo_config":{"hidden_path":"hidden","content_paths":["posts"]},"explorer_sections":[{"folder":"archive","label":"보관함"}]}}"#;
        let mut config: ServerConfig = serde_json::from_str(old)?;
        assert_eq!(config.cms_config.explorer_sections[0].folder, "archive");
        config.cms_config.explorer_sections[0].folder = "hidden/docs".into();
        assert!(config.encode(Some(old)).is_err());
        config.cms_config.explorer_sections.clear();
        let saved: Value = serde_json::from_str(&config.encode(Some(old))?)?;
        assert_eq!(saved["cms_config"]["explorer_sections"], json!([]));
        assert_eq!(
            saved["cms_config"]["hugo_config"]["content_paths"],
            json!(["posts"])
        );
        assert_eq!(saved["other"], 1);
        Ok(())
    }

    #[test]
    fn b186_layout_roundtrip_keeps_real_paths_and_old_site_fields() -> Result<()> {
        let old = r#"{"other":42,"cms_config":{"engine":"innk","innk_config":{"base_path":"/site","extra":true},"explorer_sections":[{"folder":"archive","label":"자료"}]}}"#;
        let mut config: ServerConfig = serde_json::from_str(old)?;
        config.cms_config.explorer_root = Some(serde_json::from_value(
            json!({"position":1,"label":"기록"}),
        )?);
        let saved = config.encode(Some(old))?;
        let copy: ServerConfig = serde_json::from_str(&saved)?;
        assert_eq!(
            copy.cms_config.explorer_root,
            config.cms_config.explorer_root
        );
        assert_eq!(
            copy.cms_config.explorer_sections,
            config.cms_config.explorer_sections
        );
        let data: Value = serde_json::from_str(&saved)?;
        assert_eq!(data["other"], 42);
        assert_eq!(data["cms_config"]["innk_config"]["extra"], true);
        config.cms_config.explorer_sections.clear();
        config.cms_config.explorer_root.as_mut().unwrap().position = 0;
        let single = config.encode(Some(&saved))?;
        let data: Value = serde_json::from_str(&single)?;
        assert_eq!(data["cms_config"]["explorer_sections"], json!([]));
        assert_eq!(data["cms_config"]["explorer_root"]["label"], "기록");
        config.cms_config.explorer_root = None;
        // B187. An explicit list without a residual row is authoritative.
        config.cms_config.explorer_folders_only = Some(true);
        assert!(config.cms_config.validate_explorer().is_err());
        config.cms_config.explorer_sections = copy.cms_config.explorer_sections;
        config.cms_config.validate_explorer()?;
        let named = config.encode(Some(&saved))?;
        let decoded: Value = serde_json::from_str(&named)?;
        assert!(decoded["cms_config"].get("explorer_root").is_none());
        assert_eq!(decoded["cms_config"]["explorer_folders_only"], true);
        assert_eq!(decoded["cms_config"]["innk_config"]["extra"], true);
        config.cms_config.explorer_folders_only = None;
        config.cms_config.engine = SiteEngine::Hugo;
        let switched: Value = serde_json::from_str(&config.encode(Some(&named))?)?;
        assert!(switched["cms_config"]
            .get("explorer_folders_only")
            .is_none());
        assert!(switched["cms_config"].get("explorer_root").is_none());
        Ok(())
    }

    #[test]
    fn site_save_updates_only_the_selected_binding_and_shortcuts() {
        let old =
            r#"{"custom":42,"cms_config":{"hugo_config":{"content_path":"old","extra":true}}}"#;
        let mut config: ServerConfig = serde_json::from_str(old).unwrap();
        // B53. The setting is opt-in and switching it off clears a previous opt-in.
        assert!(!config.cms_config.use_agent);
        config.cms_config.use_agent = true;
        config.cms_config.engine = SiteEngine::Innk;
        config.cms_config.innk_config.base_path = "/innk".into();
        let serialized = config.encode(Some(old)).unwrap();
        let value: Value = serde_json::from_str(&serialized).unwrap();
        assert_eq!(value["custom"], 42);
        assert_eq!(value["cms_config"]["use_agent"], true);
        config.cms_config.use_agent = false;
        assert_eq!(value["cms_config"]["engine"], "innk");
        assert_eq!(value["cms_config"]["hugo_config"]["content_path"], "old");
        config.cms_config.engine = SiteEngine::Hugo;
        let back: Value = serde_json::from_str(&config.encode(Some(&serialized)).unwrap()).unwrap();
        assert_eq!(back["cms_config"]["innk_config"]["base_path"], "/innk");
        assert_eq!(back["cms_config"]["use_agent"], false);
        assert_eq!(
            back["cms_config"]["hugo_config"]["content_paths"],
            json!(["old"])
        );
        assert_eq!(back["cms_config"]["hugo_config"]["extra"], true);
        assert!(back["cms_config"]["hugo_config"]
            .get("content_path")
            .is_none());
        assert!(
            serde_json::from_str::<Value>(&config.encode(None).unwrap()).unwrap()["cms_config"]
                .get("innk_config")
                .is_none()
        );
    }
}
