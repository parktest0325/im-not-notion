//! CMS-06, B43. Keep innk-specific defaults and invariants beside one another.
mod sections;
use super::{
    assets, read_dir, split, yaml_title_date, BlogEngine, ContentSection, FolderField, FolderSpec,
    Layout, PostField, WorkspaceCapabilities, WorkspaceProfile,
};
use anyhow::{bail, ensure, Context, Result};
use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher},
    Argon2,
};
use chrono::NaiveDate;
use serde::Deserialize;
use std::num::NonZeroU32;
use uuid::Uuid;

pub(super) fn matches(table: &toml::Table) -> bool {
    table.contains_key("content_dir") || table.contains_key("post_password_hash")
}

// B161. Read the theme contract once per connection, never once per post.
// Sites with no theme metadata keep their editable legacy category field.
fn folder_navigation(store: &super::Store, config: &toml::Table) -> bool {
    let Some(name) = config.get("theme").and_then(toml::Value::as_str) else {
        return false;
    };
    if name.contains('/') || super::validate(name).is_err() {
        return false;
    }
    let Ok(Some(raw)) = store.existing_text(&format!("themes/{name}/theme.toml")) else {
        return false;
    };
    toml::from_str::<toml::Table>(raw.trim_start_matches('\u{feff}')).is_ok_and(|settings| {
        settings
            .get("folder_navigation")
            .and_then(toml::Value::as_bool)
            == Some(true)
    })
}

