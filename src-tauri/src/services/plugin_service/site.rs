//! B55. A durable plugin site is independent of window IDs and of the PC's connection name.
use super::{
    local::LocalPlugins, validate_plugin_entry, validate_plugin_name, PluginManifest, Trigger,
};
use crate::services::config_service::get_app_config;
use crate::types::config::{cms_config::SiteEngine, ClientConfig, CmsConfig};
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::{Workspace, WorkspaceProfile};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

// Explicitly allow only these fields into stdin and the job description.
// AppConfig also contains login information and may never be serialized here.
#[derive(Debug, Serialize)]
pub(crate) struct PluginContext {
    pub engine: SiteEngine,
    pub site_id: String,
    pub base_path: String,
    pub content_dir: String,
    pub config_path: Option<String>,
    // B72. Only an explicit executable path is needed to validate a theme on SSH.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_executable: Option<String>,
    pub content_paths: Vec<String>,
    pub image_path: String,
    pub hidden_path: String,
}

pub(crate) struct PluginSite {
    pub context: PluginContext,
    pub cron: bool,
    pub(super) local: Option<LocalPlugins>,
}

impl PluginSite {
    pub fn opened(workspace: &Workspace) -> Result<Self> {
        let config = get_app_config()?;
        let info = &workspace.info;
        ensure!(
            info.capabilities.plugins
                && info.server_id.as_deref() == Some(config.active_server.as_str()),
            "현재 플러그인 연결을 확인하세요."
        );
        if !info.remote {
            return Self::from_local(workspace, &ClientConfig::get_config_path()?);
        }
        ensure!(
            matches!(
                (info.profile, config.cms_config.engine),
                (WorkspaceProfile::Hugo, SiteEngine::Hugo)
                    | (WorkspaceProfile::Innk, SiteEngine::Innk)
            ),
            "사이트 종류가 변경되었습니다."
        );
        let mut settings = config.cms_config;
        if let (SiteEngine::Innk, Some(path)) = (settings.engine, info.config_file.as_ref()) {
            settings.innk_config.config_path.clone_from(path);
        }
        let mut site = Self::from_settings(settings)?;
        site.context.content_dir.clone_from(&info.content_dir);
        site.context.config_path.clone_from(&info.config_file);
        site.cron = info.capabilities.cron;
        Ok(site)
    }

    // B57. Never trust a directory, engine or executable supplied with a click.
    pub(super) fn from_local(workspace: &Workspace, client: &std::path::Path) -> Result<Self> {
        let info = &workspace.info;
        ensure!(
            !info.remote && info.capabilities.plugins,
            "로컬 사이트를 확인하세요."
        );
        let (engine, image_path) = match info.profile {
            WorkspaceProfile::Hugo => (
                SiteEngine::Hugo,
                workspace
                    .static_dir()
                    .context("Hugo staticDir를 확인하세요.")?
                    .to_owned(),
            ),
            WorkspaceProfile::Innk => (SiteEngine::Innk, String::new()),
            WorkspaceProfile::Markdown => anyhow::bail!("블로그 사이트를 선택하세요."),
        };
        let root = workspace.local_root().context("열린 폴더를 확인하세요.")?;
        let base_path = root.to_str().context("폴더 이름을 확인하세요.")?.to_owned();
        let setting = info
            .config_file
            .as_deref()
            .context("설정 경로를 확인하세요.")?;
        let site_id = Self::id(engine, &base_path, setting)?;
        Ok(Self {
            local: Some(LocalPlugins::new(client, root, engine, &site_id)?),
            cron: false,
            context: PluginContext {
                engine,
                site_id,
                base_path,
                config_path: Some(setting.to_owned()),
                engine_executable: None,
                content_dir: info.content_dir.clone(),
                image_path,
                content_paths: Vec::new(),
                hidden_path: String::new(),
            },
        })
    }

