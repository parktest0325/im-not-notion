//! B54, CMS-21. Choose the engine when opening the site. Editing never has
//! to rediscover the profile or combine it with a transport.
mod hugo;
mod innk;
mod markdown;
pub use hugo::hugo_image_dir;

use super::store::{split, validate, Kind, Store};
use anyhow::{ensure, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};
use tauri::Url;
use typeshare::typeshare;

#[typeshare]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceProfile {
    Markdown,
    Hugo,
    Innk,
}

// CMS-08, B43. Choose one image convention when opening the site.
pub(super) enum ImageLayout {
    Adjacent,
    HugoStatic(String),
    HugoSections(String),
}

pub(super) struct Layout {
    pub engine: Box<dyn BlogEngine>,
    pub content: String,
    pub config: Option<String>,
    pub site_url: Option<String>,
    pub images: ImageLayout,
    pub shared: bool,
    pub hidden_dir: Option<String>,
}

fn read_dir(raw: &str) -> Result<String> {
    let value = raw.strip_prefix("./").unwrap_or(raw).trim_end_matches('/');
    validate(value)?;
    Ok(value.to_string())
}

impl Layout {
    fn plain() -> Self {
        Self {
            engine: Box::new(markdown::MarkdownEngine),
            content: String::new(),
            config: None,
            site_url: None,
            images: ImageLayout::Adjacent,
            shared: false,
            hidden_dir: None,
        }
    }

    pub fn configured_hugo(hidden: &str, images: &str) -> Result<Self> {
        hugo::registered(hidden, images)
    }

    // CMS-03. Only a local folder uses discovery. A registered site always supplies its engine.
    pub fn resolve(
        store: &Store,
        profile: Option<WorkspaceProfile>,
        config: Option<&str>,
    ) -> Result<Self> {
        use WorkspaceProfile::*;
        let path = match (profile, config) {
            (Some(Markdown), None) => return Ok(Self::plain()),
            (Some(Markdown), Some(_)) => {
                anyhow::bail!("Markdown 폴더에는 사이트 설정을 지정할 수 없습니다.")
            }
            (_, Some(path)) => path,
            (Some(Innk), None) => {
                if store.kind("config.toml")?.is_some() {
                    "config.toml"
                } else {
                    "config.example.toml"
                }
            }
            (Some(Hugo), None) => {
                if store.kind("hugo.toml")?.is_some() {
                    "hugo.toml"
                } else {
                    "config.toml"
                }
            }
            (None, None) => match (store.kind("hugo.toml")?, store.kind("config.toml")?) {
                (Some(_), Some(_)) => {
                    anyhow::bail!("여러 설정이 있습니다. 사용할 설정 파일의 경로를 입력하세요.")
                }
                (Some(_), None) => "hugo.toml",
                (None, Some(_)) => "config.toml",
                (None, None) if store.kind("config.example.toml")?.is_some() => {
                    "config.example.toml"
                }
                (None, None) => return Ok(Self::plain()),
            },
        };
        ensure!(path.ends_with(".toml"), "TOML 설정 경로를 지정하세요.");
        let source = store.read(path)?;
        // Never include settings or raw parser diagnostics in the UI.
        let table = toml::from_str::<toml::Table>(source.trim_start_matches('\u{feff}'))
            .map_err(|_| anyhow::anyhow!("{path} 설정의 TOML 형식을 확인하세요."))?;
        match profile {
            Some(Innk) => innk::layout(store, path, &table),
            Some(Hugo) => hugo::layout(path, &table),
            None if innk::matches(&table) => innk::layout(store, path, &table),
            None if hugo::matches(path, &table) => hugo::layout(path, &table),
            None => {
                anyhow::bail!("연결할 사이트를 확인할 수 없습니다. 설정 파일 경로를 확인하세요.")
            }
            Some(Markdown) => unreachable!(),
        }
    }

    pub fn check(&self, store: &Store) -> Result<()> {
        ensure!(
            store.kind(&self.content)? == Some(Kind::Directory),
            "콘텐츠 폴더를 찾을 수 없습니다. {}",
            self.content
        );
        Ok(())
    }
}

// B48. Only an HTTP(S) site root can be used as the browser destination.
pub(super) fn site_url(raw: &str) -> Option<String> {
    let mut base = Url::parse(raw.trim()).ok()?;
    if !matches!(base.scheme(), "http" | "https")
        || !base.username().is_empty()
        || base.password().is_some()
        || base.query().is_some()
        || base.fragment().is_some()
    {
        return None;
    }
    if !base.path().ends_with('/') {
        base.set_path(&format!("{}/", base.path()));
    }
    Some(base.into())
}

// B54. These keys describe the document. The UI owns their labels and inputs.
#[typeshare]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PostField {
    Title,
    Date,
    Timestamp,
    Draft,
    Visibility,
    Protected,
    Tags,
    Description,
    Category,
    Series,
    SeriesOrder,
    // B165, B166. Portable article metadata, independent of the active theme.
    CoverImage,
    Pinned,
    Id,
}

