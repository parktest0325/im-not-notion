//! B161–B163, B168. Use the same innk folder policy for the editor and the SSH helper.
use crate::frontmatter::yaml_header;
use anyhow::{ensure, Result};
use serde::Deserialize;
use std::io::Read;

// B189. Shared with INN's innk profile. No file names come from a request.
pub const FILENAME: &str = "_index.md";

// B191. A leading underscore is special on files, not on directories.
// Callers still validate relative path syntax and reject symlinks.
pub fn content_directory(name: &str) -> bool {
    !name.starts_with('.')
        && !name.eq_ignore_ascii_case(FILENAME)
        && !name.to_ascii_lowercase().ends_with(".assets")
}

pub fn article_name(name: &str) -> bool {
    !name.starts_with(['.', '_']) && name.ends_with(".md")
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Visibility {
    #[default]
    Public,
    Private,
    Draft,
}

// Mirrors innk::posts::folders::Settings. A folder has no article ID or password.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Folder {
    title: Option<String>,
    #[serde(rename = "description")]
    _description: Option<String>,
    #[serde(default)]
    weight: i32,
    #[serde(default)]
    visibility: Visibility,
    #[serde(default)]
    aliases: Vec<String>,
}

fn parse(yaml: &str) -> Result<Folder> {
    let mut folder: Folder = serde_yaml_ng::from_str(yaml)
        .map_err(|_| anyhow::anyhow!("_index.md의 필드와 값을 확인하세요."))?;
    if let Some(title) = &mut folder.title {
        *title = title.trim().to_owned();
        ensure!(
            !title.is_empty() && !title.chars().any(char::is_control),
            "폴더 표시 이름을 확인하세요."
        );
    }
    for path in &folder.aliases {
        ensure!(
            !path.chars().any(char::is_control)
                && path
                    .split('/')
                    .all(|s| !matches!(s.trim(), "" | "." | "..")),
            "이전 카테고리 경로를 확인하세요."
        );
    }
    Ok(folder)
}

pub fn visibility(yaml: &str) -> Result<&'static str> {
    Ok(match parse(yaml)?.visibility {
        Visibility::Public => "public",
        Visibility::Private => "private",
        Visibility::Draft => "draft",
    })
}

/// B168. Mirror innk's sibling sort key. Never hide an editor path just
/// because its settings file is missing, unreadable or needs repair.
pub fn sort<R: Read>(names: &mut [String], mut open: impl FnMut(&str) -> Option<R>) {
    names.sort_by_cached_key(|name| {
        let folder = open(name)
            .and_then(yaml_header)
            .and_then(|yaml| parse(&yaml).ok())
            .unwrap_or_default();
        let label = folder.title.as_deref().unwrap_or(name);
        (
            folder.weight == 0,
            folder.weight,
            label.to_lowercase(),
            name.clone(),
        )
    });
}

#[test]
fn b168_order_reads_one_bounded_header_per_sibling() {
    use std::io::Cursor;
    let mut names = ["blank", "zero", "late", "first", "broken", "missing"].map(String::from);
    let mut calls = 0;
    let large = "x".repeat(300_000);
    sort(&mut names, |name| {
        calls += 1;
        let yaml = match name {
            "first" => "weight: -1\nvisibility: draft",
            "late" => "weight: 2",
            "zero" => "weight: 0\ntitle: A",
            "blank" => "title: C",
            "broken" => "weight: -10\nextra: ignored",
            _ => return None,
        };
        Some(Cursor::new(format!(
            "\u{feff}---\r\n{yaml}\r\n---\r\nweight: -99"
        )))
    });
    assert_eq!(calls, names.len());
    assert_eq!(
        names,
        ["first", "late", "zero", "broken", "blank", "missing"]
    );
    let mut file = Cursor::new(format!("---\nweight: 12\n---\n{large}"));
    assert!(yaml_header(&mut file).is_some());
    assert!(file.position() <= 2048);
    let mut malformed = Cursor::new(format!("---\ntitle: {large}\n---\n"));
    assert!(yaml_header(&mut malformed).is_none());
    assert!(malformed.position() <= 256 * 1024);
}