    fn id(engine: SiteEngine, base_path: &str, setting: &str) -> Result<String> {
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&(engine, base_path, setting))?)
        ))
    }

    pub fn from_settings(config: CmsConfig) -> Result<Self> {
        let engine = config.engine;
        let command = config.hugo_config.hugo_cmd_path.trim();
        let engine_executable = (engine == SiteEngine::Hugo
            && command.starts_with('/')
            && !command.contains(['\n', '\r']))
        .then(|| command.to_owned());
        let (base, setting, sections, images, hidden) = match engine {
            SiteEngine::Hugo => {
                let hugo = config.hugo_config;
                (
                    hugo.base_path,
                    String::new(),
                    hugo.content_paths,
                    hugo.image_path,
                    hugo.hidden_path,
                )
            }
            SiteEngine::Innk => {
                let innk = config.innk_config;
                (
                    innk.base_path,
                    innk.config_path,
                    Vec::new(),
                    String::new(),
                    String::new(),
                )
            }
        };
        let base_path = base.trim().trim_end_matches('/').to_owned();
        ensure!(
            base_path.starts_with('/') && !base_path.contains(['\n', '\r']),
            "사이트 루트를 확인하세요."
        );
        let setting = setting.trim().trim_start_matches("./");
        let setting = if setting.is_empty() && engine == SiteEngine::Innk {
            "config.toml"
        } else {
            setting
        };
        let site_id = Self::id(engine, &base_path, setting)?;
        Ok(Self {
            local: None,
            context: PluginContext {
                engine,
                site_id,
                base_path,
                config_path: None,
                engine_executable,
                content_dir: "content".into(),
                content_paths: sections,
                image_path: images,
                hidden_path: hidden,
            },
            cron: false,
        })
    }

    // Keep the legacy Hugo installation directory. The two engines must never replace each
    // other's installed scripts even if the same SSH account owns both deployments.
    pub fn directory(&self) -> String {
        match self.context.engine {
            SiteEngine::Hugo => ".inn_plugins".into(),
            SiteEngine::Innk => format!(".inn_plugins/sites.d/{}", self.context.site_id),
        }
    }

    pub fn visible_fields(&self, manifest: &mut PluginManifest) {
        if self.local.is_some() {
            // Show schedules as unavailable, just like an SSH server without cron.
            manifest
                .triggers
                .retain(|trigger| !matches!(trigger, Trigger::Hook { .. }));
        }
        for trigger in &mut manifest.triggers {
            if let Trigger::Manual { input, .. } = trigger {
                input.retain(|field| {
                    field
                        .engines
                        .as_ref()
                        .is_none_or(|engines| engines.contains(&self.context.engine))
                });
            }
        }
    }

    pub fn supports(&self, manifest: &PluginManifest) -> bool {
        manifest.engines.contains(&self.context.engine)
            && (self.local.is_none()
                || (manifest.local_manual
                    && manifest.entry.ends_with(".py")
                    && manifest
                        .triggers
                        .iter()
                        .any(|t| matches!(t, Trigger::Manual { .. }))))
    }

    pub fn require(&self, manifest: &PluginManifest) -> Result<()> {
        ensure!(
            self.supports(manifest),
            "이 사이트에서 지원하지 않는 플러그인입니다."
        );
        Ok(())
    }
}

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

// Old simple labels keep their identity. For labels containing spaces, punctuation or
// non-ASCII characters use the same deterministic fallback in the offline job runner.
pub(super) fn legacy_id(label: &str) -> String {
    if valid_id(label) {
        label.to_owned()
    } else {
        format!("legacy-{:x}", Sha256::digest(label.as_bytes()))
    }
}