pub(super) fn layout(store: &super::Store, path: &str, table: &toml::Table) -> Result<Layout> {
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
        engine: Box::new(InnkEngine {
            sections: sections::read(table)?,
            folder_navigation: folder_navigation(store, table),
        }),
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

// B54. File, project and publication conventions belong to the engine.
struct InnkEngine {
    sections: Vec<ContentSection>,
    folder_navigation: bool,
}

impl InnkEngine {
    fn is_root(&self, path: &str) -> bool {
        !path.is_empty()
            && self.sections.iter().any(|s| {
                s.folder == path
                    || s.folder
                        .strip_prefix(path)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
    }

    fn section(&self, path: &str) -> Option<&ContentSection> {
        self.sections
            .iter()
            .find(|s| !s.folder.is_empty() && s.relative(path).is_some())
            .or_else(|| self.sections.iter().find(|s| s.folder.is_empty()))
    }

    // B187. Resolve index.md relative to its configured root. Check for a
    // reserved list URL or a more specific mount before creating a document.
    fn route(&self, path: &str) -> Option<(&ContentSection, String)> {
        let section = self.section(path)?;
        let member = section.relative(path)?;
        if section.id != "blog" && member == "index.md" {
            return None;
        }
        let local = slug(member);
        if local.is_empty()
            || (section.folder.is_empty()
                && (local == "guestbook"
                    || self
                        .sections
                        .iter()
                        .any(|s| s.url.trim_matches('/') == local)))
        {
            return None;
        }
        let (url, alias) = section.addresses(local);
        for prefix in std::iter::once(&url).chain(alias.iter()) {
            if !section.matches_url(&self.sections, prefix, local) {
                return None;
            }
        }
        Some((section, url))
    }
}

impl BlogEngine for InnkEngine {
    fn profile(&self) -> WorkspaceProfile {
        WorkspaceProfile::Innk
    }

    fn capabilities(&self) -> WorkspaceCapabilities {
        WorkspaceCapabilities {
            content_sections: Some(self.sections.clone()),
            image_syntax: super::ImageSyntax::Attributes,
            plugins: true,
            metadata_visibility: true,
            folder: Some(FolderSpec {
                filename: inn_agent::folder::FILENAME.into(),
                page: false,
            }),
            folder_navigation: self.folder_navigation,
            server_restart: true,
            visitor_stats: true,
            community: true,
            notifications: true,
            ..WorkspaceCapabilities::default()
        }
    }

    fn folder_fields(&self, path: &str) -> Vec<FolderField> {
        use FolderField::*;
        if self.section(path).is_some_and(|s| s.blog) {
            vec![Title, Weight, Description, Visibility]
        } else {
            vec![Visibility]
        }
    }

    // B161, B162, B168. Validate the full policy even when only its visibility is needed.
    fn folder_visibility(&self, text: &str) -> Result<&'static str> {
        let (yaml, _) = frontmatter(text)?;
        inn_agent::folder::visibility(yaml)
    }

    fn fields(&self, path: &str) -> Vec<PostField> {
        use PostField::*;
        let mut fields = vec![Title, Date, Visibility, Protected, Tags, Description];
        if self.section(path).is_some_and(|s| s.blog) {
            if !self.folder_navigation {
                fields.push(Category);
            }
            fields.extend([Series, SeriesOrder]);
        }
        fields.extend([CoverImage, Pinned, Id]);
        fields
    }

    fn skip_ignored_paths(&self) -> bool {
        true
    }

    // B168. Registered section roots and their contents have their own ordering.
    fn folder_order(&self, path: &str) -> super::FolderOrder {
        if self.folder_navigation
            && !self.is_root(path)
            && self.section(path).is_some_and(|s| s.blog)
        {
            super::FolderOrder::Menu
        } else {
            super::FolderOrder::Name
        }
    }

    // B48. Keep this in sync with innk's posts::post_path and posts::parse.
    fn page_path(&self, path: &str, _text: &str) -> Option<String> {
        let (_, url) = self.route(path)?;
        Some(crate::workspace::links::encode_path(&url[1..]))
    }

    fn draft(&self, _path: &str, title: &str) -> Result<String> {
        let common = yaml_title_date(title)?;
        // B94. Projects and articles have stable attachment identities.
        let id = format!("id: {}\n", Uuid::new_v4());
        Ok(format!("---\n{id}{common}visibility: draft\n---\n\n"))
    }

    fn article_name(&self, name: &str) -> bool {
        inn_agent::folder::article_name(name)
    }

    fn validate_path(&self, path: &str, folder: bool) -> Result<()> {
        // B191. Parent paths can begin with '_'. Only the article name
        // is checked as a file. Folder settings have their own read/write path.
        let (parents, file) = if folder { (path, "") } else { split(path) };
        ensure!(
            (parents.is_empty() || parents.split('/').all(inn_agent::folder::content_directory))
                && (folder || self.article_name(file)),
            "innk에서 글로 읽지 않는 경로입니다."
        );
        if folder {
            ensure!(
                self.is_root(path) || self.section(path).is_some(),
                "innk sections.folder에 속하지 않는 폴더입니다."
            );
        } else {
            ensure!(
                self.route(path).is_some(),
                "예약된 메뉴 주소이거나 innk sections.folder에 속하지 않는 글입니다."
            );
        }
        Ok(())
    }

    // B187. Cover index bundles and other stores sharing the same prefix.
    fn alternatives(&self, path: &str) -> Vec<String> {
        let Some((_, url)) = self.route(path) else {
            return vec![];
        };
        ContentSection::candidates(&self.sections, &url)
            .into_iter()
            .filter_map(|(candidate, _)| {
                (candidate != path
                    && self
                        .route(&candidate)
                        .is_some_and(|(_, other)| other == url))
                .then_some(candidate)
            })
            .collect()
    }

    fn validate_directory_change(&self, path: &str) -> Result<()> {
        ensure!(
            !self.is_root(path),
            "콘텐츠 영역의 최상위 폴더는 변경할 수 없습니다."
        );
        Ok(())
    }

    fn validate_move(&self, from: &str, to: &str) -> Result<()> {
        ensure!(
            self.section(from) == self.section(to),
            "같은 콘텐츠 영역 안에서만 이동할 수 있습니다."
        );
        Ok(())
    }

    fn validate_image(&self, post: &str, name: &str) -> Result<()> {
        let allowed = name.starts_with(&format!("{}/", assets(post)))
            || (split(post).1 == "index.md" && !name.contains('/'));
        ensure!(allowed, "글에 속한 이미지만 열 수 있습니다.");
        Ok(())
    }

    // B79. Same Argon2id format as innk hash-password. Only the PHC string goes to storage.
    fn hash_post_password(&self, password: &str) -> Result<String> {
        ensure!(!password.is_empty(), "비밀번호를 입력하세요.");
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|_| anyhow::anyhow!("글 비밀번호를 처리하지 못했습니다."))
    }

    // B53. Report the generated byte range separately from user changes.
    fn prepare_save(
        &self,
        _path: &str,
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
                "개인 비밀번호에는 innk hash-password로 만든 해시가 필요합니다."
            );
        } else if fields.protected {
            ensure!(
                shared,
                "공용 비밀번호를 먼저 설정하거나 개인 password_hash를 입력하세요."
            );
        }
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
        Ok(None)
    }
}

fn hash_valid(raw: &str) -> bool {
    raw.starts_with("$argon2id$")
        && PasswordHash::new(raw).is_ok_and(|phc| phc.salt.is_some() && phc.hash.is_some())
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
    // B165, B166. Keep the post file authoritative for every innk section.
    cover_image: Option<String>,
    #[serde(default)]
    pinned: bool,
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
