//! B46, B53. File matching stays identical in the editor and on the blog server.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize)]
pub struct Hit {
    pub path: String,
    pub line: u32,
    pub text: String,
    // B69. Optional for earlier agents and for ordinary files.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    // B79. Missing on an older agent, ignored by an older client.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected: Option<bool>,
}

pub struct Filter {
    query: String,
    tags: Vec<String>,
    all: bool,
}

fn front_tags(text: &str) -> Vec<String> {
    let value = crate::frontmatter::parse(text);
    let Some(tags) = value.as_ref().and_then(|v| v.get("tags")) else {
        return vec![];
    };
    let values = match tags {
        Value::Array(values) => values.as_slice(),
        tag => std::slice::from_ref(tag),
    };
    values
        .iter()
        .filter_map(|tag| tag.as_str())
        .map(|s| s.trim().to_lowercase())
        .collect()
}

impl Filter {
    pub fn new(query: &str, tags: &[String], all: bool) -> Self {
        Self {
            query: query.trim().to_lowercase(),
            tags: tags
                .iter()
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
            all,
        }
    }

    pub fn empty(&self) -> bool {
        self.query.is_empty() && self.tags.is_empty()
    }

    pub fn collect(&self, path: &str, text: &str, hits: &mut Vec<Hit>) -> Result<()> {
        if !self.tags.is_empty() {
            let fields = front_tags(text);
            let matches = |tag: &String| fields.iter().any(|field| field.contains(tag));
            if !(if self.all {
                self.tags.iter().all(matches)
            } else {
                self.tags.iter().any(matches)
            }) {
                return Ok(());
            }
        }
        let publication = std::cell::OnceCell::new();
        let state = || publication.get_or_init(|| crate::frontmatter::post_state(text.as_bytes()));
        if self.query.is_empty() {
            if !self.tags.is_empty() {
                hits.push(Hit {
                    path: path.into(),
                    private: state().visibility == crate::frontmatter::Publication::Private,
                    protected: Some(state().protected),
                    line: 1,
                    text: String::new(),
                });
            }
            return Ok(());
        }
        for (index, line) in text.lines().enumerate() {
            if line.to_lowercase().contains(&self.query) {
                hits.push(Hit {
                    path: path.into(),
                    private: state().visibility == crate::frontmatter::Publication::Private,
                    protected: Some(state().protected),
                    line: u32::try_from(index + 1)?,
                    text: line.trim().into(),
                });
            }
        }
        Ok(())
    }
}
