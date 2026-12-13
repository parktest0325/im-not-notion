//! B46, CMS-13. Search only documents reachable through this workspace's content tree.
use super::Workspace;
use anyhow::Result;
use serde::Serialize;
use serde_json::Value;
use typeshare::typeshare;

#[typeshare]
#[derive(Serialize, Debug)]
pub struct WorkspaceMatch {
    pub file_path: String,
    pub line_num: u32,
    pub line_text: String,
    pub is_hidden: bool,
}

// Only the first front matter block contributes tags. A body example containing "tags:" does not.
fn front_tags(text: &str) -> Vec<String> {
    let text = text.trim_start_matches('\u{feff}');
    let value = if text.starts_with('{') {
        serde_json::Deserializer::from_str(text)
            .into_iter::<Value>()
            .next()
            .and_then(Result::ok)
    } else {
        let mut lines = text.lines();
        let Some(marker @ ("---" | "+++")) = lines.next().map(str::trim_end) else {
            return vec![];
        };
        let mut header = String::new();
        loop {
            match lines.next() {
                Some(line) if line.trim_end() == marker => break,
                Some(line) => {
                    header.push_str(line);
                    header.push('\n');
                }
                None => return vec![],
            }
        }
        if marker == "---" {
            serde_yaml_ng::from_str::<Value>(&header).ok()
        } else {
            toml::from_str::<Value>(&header).ok()
        }
    };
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

impl Workspace {
    pub fn search(&self, query: &str, tags: &[String], all: bool) -> Result<Vec<WorkspaceMatch>> {
        let query = query.trim().to_lowercase();
        let tags: Vec<_> = tags
            .iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let mut results = Vec::new();
        if query.is_empty() && tags.is_empty() {
            return Ok(results);
        }
        let mut pending = vec![String::new()];
        while let Some(dir) = pending.pop() {
            for entry in self.list(&dir)? {
                if entry.directory {
                    pending.push(entry.path);
                    continue;
                }
                let Some(text) = self.store.existing_text(&self.full(&entry.path))? else {
                    // A post can disappear between listing its folder and reading it.
                    continue;
                };
                let hidden_path = self
                    .hidden_dir
                    .as_deref()
                    .and_then(|dir| entry.path.strip_prefix(dir)?.strip_prefix('/'));
                let is_hidden = hidden_path.is_some();
                let file_path = hidden_path.unwrap_or(&entry.path);
                if !tags.is_empty() {
                    let fields = front_tags(&text);
                    let matches = |tag: &String| fields.iter().any(|field| field.contains(tag));
                    if !(if all {
                        tags.iter().all(matches)
                    } else {
                        tags.iter().any(matches)
                    }) {
                        continue;
                    }
                }
                if query.is_empty() {
                    // Tag-only queries feed the tree filter and don't need any document text.
                    results.push(WorkspaceMatch {
                        file_path: file_path.to_string(),
                        is_hidden,
                        line_num: 1,
                        line_text: String::new(),
                    });
                    continue;
                }
                for (index, line) in text.lines().enumerate() {
                    if line.to_lowercase().contains(&query) {
                        results.push(WorkspaceMatch {
                            file_path: file_path.to_string(),
                            is_hidden,
                            line_num: u32::try_from(index + 1)?,
                            line_text: line.trim().to_string(),
                        });
                    }
                }
            }
        }
        Ok(results)
    }
}