// B59. An editor can support layout controls without knowing the site or transport.
#[typeshare]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageSyntax {
    #[default]
    Markdown,
    Attributes,
    Fragment,
}

// B156, B187. Public routing is independent of INN's explorer settings.
// Only a legacy site has an empty catch-all folder.
#[typeshare]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ContentSection {
    pub id: String,
    pub label: String,
    pub folder: String,
    pub url: String,
    pub blog: bool,
    #[serde(skip)]
    #[typeshare(skip)]
    pub paths: Vec<SectionPath>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionPath {
    pub folder: String,
    pub url: String,
    pub alias: Option<String>,
}

impl ContentSection {
    // B187. An explicit path owns its old and new prefixes. Two ordinary
    // blog roots can share a prefix if their complete article URLs differ.
    fn best_route<'a>(sections: &'a [Self], url: &str) -> Option<(&'a Self, &'a str, &'a str)> {
        sections
            .iter()
            .flat_map(|s| {
                std::iter::once((s, "", s.url.as_str())).chain(s.paths.iter().flat_map(move |p| {
                    std::iter::once(&p.url)
                        .chain(p.alias.iter())
                        .map(move |u| (s, p.folder.as_str(), u.as_str()))
                }))
            })
            .filter(|(_, _, prefix)| url.starts_with(prefix))
            .max_by_key(|(_, _, prefix)| prefix.len())
    }

    fn matches_url(&self, sections: &[Self], url: &str, local: &str) -> bool {
        let Some((owner, folder, prefix)) = Self::best_route(sections, url) else {
            return false;
        };
        if folder.is_empty() {
            return url != prefix
                && (owner.id == self.id || (owner.blog && self.blog))
                && url
                    .strip_prefix(&self.url)
                    .and_then(|s| s.strip_suffix('/'))
                    == Some(local);
        }
        if owner.id != self.id {
            return false;
        }
        let Some(tail) = local.strip_prefix(folder) else {
            return false;
        };
        let suffix = &url[prefix.len()..];
        if tail.is_empty() {
            suffix.is_empty()
        } else {
            tail.strip_prefix('/')
                .is_some_and(|s| suffix.strip_suffix('/') == Some(s))
        }
    }

    // Used only on creation, movement and a click in visitor statistics.
    // Callers revalidate each source with the engine before using it.
    pub(super) fn candidates(sections: &[Self], url: &str) -> Vec<(String, String)> {
        let Some((owner, folder, prefix)) = Self::best_route(sections, url) else {
            return vec![];
        };
        let mut files = vec![];
        for s in sections {
            let local = if folder.is_empty() {
                let Some(local) = url.strip_prefix(&s.url).and_then(|p| p.strip_suffix('/')) else {
                    continue;
                };
                local.to_owned()
            } else if s.id == owner.id {
                let suffix = url[prefix.len()..].trim_end_matches('/');
                if suffix.is_empty() {
                    folder.to_owned()
                } else {
                    format!("{folder}/{suffix}")
                }
            } else {
                continue;
            };
            if local.is_empty() || !s.matches_url(sections, url, &local) {
                continue;
            }
            let (current, alias) = s.addresses(&local);
            if current != url && alias.as_deref() != Some(url) {
                continue;
            }
            let stem = if s.folder.is_empty() {
                local
            } else {
                format!("{}/{local}", s.folder)
            };
            files.push((format!("{stem}.md"), current.clone()));
            files.push((format!("{stem}/index.md"), current));
        }
        files
    }

    pub(super) fn addresses(&self, local: &str) -> (String, Option<String>) {
        for p in &self.paths {
            if let Some(tail) = local.strip_prefix(&p.folder) {
                if !tail.is_empty() && !tail.starts_with('/') {
                    continue;
                }
                let make = |prefix: &str| {
                    if tail.is_empty() {
                        prefix.to_owned()
                    } else {
                        format!("{}{}/", prefix, &tail[1..])
                    }
                };
                return (make(&p.url), p.alias.as_deref().map(make));
            }
        }
        (format!("{}{local}/", self.url), None)
    }

    fn relative<'a>(&self, path: &'a str) -> Option<&'a str> {
        if self.folder.is_empty() {
            return Some(path);
        }
        let tail = path.strip_prefix(&self.folder)?;
        if tail.is_empty() {
            Some("")
        } else {
            tail.strip_prefix('/')
        }
    }
}

// B189. Each engine chooses its ordering rule separately from file visibility.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FolderOrder {
    Name,
    Menu,
    WeightDate,
}

// B189. Tree transport and a directory's editable file are independent.
#[typeshare]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TreeMode {
    #[default]
    Folders,
    Sections,
}

#[typeshare]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FolderField {
    Title,
    Weight,
    Description,
    Draft,
    Visibility,
}

