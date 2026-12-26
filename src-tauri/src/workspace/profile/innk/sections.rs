//! B156/B187. Mirror innk's section rules without forwarding raw TOML,
//! unrelated options, template headings or parser diagnostics to the WebView.
use super::ContentSection;
use anyhow::{anyhow, ensure, Result};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    id: String,
    label: String,
    layout: Option<String>,
    heading: Option<String>,
    folder: Option<String>,
    url: Option<String>,
    // Public menu visibility never hides a folder from the editor.
    #[serde(rename = "menu")]
    _menu: Option<bool>,
    #[serde(default)]
    paths: Vec<super::super::SectionPath>,
}

fn blog() -> Definition {
    Definition {
        id: "blog".into(),
        label: "블로그".into(),
        layout: None,
        heading: None,
        folder: None,
        url: None,
        _menu: None,
        paths: Vec::new(),
    }
}

fn component(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
}

fn reserved(value: &str) -> bool {
    matches!(
        value,
        "home" | "guestbook" | "assets" | "images" | "comments" | "auth"
    )
}

fn valid_folder(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty()
            && part.trim() == part
            && !part.starts_with(['.', '_'])
            && !part.ends_with('.')
            && !part.to_ascii_lowercase().ends_with(".assets")
            && !part
                .chars()
                .any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
    })
}

pub(super) fn read(table: &toml::Table) -> Result<Vec<ContentSection>> {
    let mut input: Vec<Definition> = match table.get("sections") {
        Some(config) => config
            .clone()
            .try_into()
            .map_err(|_| anyhow!("innk sections 배열의 필드와 형식을 확인하세요."))?,
        None => vec![
            blog(),
            Definition {
                id: "projects".into(),
                label: "프로젝트".into(),
                layout: Some("cards".into()),
                ..blog()
            },
        ],
    };
    if !input.iter().any(|s| s.id == "blog") {
        input.insert(0, blog());
    }
    let mut ids = HashSet::new();
    let mut paths = HashSet::new();
    let mut urls = HashSet::new();
    let mut sections = Vec::with_capacity(input.len());
    for s in input {
        let id = s.id;
        ensure!(
            component(&id) && !reserved(&id) && ids.insert(id.clone()),
            "innk sections.id의 형식, 예약어, 중복 여부를 확인하세요."
        );
        let label = s.label.trim().to_string();
        let heading = s.heading.as_deref().unwrap_or(&label).trim();
        ensure!(
            [label.as_str(), heading]
                .iter()
                .all(|value| !value.is_empty() && !value.chars().any(char::is_control)),
            "innk sections의 label과 heading을 확인하세요."
        );
        let main = id == "blog";
        let blog = match s.layout.as_deref() {
            None => main,
            Some("blog") => true,
            Some("cards" | "list") if !main => false,
            _ => return Err(anyhow!("innk sections의 layout을 확인하세요.")),
        };
        let folder = match s.folder {
            None if main => String::new(),
            None => id.clone(),
            Some(value) if value == "." && main => String::new(),
            Some(value) if valid_folder(&value) => value,
            _ => return Err(anyhow!("innk sections.folder의 상대 경로를 확인하세요.")),
        };
        ensure!(
            paths.insert(folder.to_lowercase()),
            "innk sections.folder가 중복됩니다."
        );
        let url = s.url.unwrap_or_else(|| format!("/{id}/"));
        ensure!(
            url.starts_with('/')
                && url.ends_with('/')
                && url.len() >= 3
                && url[1..url.len() - 1].split('/').all(component)
                && !reserved(url[1..].split('/').next().unwrap())
                && urls.insert(url.clone()),
            "innk sections.url의 형식, 예약 경로 또는 중복을 확인하세요."
        );
        let mut subpaths = s.paths;
        subpaths.sort_by_key(|p| std::cmp::Reverse(p.folder.len()));
        let mut names = HashSet::new();
        for path in &subpaths {
            ensure!(
                valid_folder(&path.folder) && names.insert(path.folder.to_lowercase()),
                "innk sections.paths의 폴더를 확인하세요."
            );
            for prefix in std::iter::once(&path.url).chain(path.alias.iter()) {
                ensure!(
                    prefix.starts_with(&url)
                        && prefix.ends_with('/')
                        && prefix[1..prefix.len() - 1].split('/').all(component)
                        && urls.insert(prefix.clone()),
                    "innk sections.paths의 접두사 또는 중복을 확인하세요."
                );
            }
        }
        sections.push(ContentSection {
            paths: subpaths,
            id,
            label,
            folder,
            url,
            blog,
        });
    }
    let main = sections.iter().find(|s| s.id == "blog").unwrap();
    for s in &sections {
        ensure!(
            !s.blog || s.url.starts_with(&main.url),
            "innk sections의 blog 레이아웃 URL을 확인하세요."
        );
        let path = s.folder.to_lowercase();
        ensure!(
            !path
                .match_indices('/')
                .any(|(i, _)| paths.contains(&path[..i])),
            "innk sections.folder 간에 하위 폴더가 겹칩니다."
        );
    }
    Ok(sections)
}
