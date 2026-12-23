//! B161, B162. The directory owns _index.md. Do not treat it as a post.
use super::{
    profile::folder_visibility,
    store::{join, Kind},
    Conflict, Workspace, WorkspaceEntry,
};
use anyhow::{ensure, Context, Result};
use inn_agent::revision;
use serde::Serialize;
use std::collections::HashMap;
use typeshare::typeshare;

const INDEX: &str = "_index.md";

#[typeshare]
#[derive(Debug, Serialize)]
pub struct FolderDocument {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub revision: String,
    pub inherited: String,
}

impl Workspace {
    // B168. Only the direct children of the directory being shown are needed.
    pub(super) fn menu_folders(&self, entries: &[WorkspaceEntry]) -> Vec<String> {
        let mut names: Vec<_> = entries
            .iter()
            .filter(|e| e.directory && self.engine.menu_folder(&e.path))
            .map(|e| e.name.clone())
            .collect();
        if names.len() < 2 {
            names.clear();
        }
        names
    }

    pub(super) fn order_menu_folders(
        &self,
        directory: &str,
        entries: &mut [WorkspaceEntry],
        mut names: Vec<String>,
        remote: Option<Vec<String>>,
    ) {
        if names.is_empty() {
            return;
        }
        // An accelerator may only permute existing names. Never take paths from
        // it for FS operations or let it insert, rename or drop a tree node.
        let positions = |order: Vec<String>| {
            order
                .into_iter()
                .enumerate()
                .map(|(i, n)| (n, i))
                .collect::<HashMap<_, _>>()
        };
        let ranks = remote
            .filter(|order| order.len() == names.len())
            .map(positions)
            .filter(|ranks| names.iter().all(|name| ranks.contains_key(name)))
            .unwrap_or_else(|| {
                inn_agent::folder::sort(&mut names, |name| {
                    let index = join(&join(directory, name), INDEX);
                    self.store.header_reader(&self.full(&index)).ok()
                });
                positions(names)
            });
        // The stable sort preserves file order. Section roots are grouped by the UI.
        entries.sort_by_key(|e| ranks.get(&e.name).copied().unwrap_or(usize::MAX));
    }

    pub(super) fn is_folder_index(&self, name: &str) -> bool {
        self.info.capabilities.folder_settings && name == INDEX
    }

    pub fn folder(&self, directory: &str) -> Result<FolderDocument> {
        ensure!(
            self.info.capabilities.folder_settings,
            "폴더 설정을 지원하지 않는 연결입니다."
        );
        self.engine.path(directory, true)?;
        ensure!(
            self.store.kind(&self.full(directory))? == Some(Kind::Directory)
                && !self.bundle_images(directory, false)?,
            "글 폴더를 선택하세요."
        );
        // Only the dialog needs the inherited policies of every ancestor.
        let mut inherited = "public";
        for parent in
            std::iter::once("").chain(directory.match_indices('/').map(|(i, _)| &directory[..i]))
        {
            let index = self.full(&join(parent, INDEX));
            if let Some(text) = self.store.existing_text(&index)? {
                let policy = folder_visibility(&text)
                    .with_context(|| format!("상위 설정을 확인하세요. {index}"))?;
                if policy != "public" {
                    inherited = policy;
                }
                if policy == "draft" {
                    break;
                }
            }
        }
        let path = self.full(&join(directory, INDEX));
        let text = self.store.existing_text(&path)?;
        if let Some(value) = text.as_ref() {
            folder_visibility(value)?;
        }
        // Changing a parent's effective visibility while the dialog is open
        // changes the save precondition even if this file stayed identical.
        let version = revision(&format!(
            "{path}\0{inherited}\0{}",
            text.as_deref().unwrap_or_default()
        ));
        Ok(FolderDocument {
            text,
            revision: version,
            inherited: inherited.into(),
        })
    }

    pub fn save_folder(&self, directory: &str, expected: &str, text: &str) -> Result<()> {
        folder_visibility(text)?;
        let previous = self.folder(directory)?;
        ensure!(expected == previous.revision, Conflict);
        let path = self.full(&join(directory, INDEX));
        if previous.text.as_deref() != Some(text) {
            self.store
                .write_folder(&path, text.as_bytes(), previous.text.as_deref())?;
        }
        Ok(())
    }
}
