//! CMS-01/03. Legacy SSH installations provide a binding without a site TOML.
use super::{read_dir, Layout, WorkspaceProfile};
use anyhow::{ensure, Context, Result};

pub(super) fn registered(hidden: &str, images: &str) -> Result<Layout> {
    let images = images.trim_matches('/');
    let hidden = hidden.trim_matches('/');
    Ok(Layout {
        profile: WorkspaceProfile::Hugo,
        content: "content".into(),
        static_dir: Some(read_dir(if images.is_empty() { "static" } else { images })?),
        hidden_dir: if hidden.is_empty() {
            None
        } else {
            Some(read_dir(hidden)?)
        },
        hugo_tools: true,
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
        static_dir: Some(directory(table, "staticDir", "static")?),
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