pub(crate) fn parse_manifest(name: &str, source: &str) -> Result<PluginManifest> {
    validate_plugin_name(name)?;
    let mut manifest: PluginManifest = serde_json::from_str(source.trim_start_matches('\u{feff}'))
        .context("plugin.json 형식을 확인하세요.")?;
    ensure!(manifest.name == name, "폴더와 플러그인 이름이 다릅니다.");
    validate_plugin_entry(&manifest.entry)?;
    ensure!(!manifest.engines.is_empty(), "지원하는 엔진이 없습니다.");
    let mut ids = HashSet::new();
    let mut manual = HashSet::new();
    for trigger in &mut manifest.triggers {
        if let Trigger::Manual {
            id,
            input,
            prepare_on_pc,
            ..
        } = trigger
        {
            if let Some(key) = id {
                ensure!(
                    valid_id(key) && manual.insert(key.clone()),
                    "수동 작업 ID를 확인하세요."
                );
            }
            ensure!(
                !*prepare_on_pc || id.is_some() && manifest.local_manual,
                "PC 수집에는 수동 작업 ID와 로컬 실행 지원이 필요합니다."
            );
            // B184. A pasted credential is never a plugin default or a stored value.
            for field in input.iter_mut() {
                if field.field_type == "password" {
                    field.default = None;
                }
            }
            ensure!(
                input.iter().all(|f| !matches!(
                    f.name.as_str(),
                    "action_id"
                        | "prepare_on_pc"
                        | "phase"
                        | "prepared"
                        | "context"
                        | "trigger"
                        | "type"
                )),
                "플러그인 입력에 예약된 이름이 있습니다."
            );
        }
        if let Trigger::Cron { id, label, .. } = trigger {
            ensure!(!label.trim().is_empty(), "예약 표시 이름이 비어 있습니다.");
            let key = id.get_or_insert_with(|| legacy_id(label));
            ensure!(
                valid_id(key) && ids.insert(key.clone()),
                "예약 ID가 올바르지 않거나 중복되었습니다."
            );
        }
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn site(engine: &str, config: &str) -> Result<PluginSite> {
        PluginSite::from_settings(serde_json::from_value(json!({
            "engine":engine, "hugo_config":{"base_path":"/srv/site","url":"https://example.org/"},
            "innk_config":{"base_path":"/srv/site/", "config_path":config},
        }))?)
    }

    fn example() -> serde_json::Value {
        json!({"name":"test","entry":"main.py","version":"1","description":"test",
            "triggers":[{"type":"cron","content":{"label":"Backup Stats (daily 3AM)","schedule":"0 3 * * *"}}]})
    }

    #[test]
    fn b184_secret_inputs_have_no_preset_and_keep_multiline_metadata() -> Result<()> {
        let mut raw = example();
        raw["triggers"] = json!([{"type":"manual","content":{
            "label":"Collect","input":[
                {"name":"request","type":"password","label":"Headers","default":"ignored",
                 "multiline":true, "group":"Session", "hint":"Optional"},
                {"name":"tag","type":"text","label":"Tag","default":"demo"}
            ]
        }}]);
        let parsed = serde_json::to_value(parse_manifest("test", &raw.to_string())?)?;
        let inputs = &parsed["triggers"][0]["content"]["input"];
        assert!(inputs[0]["default"].is_null());
        assert_eq!(inputs[0]["multiline"], true);
        assert_eq!(inputs[0]["group"], "Session");
        assert_eq!(inputs[0]["hint"], "Optional");
        assert_eq!(inputs[1]["default"], "demo");
        Ok(())
    }

    #[test]
    fn b183_manual_actions_require_unambiguous_ids_and_pc_opt_in() -> Result<()> {
        let mut raw = example();
        raw["triggers"] = json!([{"type":"manual","content":{
            "label":"Collect","id":"collect","input":[],"prepare_on_pc":true
        }}]);
        assert!(parse_manifest("test", &raw.to_string()).is_err());
        raw["local_manual"] = json!(true);
        let _ = parse_manifest("test", &raw.to_string())?;
        let action = raw["triggers"][0].clone();
        raw["triggers"] = json!([action, action]);
        assert!(parse_manifest("test", &raw.to_string()).is_err());
        raw["triggers"] = json!([action]);
        raw["triggers"][0]["content"]["input"] = json!([
            {"name":"prepared","type":"text","label":"Data","default":""}
        ]);
        assert!(parse_manifest("test", &raw.to_string()).is_err());
        Ok(())
    }

    #[test]
    fn b55_hugo_legacy_and_explicit_engines_are_disjoint() -> Result<()> {
        let hugo = site("hugo", "")?;
        let innk = site("innk", "config.toml")?;
        assert_ne!(hugo.context.site_id, innk.context.site_id);
        assert_ne!(
            innk.directory(),
            site("innk", "docs/preview.toml")?.directory()
        );
        assert_eq!(innk.directory(), site("innk", "./config.toml")?.directory());
        assert_eq!(innk.directory(), site("innk", "")?.directory());
        assert_eq!(hugo.directory(), ".inn_plugins");
        let mut raw = example();
        let old = parse_manifest("test", &raw.to_string())?;
        assert!(hugo.supports(&old));
        assert!(innk.require(&old).is_err());
        for spec in [
            json!([]),
            json!(["other"]),
            json!(["innk", "other"]),
            json!(null),
        ] {
            raw["engines"] = spec;
            assert!(parse_manifest("test", &raw.to_string()).is_err());
        }
        raw["engines"] = json!(["hugo", "innk"]);
        raw["triggers"].as_array_mut().unwrap().push(
            json!({"type":"manual","content":{"label":"Backup","input":[
                {"type":"boolean","name":"include_git","label":"Git","engines":["hugo"]},
                {"type":"text","name":"keep","label":"Keep"}
            ]}}),
        );
        let mut plugin = parse_manifest("test", &raw.to_string())?;
        innk.require(&plugin)?;
        innk.visible_fields(&mut plugin);
        assert!(
            matches!(&plugin.triggers[1], Trigger::Manual {input,..} if input.len()==1 && input[0].name=="keep")
        );
        let ctx = serde_json::to_value(innk.context)?;
        let keys: std::collections::BTreeSet<_> = ctx
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "engine",
                "base_path",
                "site_id",
                "config_path",
                "content_dir",
                "content_paths",
                "image_path",
                "hidden_path"
            ]
            .into_iter()
            .collect()
        );
        Ok(())
    }

    #[test]
    fn b72_only_the_active_hugo_executable_is_passed_to_plugins() -> Result<()> {
        for engine in ["hugo", "innk"] {
            let settings = serde_json::from_value(json!({
                "engine":engine, "innk_config":{"base_path":"/srv/innk"},
                "hugo_config":{"base_path":"/srv/site","url":"https://example.org/",
                    "hugo_cmd_path":"/opt/hugo/hugo"}
            }))?;
            let args = serde_json::to_value(PluginSite::from_settings(settings)?.context)?;
            assert_eq!(
                args["engine_executable"].as_str(),
                (engine == "hugo").then_some("/opt/hugo/hugo")
            );
        }
        Ok(())
    }

    #[test]
    fn b55_cron_ids_are_stable_and_labels_remain_display_text() -> Result<()> {
        let mut raw = example();
        for label in [
            "Weekly backup",
            "Auto push",
            "Monthly squash",
            "Backup GoatCounter (daily 3AM)",
            "Backup Remark42 (daily 3AM)",
            "블로그 백업",
        ] {
            raw["triggers"][0]["content"]["label"] = json!(label);
            let plugin = parse_manifest("test", &raw.to_string())?;
            assert!(
                matches!(&plugin.triggers[0],Trigger::Cron{id:Some(id),label:text,..} if valid_id(id) && text==label && *id==legacy_id(label))
            );
        }
        assert_eq!(legacy_id("weekly-backup"), "weekly-backup");
        for bad in ["", "not an id", "a/b", "한글"] {
            raw["triggers"][0]["content"]["id"] = json!(bad);
            assert!(parse_manifest("test", &raw.to_string()).is_err());
        }
        raw["triggers"][0]["content"]["id"] = json!("weekly-backup");
        assert!(parse_manifest("test", &raw.to_string()).is_ok());
        let duplicate = raw["triggers"][0].clone();
        raw["triggers"].as_array_mut().unwrap().push(duplicate);
        assert!(parse_manifest("test", &raw.to_string()).is_err());
        assert!(parse_manifest("other", &example().to_string()).is_err());
        Ok(())
    }
}
