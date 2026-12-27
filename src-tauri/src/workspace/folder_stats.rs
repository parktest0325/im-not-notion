//! B192. Count the logical articles of the selected folder on demand only.
use super::{
    store::{join, split},
    Workspace,
};
use anyhow::{ensure, Result};
use inn_agent::{
    frontmatter::Publication,
    inventory::{Inventory, Scan},
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use typeshare::typeshare;

#[typeshare]
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct PostCounts {
    pub public: u32,
    pub private: u32,
    pub draft: u32,
    pub unknown: u32,
}

#[typeshare]
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct FolderCounts {
    pub folders: u32,
    pub posts: PostCounts,
    // Include nested policies, leaving the selected folder's editable
    // policy and its ancestors to the dialog. No I/O when previewing a change.
    pub nested: PostCounts,
}

#[typeshare]
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct FolderStats {
    pub direct: FolderCounts,
    pub total: FolderCounts,
}

fn restrict(parent: Publication, own: Publication) -> Publication {
    use Publication::*;
    match (parent, own) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (Draft, _) | (_, Draft) => Draft,
        (Private, _) | (_, Private) => Private,
        _ => Public,
    }
}

impl PostCounts {
    fn add(&mut self, value: Publication) {
        match value {
            Publication::Public => self.public += 1,
            Publication::Private => self.private += 1,
            Publication::Draft => self.draft += 1,
            Publication::Unknown => self.unknown += 1,
        }
    }
}

impl FolderStats {
    fn count(workspace: &Workspace, directory: &str, inventory: Inventory) -> Self {
        let mut stats = Self::default();
        let mut policies = BTreeMap::new();
        policies.insert(String::new(), Publication::Public);
        // BTreeMap visits a prefix before its children. Only the connected
        // engine decides which entries belong to a section, including index.md.
        for (relative, scope) in inventory.folders {
            let parent = split(&relative).0;
            if workspace
                .engine
                .path(&join(directory, &relative), true)
                .is_err()
            {
                continue;
            }
            let Some(parent_scope) = policies.get(parent) else {
                continue;
            };
            stats.total.folders += 1;
            if parent.is_empty() {
                stats.direct.folders += 1;
            }
            policies.insert(relative, restrict(*parent_scope, scope));
        }
        for (relative, state) in inventory.posts {
            let (parent, name) = split(&relative);
            if workspace.is_folder_index(name)
                || workspace
                    .engine
                    .path(&join(directory, &relative), false)
                    .is_err()
            {
                continue;
            }
            let Some(parent_scope) = policies.get(parent) else {
                continue;
            };
            if parent.is_empty() {
                stats.direct.posts.add(state);
                stats.direct.nested.add(state);
            }
            stats.total.posts.add(state);
            stats.total.nested.add(restrict(*parent_scope, state));
        }
        stats
    }
}

pub struct FolderScan {
    workspace_id: String,
    directory: String,
    scan: Scan,
    accelerated: Option<Inventory>,
}

impl FolderScan {
    pub fn start(workspace: &Workspace, directory: &str) -> Result<Self> {
        ensure!(
            workspace.folder_filename().is_some(),
            "폴더 속성을 지원하지 않는 연결입니다."
        );
        if !directory.is_empty() {
            workspace.engine.path(directory, true)?;
        }
        let folder = |dir: &str| {
            if directory.is_empty() {
                dir.to_owned()
            } else {
                join(dir, directory)
            }
        };
        let root = folder(&workspace.info.content_dir);
        let hidden = workspace
            .info
            .capabilities
            .hidden_dir
            .as_deref()
            .map(|dir| folder(&workspace.full(dir)));
        let innk = workspace.info.capabilities.metadata_visibility;
        let scan = Scan::new(root.clone(), hidden.clone(), innk)?;
        let accelerated = workspace
            .store
            .agent()
            .and_then(|agent| agent.folder_inventory(&root, hidden.as_deref(), innk));
        Ok(Self {
            workspace_id: workspace.info.id.clone(),
            directory: directory.into(),
            scan,
            accelerated,
        })
    }

    // Release the workspace between batches on a slow SFTP link. No open
    // handles survive the batch. Check the session before reusing any paths.
    pub fn advance(&mut self, workspace: &Workspace) -> Result<Option<FolderStats>> {
        ensure!(
            self.workspace_id == workspace.info.id,
            "작업 폴더가 변경되었습니다."
        );
        let start = Instant::now();
        let store = &workspace.store;
        loop {
            let inventory = if let Some(data) = self.accelerated.take() {
                Some(data)
            } else {
                self.scan.step(
                    |path| store.inventory_entries(path),
                    |path| store.header_reader(path),
                )?
            };
            if let Some(data) = inventory {
                return Ok(Some(FolderStats::count(workspace, &self.directory, data)));
            }
            if start.elapsed() >= Duration::from_millis(30) {
                return Ok(None);
            }
        }
    }
}
