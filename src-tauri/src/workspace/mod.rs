//! CMS-02 through CMS-08. One workspace owns one selected directory and one transport.
mod agent;
mod assets;
mod cache;
mod entries;
pub mod links;
mod move_post;
mod profile;
mod search;
mod store;

use anyhow::{ensure, Result};
use inn_agent::{frontmatter, revision, Edit};
use profile::{ImageLayout, Layout};
use serde::Serialize;
use std::sync::Mutex;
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
    pub agent: bool,
    pub profile: WorkspaceProfile,
    pub content_dir: String,
    pub config_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_url: Option<String>,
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
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
}

pub struct Workspace {
    pub info: WorkspaceInfo,
    store: Store,
    images: ImageLayout,
    hidden_dir: Option<String>,
    cache: Mutex<cache::Cache>,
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
                agent: store.agent.is_some(),
                hugo_tools: matches!(layout.images, ImageLayout::HugoSections(_)),
                profile: layout.profile,
                content_dir: layout.content,
                shared_password: layout.shared,
                config_file: layout.config,
                site_url: layout.site_url,
            },
            store,
            images: layout.images,
            hidden_dir: layout.hidden_dir,
            cache: Mutex::default(),
        })
    }

    // B48. A portable port or registered Hugo connection overrides the site's TOML.
    pub fn set_site_url(&mut self, raw: &str) {
        self.info.site_url = profile::site_url(raw);
    }

    // B48. Resolve the page from the exact source we read, including hidden Hugo posts.
    fn document(&self, path: &str, source: &str, text: String) -> WorkspaceDocument {
        let digest = revision(&text);
        self.cache().remember(source, &digest, &text);
        self.describe(path, source, text, digest)
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, cache::Cache> {
        self.cache.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn describe(
        &self,
        path: &str,
        source: &str,
        text: String,
        revision: String,
    ) -> WorkspaceDocument {
        let published = source
            .strip_prefix(&self.info.content_dir)
            .unwrap_or(source)
            .trim_start_matches('/');
        WorkspaceDocument {
            path: path.into(),
            hidden: published != path,
            page_url: self
                .info
                .profile
                .page_url(self.info.site_url.as_deref(), published, &text),
            revision,
            text,
        }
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
        let source = self.source(path)?;
        // B53. An explicit reload fetches the full file only on a miss or a new hash.
        if let Some(agent) = &self.store.agent {
            let cached = self.cache().get(&source);
            if let Some(snapshot) = cached {
                if agent.hash(&source)? == snapshot.revision {
                    return Ok(self.describe(
                        path,
                        &source,
                        snapshot.text.to_string(),
                        snapshot.revision,
                    ));
                }
            }
        }
        Ok(self.document(path, &source, self.store.read(&source)?))
    }

    fn check_revision(&self, path: &str, expected: &str) -> Result<(String, String)> {
        let source = self.source(path)?;
        if let Some(agent) = &self.store.agent {
            let cached = self.cache().get(&source);
            if let Some(snapshot) = cached.filter(|s| s.revision == expected) {
                ensure!(agent.hash(&source)? == expected, Conflict);
                return Ok((source, snapshot.text.to_string()));
            }
        }
        let text = self.store.existing_text(&source)?.ok_or(Conflict)?;
        // A write precondition does not need to parse Hugo front matter or resolve a URL.
        ensure!(revision(&text) == expected, Conflict);
        Ok((source, text))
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
        let source = self.full(path);
        self.store.write(&source, text.as_bytes(), None)?;
        Ok(self.document(path, &source, text))
    }

    pub fn save(&self, path: &str, revision: &str, text: String) -> Result<WorkspaceDocument> {
        self.save_update(path, revision, |base| {
            Ok((inn_agent::difference(base, &text)?, text))
        })
        .map(|(doc, _)| doc)
    }

    // B53. The second result identifies the submitted snapshot, before any
    // generated IDs or Hugo image rewrites. The webview already holds that text.
    pub fn save_edits(
        &self,
        path: &str,
        expected: &str,
        edits: Vec<Edit>,
    ) -> Result<(WorkspaceDocument, String)> {
        self.save_update(path, expected, |base| {
            let text = inn_agent::apply(base, &edits)?;
            Ok((edits, text))
        })
    }

    fn ensure_unchanged(&self, source: &str, expected: &str, current: &str) -> Result<()> {
        if let Some(agent) = &self.store.agent {
            ensure!(agent.hash(source)? == expected, Conflict);
        } else {
            ensure!(
                self.store.existing_text(source)?.as_deref() == Some(current),
                Conflict
            );
        }
        Ok(())
    }

    fn save_update(
        &self,
        path: &str,
        expected: &str,
        update: impl FnOnce(&str) -> Result<(Vec<Edit>, String)>,
    ) -> Result<(WorkspaceDocument, String)> {
        let source = self.source(path)?;
        let cached = self.cache().get(&source);
        let current = match cached {
            Some(s) => {
                ensure!(s.revision == expected, Conflict);
                s.text
            }
            None => {
                let text = self.store.existing_text(&source)?.ok_or(Conflict)?;
                ensure!(revision(&text) == expected, Conflict);
                text.into()
            }
        };
        let (mut edits, mut text) = update(&current)?;
        let submitted = revision(&text);
        let target = match self.info.profile.prepare_save(
            path,
            &current,
            &mut text,
            self.info.shared_password,
        ) {
            Ok(None) => submitted.clone(),
            Ok(Some(range)) => {
                // B53. A generated ID at the top and typing at EOF are independent edits.
                include_insertion(&mut edits, range.start, &text[range])?;
                revision(&text)
            }
            Err(err) => {
                // External changes take precedence even when the draft itself is invalid.
                self.ensure_unchanged(&source, expected, &current)?;
                return Err(err);
            }
        };
        if current.as_ref() == text {
            self.ensure_unchanged(&source, expected, &current)?;
        } else if let Some(agent) = &self.store.agent {
            // The server compares the base and applies the patch in one operation.
            // Never repeat a failed patch as a blind full-file upload.
            agent.patch(&source, expected, &target, edits)?;
        } else {
            // Local and SFTP publication still compare the full original immediately before rename.
            self.store.write(&source, text.as_bytes(), Some(&current))?;
        }
        self.cache().remember(&source, &target, &text);
        Ok((self.describe(path, &source, text, target), submitted))
    }
}

// Map an insertion in the submitted document back into the original byte ranges.
// If the user replaced the header itself, extend that replacement in place.
fn include_insertion(edits: &mut Vec<Edit>, mut at: usize, value: &str) -> Result<()> {
    let mut previous = 0;
    let mut index = 0;
    for (from, to, inserted) in edits.iter_mut() {
        let unchanged = *from as usize - previous;
        if at < unchanged {
            break;
        }
        at -= unchanged;
        if at <= inserted.len() {
            ensure!(inserted.is_char_boundary(at), "잘못된 삽입 위치입니다.");
            inserted.insert_str(at, value);
            return Ok(());
        }
        at -= inserted.len();
        previous = *to as usize;
        index += 1;
    }
    let offset = (previous + at).try_into()?;
    edits.insert(index, (offset, offset, value.to_owned()));
    Ok(())
}