#[typeshare]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FolderSpec {
    pub filename: String,
    // Some engines publish this file as a Markdown page with images and a URL.
    pub page: bool,
}

// CMS-21. Capabilities are resolved once, never accepted from a command payload.
#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WorkspaceCapabilities {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_sections: Option<Vec<ContentSection>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderSpec>,
    pub tree_mode: TreeMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden_dir: Option<String>,
    // B69. The hide button updates a YAML field in this engine.
    pub metadata_visibility: bool,
    pub folder_navigation: bool,
    pub sync_images: bool,
    pub image_syntax: ImageSyntax,
    pub plugins: bool,
    // B55. Only an opened SSH connection can confirm scheduling support.
    pub cron: bool,
    pub server_restart: bool,
    // B74. Only the innk engine has the visit database contract.
    pub visitor_stats: bool,
    pub community: bool,
    // B151. Per-site notification delivery is independent of visit tracking.
    pub notifications: bool,
    pub terminal: bool,
    pub file_explorer: bool,
}

impl Layout {
    pub fn capabilities(&self, remote: bool) -> WorkspaceCapabilities {
        let mut caps = self.engine.capabilities();
        caps.hidden_dir.clone_from(&self.hidden_dir);
        caps.terminal = remote;
        caps.file_explorer = remote;
        // B57. A local TOML site can run explicitly installed manual plugins.
        if !remote {
            caps.plugins = self.config.is_some();
        }
        caps.server_restart &= remote;
        caps
    }
}

// B156. The selected engine owns immutable, site-specific routing rules.
pub(super) trait BlogEngine: Send + Sync {
    fn profile(&self) -> WorkspaceProfile;
    fn draft(&self, path: &str, title: &str) -> Result<String>;

    fn fields(&self, _path: &str) -> Vec<PostField> {
        Vec::new()
    }
    fn capabilities(&self) -> WorkspaceCapabilities {
        WorkspaceCapabilities::default()
    }
    fn page_path(&self, _path: &str, _text: &str) -> Option<String> {
        None
    }
    // B191. Non-article files may travel with a directory, but are never
    // treated as posts by the rename or deletion plan.
    fn article_name(&self, name: &str) -> bool {
        name.ends_with(".md")
    }
    fn validate_path(&self, _path: &str, _folder: bool) -> Result<()> {
        Ok(())
    }
    fn alternatives(&self, _path: &str) -> Vec<String> {
        Vec::new()
    }
    fn validate_directory_change(&self, _path: &str) -> Result<()> {
        Ok(())
    }
    fn validate_move(&self, _from: &str, _to: &str) -> Result<()> {
        Ok(())
    }
    fn validate_image(&self, _post: &str, _name: &str) -> Result<()> {
        Ok(())
    }
    fn skip_ignored_paths(&self) -> bool {
        false
    }
    // B189. The selected engine owns both the editable fields and inheritance.
    fn folder_fields(&self, _directory: &str) -> Vec<FolderField> {
        Vec::new()
    }
    fn folder_visibility(&self, _text: &str) -> Result<&'static str> {
        Ok("public")
    }
    fn folder_order(&self, _path: &str) -> FolderOrder {
        FolderOrder::Name
    }
    // B79. Only engines with a matching on-disk protection format support this action.
    fn hash_post_password(&self, _password: &str) -> Result<String> {
        anyhow::bail!("이 연결은 글 비밀번호를 지원하지 않습니다.")
    }
    fn prepare_save(
        &self,
        _path: &str,
        _old: &str,
        _text: &mut String,
        _shared: bool,
    ) -> Result<Option<std::ops::Range<usize>>> {
        Ok(None)
    }
}

impl dyn BlogEngine {
    // B48. Keep the configured host and base directory, even for a Hugo URL override.
    pub(super) fn page_url(&self, base: Option<&str>, path: &str, text: &str) -> Option<String> {
        let mut url = Url::parse(base?).ok()?;
        let page = self.page_path(path, text)?;
        let root = url.path().to_owned();
        url.set_path(&format!("{root}{page}"));
        url.path().starts_with(&root).then(|| url.into())
    }

    pub(super) fn path(&self, path: &str, folder: bool) -> Result<()> {
        validate(path)?;
        if !folder {
            ensure!(path.ends_with(".md"), "확장자가 .md인 파일을 선택하세요.");
        }
        self.validate_path(path, folder)
    }
}

fn yaml_title_date(title: &str) -> Result<String> {
    let title = serde_json::to_string(title)?;
    let date = Local::now().date_naive();
    Ok(format!("title: {title}\ndate: {date}\n"))
}

pub(super) fn assets(path: &str) -> String {
    let file = split(path).1;
    if file == "index.md" {
        "images".to_string()
    } else {
        format!("{}.assets", file.strip_suffix(".md").unwrap_or(file))
    }
}
