//! CMS-01/03. Legacy SSH installations provide a binding without a site TOML.
use super::{
    read_dir, yaml_title_date, BlogEngine, FolderField, FolderSpec, ImageLayout, Layout, PostField,
    TreeMode, WorkspaceCapabilities, WorkspaceProfile,
};
use anyhow::{ensure, Context, Result};

pub fn hugo_image_dir(images: &str) -> &str {
    match images.trim_matches('/') {
        "" => "static",
        dir => dir,
    }
}

pub(super) fn registered(hidden: &str, images: &str) -> Result<Layout> {
    let hidden = hidden.trim_matches('/');
    Ok(Layout {
        engine: Box::new(HugoEngine { registered: true }),
        content: "content".into(),
        images: ImageLayout::HugoSections(read_dir(hugo_image_dir(images))?),
        hidden_dir: if hidden.is_empty() {
            None
        } else {
            Some(read_dir(hidden)?)
        },
        ..Layout::plain()
    })
}

pub(super) fn matches(path: &str, table: &toml::Table) -> bool {
    path.rsplit('/').next() == Some("hugo.toml")
        || table.keys().any(|key| {
            matches!(
                key.to_ascii_lowercase().as_str(),
                "baseurl" | "contentdir" | "languagecode" | "theme" | "title"
            )
        })
}

pub(super) fn layout(path: &str, table: &toml::Table) -> Result<Layout> {
    ensure!(
        !super::innk::matches(table),
        "innk 설정입니다. 서버의 사이트 설정을 확인하세요."
    );
    Ok(Layout {
        engine: Box::new(HugoEngine { registered: false }),
        content: directory(table, "contentDir", "content")?,
        images: ImageLayout::HugoStatic(directory(table, "staticDir", "static")?),
        config: Some(path.to_string()),
        site_url: table
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("baseURL"))
            .and_then(|(_, v)| v.as_str())
            .and_then(super::site_url),
        ..Layout::plain()
    })
}

fn directory(config: &toml::Table, key: &str, default: &str) -> Result<String> {
    let value = config.iter().find(|(k, _)| k.eq_ignore_ascii_case(key));
    match value {
        None => Ok(default.into()),
        Some((_, value)) => read_dir(
            value
                .as_str()
                .context("단일 Hugo 디렉터리 경로만 지원합니다.")?,
        ),
    }
}

// B54. A Hugo TOML on disk and a registered Hugo site share the same
// document rules. Only the registered site has section tools and hooks.
struct HugoEngine {
    registered: bool,
}

impl BlogEngine for HugoEngine {
    fn profile(&self) -> WorkspaceProfile {
        WorkspaceProfile::Hugo
    }

    fn capabilities(&self) -> WorkspaceCapabilities {
        WorkspaceCapabilities {
            tree_mode: if self.registered {
                TreeMode::Sections
            } else {
                TreeMode::Folders
            },
            folder: Some(FolderSpec {
                filename: "_index.md".into(),
                page: true,
                open_on_select: self.registered,
            }),
            plugins: self.registered,
            server_restart: self.registered,
            sync_images: self.registered,
            image_syntax: super::ImageSyntax::Fragment,
            ..WorkspaceCapabilities::default()
        }
    }

    fn folder_fields(&self, _path: &str) -> Vec<FolderField> {
        use FolderField::*;
        vec![Title, Weight, Description, Draft]
    }

    fn folder_order(&self, _path: &str) -> super::FolderOrder {
        super::FolderOrder::WeightDate
    }

    fn fields(&self, _path: &str) -> Vec<PostField> {
        use PostField::*;
        vec![Title, Timestamp, Draft, Tags]
    }

    fn draft(&self, _path: &str, title: &str) -> Result<String> {
        let common = yaml_title_date(title)?;
        Ok(format!("---\n{common}draft: true\n---\n\n"))
    }

    fn page_path(&self, path: &str, text: &str) -> Option<String> {
        Some(page_path(path, text))
    }
}

// B48. Hugo's default pretty URLs. A section index names its folder, while
// a leaf bundle's slug replaces the last folder, just like a regular filename.
fn page_path(path: &str, text: &str) -> String {
    let fields = crate::workspace::frontmatter::parse(text);
    let field = |key: &str| {
        let value = fields.as_ref()?.get(key)?.as_str()?.trim();
        (!value.is_empty()
            && !value.starts_with("//")
            && !value.contains([':', '\\', '?', '#'])
            && !value.split('/').any(|part| matches!(part, "." | "..")))
        .then_some(value.trim_start_matches('/'))
    };
    if let Some(url) = field("url") {
        let file = super::split(url).1;
        return if file.is_empty() || file.contains('.') {
            url.to_owned()
        } else {
            format!("{url}/")
        };
    }
    let (folder, file) = super::split(path.strip_suffix(".md").unwrap_or(path));
    let section = file.eq_ignore_ascii_case("_index");
    let (folder, name) = if section || file.eq_ignore_ascii_case("index") {
        super::split(folder)
    } else {
        (folder, file)
    };
    let name = if section {
        name
    } else {
        field("slug").unwrap_or(name)
    };
    let raw = crate::workspace::store::join(folder, name.trim_matches('/'));
    let mut result = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c.is_alphanumeric() || "/.-_+~@#".contains(c) {
            result.extend(c.to_lowercase());
        } else if c == ' ' {
            result.push('-');
        } else if c == '%'
            && chars
                .as_str()
                .as_bytes()
                .get(..2)
                .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        {
            result.push('%');
        }
    }
    if !result.is_empty() && !result.ends_with('/') {
        result.push('/');
    }
    result
}
