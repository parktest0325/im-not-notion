use serde::{Serialize, Deserialize, Deserializer};
use typeshare::typeshare;

// B180. Explorer labels are site preferences. Public URLs are always owned by the engine.
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ExplorerSection {
    pub folder: String,
    pub label: String,
}

// B186. The content root is a view, never a literal path. Older INN readers
// can still use every folder in explorer_sections and ignore this preference.
#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ExplorerRoot {
    pub label: String,
    pub position: u32,
}

fn valid_label(label: &str) -> bool {
    !label.is_empty() && label.trim() == label && !label.chars().any(char::is_control)
}

pub fn validate_layout(
    sections: &[ExplorerSection],
    root: Option<&ExplorerRoot>,
    folders_only: Option<bool>,
) -> anyhow::Result<()> {
    // B187. Distinguish an explicit selection from a legacy list of additions.
    if folders_only == Some(true) {
        anyhow::ensure!(
            root.is_none() && !sections.is_empty(),
            "기본 폴더 없이 표시할 섹션을 하나 이상 지정하세요."
        );
    }
    if let Some(root) = root {
        anyhow::ensure!(
            valid_label(&root.label),
            "기본 글 폴더의 이름을 확인하세요."
        );
    }
    validate_sections(sections)
}

fn validate_sections(sections: &[ExplorerSection]) -> anyhow::Result<()> {
    use anyhow::ensure;
    let mut folders = std::collections::HashSet::new();
    for ExplorerSection { folder, label } in sections {
        ensure!(valid_label(label), "탐색기 섹션 이름을 확인하세요.");
        ensure!(
            folder.split('/').all(|part| !part.is_empty()
                && part.trim() == part
                && !part.starts_with('.')
                && !part.ends_with('.')
                && !part.to_ascii_lowercase().ends_with(".assets")
                && !part
                    .chars()
                    .any(|c| c.is_control() || "\\:*?\"<>|".contains(c))),
            "콘텐츠 폴더 기준의 상대 경로를 입력하세요. 예) archive 또는 notes/rust"
        );
        ensure!(
            folders.insert(folder.to_lowercase()),
            "탐색기 섹션 경로가 중복되었습니다."
        );
    }
    Ok(())
}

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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explorer_sections: Vec<ExplorerSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explorer_root: Option<ExplorerRoot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explorer_folders_only: Option<bool>,
    pub hugo_config: HugoConfig,
    pub innk_config: InnkConfig,
}

impl CmsConfig {
    pub fn validate_explorer(&self) -> anyhow::Result<()> {
        validate_layout(
            &self.explorer_sections,
            self.explorer_root.as_ref(),
            self.explorer_folders_only,
        )?;
        if self.engine == SiteEngine::Hugo {
            // B186. A registered Hugo root would enumerate the hidden tree.
            anyhow::ensure!(
                self.explorer_root.is_none() && self.explorer_folders_only != Some(true),
                "SSH Hugo는 글 폴더 아래의 섹션 경로를 입력하세요."
            );
            let hidden = self
                .hugo_config
                .hidden_path
                .trim_matches('/')
                .to_lowercase();
            let paths = self
                .explorer_sections
                .iter()
                .map(|s| &s.folder)
                .chain(&self.hugo_config.content_paths);
            for folder in paths {
                let path = folder.to_lowercase();
                anyhow::ensure!(
                    path != ".",
                    "SSH Hugo는 글 폴더 아래의 섹션 경로를 입력하세요."
                );
                anyhow::ensure!(
                    hidden.is_empty()
                        || (path != hidden
                            && !path.starts_with(&format!("{hidden}/"))
                            && !hidden.starts_with(&format!("{path}/"))),
                    "Hugo 숨김 경로와 탐색기 섹션이 겹칩니다."
                );
            }
        }
        Ok(())
    }

    pub fn hugo(&self) -> anyhow::Result<&HugoConfig> {
        anyhow::ensure!(self.engine == SiteEngine::Hugo && !self.hugo_config.base_path.is_empty(),
            "Hugo 사이트에 연결할 때만 사용할 수 있습니다.");
        Ok(&self.hugo_config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b180_explorer_paths_are_relative_and_unambiguous() {
        let section = |folder: &str| ExplorerSection {
            folder: folder.into(),
            label: "연구".into(),
        };
        assert!(validate_sections(&[section("자료/2026"), section("자료")]).is_ok());
        for folder in [
            "",
            "../outside",
            "a/../b",
            "a//b",
            "/absolute",
            "a/",
            "C:\\files",
            ".git",
            "post.assets",
        ] {
            assert!(validate_sections(&[section(folder)]).is_err(), "{folder}");
        }
        assert!(validate_sections(&[section("Archive"), section("archive")]).is_err());
    }

    #[test]
    fn b186_root_is_a_view_and_cannot_open_the_registered_hugo_hidden_tree() {
        let row = |path: &str| ExplorerSection {
            folder: path.into(),
            label: "자료".into(),
        };
        let mut root = ExplorerRoot {
            label: "블로그".into(),
            position: 1,
        };
        assert!(validate_layout(&[row("notes/git")], Some(&root), None).is_ok());
        root.label = " ".into();
        assert!(validate_layout(&[], Some(&root), None).is_err());
        for path in [".", "./", "./notes", "a/./b", "a/.", "..", ".private"] {
            assert!(validate_sections(&[row(path)]).is_err());
        }
        let mut cms = CmsConfig::default();
        cms.hugo_config.hidden_path = "secret/hidden".into();
        for path in [".", "Secret", "secret/hidden", "Secret/Hidden/page"] {
            cms.explorer_sections = vec![row(path)];
            assert!(cms.validate_explorer().is_err());
        }
        cms.explorer_sections = vec![row("resources")];
        cms.explorer_root = Some(ExplorerRoot {
            label: "글".into(),
            position: 0,
        });
        assert!(cms.validate_explorer().is_err());
        cms.engine = SiteEngine::Innk;
        assert!(cms.validate_explorer().is_ok());
    }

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
