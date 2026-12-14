//! B46, B53. Local and agent search share literal matching and front matter parsing.
use super::{Workspace, WorkspaceProfile};
use anyhow::{bail, Result};
use inn_agent::{search::Filter, Reply, Request};
use serde::Serialize;
use typeshare::typeshare;

#[typeshare]
#[derive(Serialize, Debug)]
pub struct WorkspaceMatch {
    pub file_path: String,
    pub line_num: u32,
    pub line_text: String,
    pub is_hidden: bool,
}

impl Workspace {
    pub fn search(&self, query: &str, tags: &[String], all: bool) -> Result<Vec<WorkspaceMatch>> {
        let filter = Filter::new(query, tags, all);
        if filter.empty() {
            return Ok(Vec::new());
        }
        let hits = if let Some(agent) = &self.store.agent {
            let reply = agent.request(Request::Search {
                directory: self.info.content_dir.clone(),
                query: query.into(),
                tags: tags.to_vec(),
                all,
                innk: self.info.profile == WorkspaceProfile::Innk,
            })?;
            let Reply::Matches { matches } = reply else {
                bail!("inn-agent 검색 응답이 올바르지 않습니다.");
            };
            matches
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
        let mut results = Vec::with_capacity(hits.len());
        for hit in hits {
            if self.info.profile.path(&hit.path, false).is_err() {
                continue;
            }
            let hidden_path = self
                .hidden_dir
                .as_deref()
                .and_then(|dir| hit.path.strip_prefix(dir)?.strip_prefix('/'));
            results.push(WorkspaceMatch {
                is_hidden: hidden_path.is_some(),
                file_path: hidden_path.unwrap_or(&hit.path).to_owned(),
                line_num: hit.line,
                line_text: hit.text,
            });
        }
        Ok(results)
    }
}
