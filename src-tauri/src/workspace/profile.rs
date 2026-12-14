//! CMS-03, CMS-06. Dispatch on the site's profile here, independently of disk and SFTP.
mod hugo;
mod innk;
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
    pub profile: WorkspaceProfile,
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
            profile: WorkspaceProfile::Markdown,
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
            Some(Innk) => innk::layout(path, &table),
            Some(Hugo) => hugo::layout(path, &table),
            None if innk::matches(&table) => innk::layout(path, &table),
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

impl WorkspaceProfile {
    // B48. Keep the configured host and base directory, even for a Hugo URL override.
    pub(super) fn page_url(self, base: Option<&str>, path: &str, text: &str) -> Option<String> {
        let mut url = Url::parse(base?).ok()?;
        let page = match self {
            Self::Innk => innk::page_path(path),
            Self::Hugo => hugo::page_path(path, text),
            Self::Markdown => return None,
        };
        let root = url.path().to_owned();
        url.set_path(&format!("{root}{page}"));
        url.path().starts_with(&root).then(|| url.into())
    }

    pub(super) fn path(self, path: &str, folder: bool) -> Result<()> {
        validate(path)?;
        if !folder {
            ensure!(path.ends_with(".md"), "확장자가 .md인 파일을 선택하세요.");
        }
        if self == Self::Innk {
            innk::validate_path(path, folder)?;
        }
        Ok(())
    }

    pub(super) fn alternative(self, path: &str) -> Option<String> {
        (self == Self::Innk).then(|| innk::alternative(path))
    }

    pub(super) fn validate_move(self, from: &str, to: &str) -> Result<()> {
        if self == Self::Innk {
            innk::validate_move(from, to)?;
        }
        Ok(())
    }

    pub(super) fn validate_image(self, post: &str, name: &str) -> Result<()> {
        if self == Self::Innk {
            innk::validate_image(post, name)?;
        }
        Ok(())
    }

    pub(super) fn draft(self, path: &str, title: &str) -> Result<String> {
        let title = title.trim();
        ensure!(!title.is_empty(), "제목을 입력하세요.");
        if self == Self::Markdown {
            return Ok(format!("# {title}\n\n"));
        }
        let date = Local::now().date_naive();
        let title = serde_json::to_string(title)?;
        let common = format!("title: {title}\ndate: {date}\n");
        match self {
            Self::Hugo => Ok(hugo::draft(&common)),
            Self::Innk => Ok(innk::draft(path, &common)),
            Self::Markdown => unreachable!(),
        }
    }

    pub(super) fn prepare_save(
        self,
        path: &str,
        old: &str,
        text: &mut String,
        shared: bool,
    ) -> Result<Option<std::ops::Range<usize>>> {
        match self {
            Self::Innk => innk::prepare(path, old, text, shared),
            Self::Hugo | Self::Markdown => Ok(None),
        }
    }
}

pub(super) fn assets(path: &str) -> String {
    let file = split(path).1;
    if file == "index.md" {
        "images".to_string()
    } else {
        format!("{}.assets", file.strip_suffix(".md").unwrap_or(file))
    }
}
