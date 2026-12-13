//! CMS-02 through CMS-08. One workspace owns one selected directory and one transport.
mod assets;
mod entries;
pub mod links;
mod move_post;
mod profile;
mod search;
mod store;

use anyhow::{ensure, Result};
use profile::{ImageLayout, Layout};
use serde::Serialize;
use sha2::{Digest, Sha256};
use store::{join, Kind};
use typeshare::typeshare;
use uuid::Uuid;

pub use profile::{hugo_image_dir, WorkspaceProfile};
pub use search::WorkspaceMatch;
pub use store::Store;

#[derive(Debug)]
pub struct Conflict;
impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "다른 곳에서 파일이 변경되었습니다. 편집본을 유지했습니다."
        )
    }
}
impl std::error::Error for Conflict {}

#[typeshare]
#[derive(Clone, Serialize, Debug)]
pub struct WorkspaceInfo {
    pub id: String,
    pub server_id: Option<String>,
    pub hugo_tools: bool,
    pub remote: bool,
    pub profile: WorkspaceProfile,
    pub content_dir: String,
    pub config_file: Option<String>,
    pub shared_password: bool,
}

#[typeshare]
#[derive(Serialize, Debug)]
pub struct WorkspaceEntry {
    pub name: String,
    pub path: String,
    pub directory: bool,
}

#[typeshare]
#[derive(Serialize, Debug)]
pub struct WorkspaceDocument {
    pub path: String,
    pub text: String,
    pub revision: String,
}

impl WorkspaceDocument {
    fn new(path: &str, text: String) -> Self {
        let revision = format!("{:x}", Sha256::digest(text.as_bytes()));
        Self {
            path: path.into(),
            text,
            revision,
        }
    }
}

pub struct Workspace {
    pub info: WorkspaceInfo,
    store: Store,
    images: ImageLayout,
    hidden_dir: Option<String>,
}

impl Workspace {
    pub fn discover(store: Store, config: Option<&str>) -> Result<Self> {
        let layout = Layout::resolve(&store, None, config)?;
        Self::from_layout(store, layout)
    }

    pub fn open(store: Store, profile: WorkspaceProfile, config: Option<&str>) -> Result<Self> {
        let layout = Layout::resolve(&store, Some(profile), config)?;
        Self::from_layout(store, layout)
    }

    pub fn configured_hugo(store: Store, hidden: &str, images: &str) -> Result<Self> {
        Self::from_layout(store, Layout::configured_hugo(hidden, images)?)
    }

    fn from_layout(store: Store, layout: Layout) -> Result<Self> {
        layout.check(&store)?;
        Ok(Self {
            info: WorkspaceInfo {
                id: Uuid::new_v4().to_string(),
                server_id: None,
                remote: store.is_remote(),
                hugo_tools: matches!(layout.images, ImageLayout::HugoSections(_)),
                profile: layout.profile,
                content_dir: layout.content,
                shared_password: layout.shared,
                config_file: layout.config,
            },
            store,
            images: layout.images,
            hidden_dir: layout.hidden_dir,
        })
    }

    fn full(&self, path: &str) -> String {
        join(&self.info.content_dir, path)
    }

    fn source(&self, path: &str) -> Result<String> {
        self.info.profile.path(path, false)?;
        let visible = self.full(path);
        if let Some(hidden) = &self.hidden_dir {
            let other = self.full(&join(hidden, path));
            if self.store.kind(&other)? == Some(Kind::File) {
                self.store.vacant(&visible)?;
                return Ok(other);
            }
        }
        Ok(visible)
    }

    pub fn list(&self, directory: &str) -> Result<Vec<WorkspaceEntry>> {
        let folder = if directory.is_empty() {
            self.info.content_dir.clone()
        } else {
            self.info.profile.path(directory, true)?;
            self.full(directory)
        };
        let mut entries = vec![];
        for (name, kind) in self.store.list(&folder)? {
            let path = join(directory, &name);
            let directory = kind == Kind::Directory;
            if directory
                && matches!(self.images, ImageLayout::Adjacent)
                && name.ends_with(".assets")
            {
                continue;
            }
            if self.info.profile.path(&path, directory).is_ok() {
                entries.push(WorkspaceEntry {
                    name,
                    path,
                    directory,
                });
            }
        }
        entries.sort_by_cached_key(|entry| (!entry.directory, entry.name.to_lowercase()));
        Ok(entries)
    }

    pub fn read(&self, path: &str) -> Result<WorkspaceDocument> {
        Ok(WorkspaceDocument::new(
            path,
            self.store.read(&self.source(path)?)?,
        ))
    }

    fn check_revision(&self, path: &str, revision: &str) -> Result<(String, WorkspaceDocument)> {
        let source = self.source(path)?;
        let text = self.store.existing_text(&source)?.ok_or(Conflict)?;
        let current = WorkspaceDocument::new(path, text);
        ensure!(current.revision == revision, Conflict);
        Ok((source, current))
    }

    fn check_new_path(&self, path: &str) -> Result<()> {
        self.info.profile.path(path, false)?;
        self.store.vacant(&self.full(path))?;
        if let Some(hidden) = &self.hidden_dir {
            self.store.vacant(&self.full(&join(hidden, path)))?;
        }
        if let Some(other) = self.info.profile.alternative(path) {
            self.store.vacant(&self.full(&other))?;
        }
        Ok(())
    }

    pub fn create(&self, path: &str, title: &str) -> Result<WorkspaceDocument> {
        self.check_new_path(path)?;
        let text = self.info.profile.draft(path, title)?;
        self.store.write(&self.full(path), text.as_bytes(), None)?;
        Ok(WorkspaceDocument::new(path, text))
    }

    pub fn save(&self, path: &str, revision: &str, text: String) -> Result<WorkspaceDocument> {
        let (source, current) = self.check_revision(path, revision)?;
        let text =
            self.info
                .profile
                .prepare_save(path, &current.text, text, self.info.shared_password)?;
        if current.text != text {
            self.store
                .write(&source, text.as_bytes(), Some(&current.text))?;
        }
        Ok(WorkspaceDocument::new(path, text))
    }
}
