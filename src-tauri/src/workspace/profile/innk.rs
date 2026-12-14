//! CMS-06, B43. Keep innk-specific defaults and invariants beside one another.
use super::{assets, read_dir, split, Layout, WorkspaceProfile};
use anyhow::{bail, ensure, Context, Result};
use chrono::NaiveDate;
use phc::PasswordHash;
use serde::Deserialize;
use std::num::NonZeroU32;
use uuid::Uuid;

pub(super) fn matches(table: &toml::Table) -> bool {
    table.contains_key("content_dir") || table.contains_key("post_password_hash")
}

pub(super) fn layout(path: &str, table: &toml::Table) -> Result<Layout> {
    let content = table
        .get("content_dir")
        .and_then(toml::Value::as_str)
        .context("innk 설정에 content_dir이 없습니다.")?;
    let shared = match table.get("post_password_hash") {
        Some(value) => {
            ensure!(
                value.as_str().is_some_and(hash_valid),
                "공통 보호 설정 형식을 확인하세요."
            );
            true
        }
        None => false,
    };
    Ok(Layout {
        profile: WorkspaceProfile::Innk,
        content: read_dir(content)?,
        shared,
        config: Some(path.to_string()),
        site_url: table
            .get("base_url")
            .and_then(toml::Value::as_str)
            .and_then(super::site_url),
        ..Layout::plain()
    })
}

// B48. Keep this in sync with innk's posts::post_path and posts::parse.
pub(super) fn page_path(path: &str) -> String {
    let prefix = if project(path) { "" } else { "blog/" };
    format!(
        "{prefix}{}/",
        crate::workspace::links::encode_path(slug(path))
    )
}

pub(super) fn draft(path: &str, common: &str) -> String {
    let id = if project(path) {
        String::new()
    } else {
        format!("id: {}\n", Uuid::new_v4())
    };
    format!("---\n{id}{common}visibility: draft\n---\n\n")
}

pub(super) fn validate_path(path: &str, folder: bool) -> Result<()> {
    ensure!(
        !path
            .split('/')
            .any(|part| part.starts_with('_') || part.ends_with(".assets")),
        "innk에서 글로 읽지 않는 경로입니다."
    );
    if !folder {
        ensure!(
            !matches!(slug(path), "blog" | "projects" | "guestbook"),
            "예약된 메뉴 주소입니다."
        );
    }
    Ok(())
}

// foo.md and foo/index.md would publish the same URL.
pub(super) fn alternative(path: &str) -> String {
    if path.ends_with("/index.md") {
        format!("{}.md", slug(path))
    } else {
        format!("{}/index.md", slug(path))
    }
}

pub(super) fn validate_move(from: &str, to: &str) -> Result<()> {
    ensure!(
        project(from) == project(to),
        "글과 프로젝트 사이에는 이동할 수 없습니다."
    );
    Ok(())
}

pub(super) fn validate_image(post: &str, name: &str) -> Result<()> {
    let allowed = name.starts_with(&format!("{}/", assets(post)))
        || (split(post).1 == "index.md" && !name.contains('/'));
    ensure!(allowed, "글에 속한 이미지만 열 수 있습니다.");
    Ok(())
}

fn hash_valid(raw: &str) -> bool {
    raw.starts_with("$argon2id$")
        && PasswordHash::new(raw).is_ok_and(|phc| phc.salt.is_some() && phc.hash.is_some())
}

fn project(path: &str) -> bool {
    path.starts_with("projects/")
}

fn slug(path: &str) -> &str {
    path.strip_suffix("/index.md")
        .or_else(|| path.strip_suffix(".md"))
        .unwrap_or(path)
}

// The same YAML fields as innk::posts::Metadata. Preserve the user's original YAML and body.
// Parsing the header separately avoids normalizing comments, quotes or custom Hugo keys.
#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InnkFields {
    #[serde(default, deserialize_with = "non_null")]
    id: Option<Uuid>,
    title: String,
    date: Option<NaiveDate>,
    #[serde(default)]
    visibility: Visibility,
    #[serde(default)]
    protected: bool,
    #[serde(default, deserialize_with = "non_null")]
    password_hash: Option<String>,
    category: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    series: Option<String>,
    series_order: Option<NonZeroU32>,
    description: Option<String>,
    og_image: Option<String>,
}

fn non_null<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    de: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(de).map(Some)
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Visibility {
    #[default]
    Draft,
    Public,
    Private,
}

fn frontmatter(text: &str) -> Result<(&str, usize)> {
    let bom = text.len() - text.trim_start_matches('\u{feff}').len();
    let mut lines = text[bom..].split_inclusive('\n');
    let first = lines.next().context("YAML 머리말을 입력하세요.")?;
    ensure!(first.trim_end() == "---", "YAML 머리말을 ---로 시작하세요.");
    let start = bom + first.len();
    let mut end = start;
    for line in lines {
        if line.trim_end() == "---" {
            return Ok((&text[start..end], start));
        }
        end += line.len();
    }
    bail!("YAML 끝의 ---가 필요합니다.")
}

fn metadata(text: &str) -> Result<InnkFields> {
    let (header, _) = frontmatter(text)?;
    serde_yaml_ng::from_str(header).map_err(|e| {
        let line = e.location().map_or(1, |loc| loc.line() + 1);
        anyhow::anyhow!("innk 머리말 {line}행의 필드 이름이나 값 형식을 확인하세요.")
    })
}

// B53. Report the generated byte range separately from user changes.
pub(super) fn prepare(
    path: &str,
    old: &str,
    text: &mut String,
    shared: bool,
) -> Result<Option<std::ops::Range<usize>>> {
    let fields = metadata(text)?;
    ensure!(!fields.title.trim().is_empty(), "제목을 입력하세요.");
    ensure!(
        fields.series_order.is_none() || fields.series.is_some_and(|s| !s.trim().is_empty()),
        "시리즈 순서를 지정하려면 시리즈 이름을 입력하세요."
    );
    if let Some(hash) = fields.password_hash {
        ensure!(
            hash_valid(&hash),
            "개별 비밀번호에는 innk hash-password로 만든 해시가 필요합니다."
        );
    } else if fields.protected {
        ensure!(
            shared,
            "공통 비밀번호를 먼저 설정하거나 개별 password_hash를 입력하세요."
        );
    }
    if !project(path) {
        ensure!(
            !fields.id.is_some_and(|id| id.is_nil()),
            "빈 UUID는 사용할 수 없습니다."
        );
        if let Ok(original) = metadata(old) {
            ensure!(
                original.id == fields.id,
                "기존 글의 ID를 변경할 수 없습니다."
            );
        }
        if fields.id.is_none() {
            let (_, start) = frontmatter(text)?;
            let newline = if text[..start].ends_with("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            let line = format!("id: {}{newline}", Uuid::new_v4());
            text.insert_str(start, &line);
            metadata(text)?;
            return Ok(Some(start..start + line.len()));
        }
    }
    Ok(None)
}
