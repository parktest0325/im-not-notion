//! B46, B53. Local and agent search share literal matching and front matter parsing.
use super::Workspace;
use anyhow::Result;
use inn_agent::search::Filter;
use serde::Serialize;
use typeshare::typeshare;

#[typeshare]
#[derive(Serialize, Debug)]
pub struct WorkspaceMatch {
    pub file_path: String,
    pub line_num: u32,
    pub line_text: String,
    pub is_hidden: bool,
    pub is_protected: bool,
}

impl Workspace {
    pub fn search(&self, query: &str, tags: &[String], all: bool) -> Result<Vec<WorkspaceMatch>> {
        let filter = Filter::new(query, tags, all);
        if filter.empty() {
            return Ok(Vec::new());
        }
        let hits = if let Some(agent) = self.store.agent() {
            agent.search(
                &self.info.content_dir,
                query,
                tags,
                all,
                self.engine.skip_ignored_paths(),
            )?
        } else {
            let mut hits = Vec::new();
            let mut pending = vec![String::new()];
            while let Some(dir) = pending.pop() {
                for entry in self.list(&dir)? {
                    if entry.directory {
                        pending.push(entry.path);
                    } else if let Some(text) = self.store.existing_text(&self.full(&entry.path))? {
                        // A post may disappear between listing the folder and reading it.
                        filter.collect(&entry.path, &text, &mut hits)?;
                    }
                }
            }
            hits
        };
        // B79. Only old agent replies omit the lock flag. Read each matching header at most once.
        let mut legacy = std::collections::HashMap::new();
        let mut results = Vec::with_capacity(hits.len());
        for hit in hits {
            if self.engine.path(&hit.path, false).is_err() {
                continue;
            }
            let hidden_path = self
                .info
                .capabilities
                .hidden_dir
                .as_deref()
                .and_then(|dir| hit.path.strip_prefix(dir)?.strip_prefix('/'));
            let is_protected = self.info.capabilities.metadata_visibility
                && hit.protected.unwrap_or_else(|| {
                    *legacy.entry(hit.path.clone()).or_insert_with(|| {
                        self.store
                            .post_state(&self.full(&hit.path))
                            .is_ok_and(|s| s.protected)
                    })
                });
            results.push(WorkspaceMatch {
                is_hidden: hidden_path.is_some()
                    || (self.info.capabilities.metadata_visibility && hit.private),
                is_protected,
                file_path: hidden_path.unwrap_or(&hit.path).to_owned(),
                line_num: hit.line,
                line_text: hit.text,
            });
        }
        Ok(results)
    }
}
