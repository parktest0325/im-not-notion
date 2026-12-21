//! B156. Read only the public navigation part of the site's existing config.toml.
//! Do not forward TOML, template options, or parser diagnostics to the WebView.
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
}

fn blog() -> Definition {
    Definition {
        id: "blog".into(),
        label: "블로그".into(),
        layout: None,
        heading: None,
    }
}

pub(super) fn read(table: &toml::Table) -> Result<Vec<ContentSection>> {
    let Some(config) = table.get("sections") else {
        return Ok(vec![
            ContentSection {
                id: "blog".into(),
                label: "블로그".into(),
                folder: String::new(),
            },
            ContentSection {
                id: "projects".into(),
                label: "프로젝트".into(),
                folder: "projects".into(),
            },
        ]);
    };
    let mut sections: Vec<Definition> = config
        .clone()
        .try_into()
        .map_err(|_| anyhow!("innk sections 배열의 필드와 형식을 확인하세요."))?;
    if !sections.iter().any(|s| s.id == "blog") {
        sections.insert(0, blog());
    }
    let mut ids = HashSet::new();
    sections
        .into_iter()
        .map(|s| {
            let id = s.id;
            ensure!(
                id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                    && id.bytes().all(|c| c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || c == b'-'
                        || c == b'_')
                    && !matches!(
                        id.as_str(),
                        "home" | "guestbook" | "assets" | "images" | "comments" | "auth"
                    )
                    && ids.insert(id.clone()),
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
            let blog = id == "blog";
            ensure!(
                matches!(
                    (blog, s.layout.as_deref()),
                    (_, None) | (true, Some("blog")) | (false, Some("cards" | "list"))
                ),
                "innk sections의 layout을 확인하세요."
            );
            let folder = if blog { String::new() } else { id.clone() };
            Ok(ContentSection { id, label, folder })
        })
        .collect()
}
