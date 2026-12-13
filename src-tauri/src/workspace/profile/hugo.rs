//! CMS-01/03. Legacy SSH installations provide a binding without a site TOML.
use super::{read_dir, ImageLayout, Layout, WorkspaceProfile};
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
        profile: WorkspaceProfile::Hugo,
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
        profile: WorkspaceProfile::Hugo,
        content: directory(table, "contentDir", "content")?,
        images: ImageLayout::HugoStatic(directory(table, "staticDir", "static")?),
        config: Some(path.to_string()),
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

pub(super) fn draft(common: &str) -> String {
    format!("---\n{common}draft: true\n---\n\n")
}
