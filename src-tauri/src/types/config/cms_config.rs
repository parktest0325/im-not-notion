use serde::{Serialize, Deserialize, Deserializer};
use typeshare::typeshare;

#[typeshare]
#[derive(Serialize, Debug, Clone, Default)]
pub struct HugoConfig {
    pub url: String,
    pub hugo_cmd_path: String,
    pub base_path: String,
    pub content_paths: Vec<String>,
    pub image_path: String,
    pub hidden_path: String,
}

/// 역직렬화: content_path (문자열) / content_paths (배열) 둘 다 지원
impl<'de> Deserialize<'de> for HugoConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            url: String,
            #[serde(default)]
            hugo_cmd_path: String,
            #[serde(default)]
            base_path: String,
            #[serde(default)]
            content_path: Option<String>,
            #[serde(default)]
            content_paths: Option<Vec<String>>,
            #[serde(default)]
            image_path: String,
            #[serde(default)]
            hidden_path: String,
        }

        let raw = Raw::deserialize(deserializer)?;

        let content_paths = if let Some(paths) = raw.content_paths {
            paths.into_iter().filter(|s| !s.is_empty()).collect()
        } else if let Some(path) = raw.content_path {
            if path.is_empty() { vec![] } else { vec![path] }
        } else {
            vec![]
        };

        Ok(HugoConfig {
            url: raw.url,
            hugo_cmd_path: raw.hugo_cmd_path,
            base_path: raw.base_path,
            content_paths,
            image_path: raw.image_path,
            hidden_path: raw.hidden_path,
        })
    }
}

/// suffix에서 `..`/`.` 컴포넌트를 제거해 content 디렉토리 밖 접근을 차단
fn sanitize_suffix(suffix: &str) -> String {
    let cleaned: Vec<&str> = suffix
        .split('/')
        .filter(|c| !c.is_empty() && *c != "." && *c != "..")
        .collect();
    if cleaned.is_empty() {
        String::new()
    } else {
        format!("/{}", cleaned.join("/"))
    }
}

impl HugoConfig {
    pub fn is_empty(&self) -> bool {
        self.base_path.is_empty() && self.content_paths.is_empty()
    }

    /// 일반 콘텐츠 절대경로: {base_path}/content{suffix}
    /// suffix에 섹션이 포함됨: e.g. "/posts/my-post/_index.md"
    pub fn content_abs(&self, suffix: &str) -> String {
        format!("{}/content{}", self.base_path, sanitize_suffix(suffix))
    }

    /// 숨김 콘텐츠 절대경로: {base_path}/content/{hidden_path}{suffix}
    pub fn hidden_abs(&self, suffix: &str) -> String {
        format!("{}/content/{}{}", self.base_path, self.hidden_path, sanitize_suffix(suffix))
    }
}

// CMS-03. The engine belongs to the remote site. Unversioned server settings are Hugo.
#[typeshare]
#[derive(Serialize, Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SiteEngine {
    #[default]
    Hugo,
    Innk,
}

#[typeshare]
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
#[serde(default)]
pub struct InnkConfig {
    pub base_path: String,
    pub config_path: String,
}

#[typeshare]
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
#[serde(default)]
pub struct CmsConfig {
    pub engine: SiteEngine,
    // B53. Require an explicit opt-in before executing the site-root helper.
    pub use_agent: bool,
    // B70. Optional systemd user unit, never a shell command.
    pub restart_service: String,
    pub hugo_config: HugoConfig,
    pub innk_config: InnkConfig,
}

impl CmsConfig {
    pub fn hugo(&self) -> anyhow::Result<&HugoConfig> {
        anyhow::ensure!(self.engine == SiteEngine::Hugo && !self.hugo_config.base_path.is_empty(),
            "Hugo 사이트에 연결할 때만 사용할 수 있습니다.");
        Ok(&self.hugo_config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // CMS-01. 예전 서버에 다시 접속해도 선택한 섹션과 숨김 폴더를 유지한다.
    #[test]
    fn existing_hugo_settings_keep_their_paths() {
        let legacy: CmsConfig = serde_json::from_str(
            r#"{"hugo_config":{"base_path":"/site","content_path":"posts","hidden_path":"hidden"}}"#,
        ).unwrap();
        assert_eq!(legacy.engine, SiteEngine::Hugo);
        let hugo = legacy.hugo().unwrap();
        assert_eq!(hugo.content_paths, ["posts"]);
        assert_eq!(hugo.content_abs("/posts/a.md"), "/site/content/posts/a.md");
        assert_eq!(hugo.hidden_abs("/posts/a.md"), "/site/content/hidden/posts/a.md");

        let current: CmsConfig = serde_json::from_str(
            r#"{"hugo_config":{"content_path":"old","content_paths":["blog","","projects"]}}"#,
        ).unwrap();
        let stored = serde_json::to_string(&current).unwrap();
        let loaded: CmsConfig = serde_json::from_str(&stored).unwrap();
        assert_eq!(loaded.hugo_config.content_paths, ["blog", "projects"]);
    }

    #[test]
    fn server_selects_its_own_engine_and_rejects_unknown_engines() {
        let server: CmsConfig = serde_json::from_str(
            r#"{"engine":"innk","innk_config":{"base_path":"/srv/innk","config_path":"test.toml"},
                "hugo_config":{"base_path":"/srv/old-hugo"}}"#,
        ).unwrap();
        assert_eq!(server.engine, SiteEngine::Innk);
        assert_eq!(server.innk_config.base_path, "/srv/innk");
        assert_eq!(server.innk_config.config_path, "test.toml");
        assert!(server.hugo().is_err());
        assert!(serde_json::from_str::<CmsConfig>(r#"{"engine":"unknown"}"#).is_err());
    }
}
