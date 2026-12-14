//! B54. A plain Markdown folder has no site metadata or public URL.
use super::{BlogEngine, WorkspaceProfile};
use anyhow::Result;

pub(super) struct MarkdownEngine;

impl BlogEngine for MarkdownEngine {
    fn profile(&self) -> WorkspaceProfile {
        WorkspaceProfile::Markdown
    }

    fn draft(&self, _path: &str, title: &str) -> Result<String> {
        Ok(format!("# {title}\n\n"))
    }
}
