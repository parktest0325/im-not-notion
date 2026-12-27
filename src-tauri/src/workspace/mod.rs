//! CMS-02 through CMS-08. One workspace owns one selected directory and one transport.
mod agent;
mod assets;
mod cache;
mod entries;
mod folder_stats;
mod folders;
pub use folder_stats::{FolderScan, FolderStats};
pub use folders::FolderDocument;
pub mod links;
mod move_hugo;
mod move_post;
mod profile;
mod search;
mod store;
mod visits;
pub use visits::VisitSettings;

use anyhow::{ensure, Result};
use cache::Snapshot;
use inn_agent::{frontmatter, revision, Edit};
use profile::{BlogEngine, ImageLayout, Layout};
use serde::Serialize;
use std::sync::Mutex;
use store::{join, Kind};
use typeshare::typeshare;
use uuid::Uuid;

pub use profile::{
    hugo_image_dir, ContentSection, FolderField, FolderSpec, ImageSyntax, PostField, TreeMode,
    WorkspaceCapabilities, WorkspaceProfile,
};
pub use search::WorkspaceMatch;
pub use store::Store;

// B190. Both tree adapters use this as their first sort key. Keep the
// engine's own ordering within each group, including weight and date.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExplorerGroup {
    Directory,
    Document,
    FolderFile,
}

impl ExplorerGroup {
    pub fn of(directory: bool, name: &str, folder_file: Option<&str>) -> Self {
        if directory {
            Self::Directory
        } else if Some(name) == folder_file {
            Self::FolderFile
        } else {
            Self::Document
        }
    }
}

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
    pub capabilities: WorkspaceCapabilities,
    pub remote: bool,
    pub agent: bool,
    pub profile: WorkspaceProfile,
    pub content_dir: String,
    pub config_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_url: Option<String>,
    pub shared_password: bool,
}

// B83. A single lock indicator for tree rows and search groups. The generic
// indicator is only used when an old agent's flag could not be refined over SFTP.
#[typeshare]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PostLock {
    Shared,
    Individual,
    Unknown,
}

impl PostLock {
    pub fn of(state: frontmatter::PostState) -> Option<Self> {
        state.protected.then_some(match state.individual {
            Some(true) => Self::Individual,
            Some(false) => Self::Shared,
            None => Self::Unknown,
        })
    }
}

#[derive(Debug)]
pub struct WorkspaceEntry {
    pub name: String,
    pub path: String,
    pub directory: bool,
}

#[typeshare]
#[derive(Serialize, Debug)]
pub struct WorkspaceDocument {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub fields: Vec<PostField>,
    pub path: String,
    pub text: String,
    pub revision: String,
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
}

// B185. Tab titles come from the exact snapshot already opened or saved.
// The directory listing and the remote agent never need to return post titles.
fn document_title(profile: WorkspaceProfile, text: &str) -> Option<String> {
    let fields = frontmatter::parse(text);
    let raw = fields
        .as_ref()
        .and_then(|v| v.get("title")?.as_str())
        .or_else(|| {
            // A new plain Markdown document starts with "# title", without a header.
            if profile != WorkspaceProfile::Markdown {
                return None;
            }
            let line = text
                .trim_start_matches('\u{feff}')
                .trim_start()
                .lines()
                .next()?;
            line.strip_prefix("# ").or_else(|| line.strip_prefix("#\t"))
        })?;
    let title = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    (!title.is_empty()).then_some(title)
}

#[test]
fn b185_titles_are_optional_and_do_not_scan_the_body_for_metadata() {
    use WorkspaceProfile::*;
    for (profile, text, expected) in [
        (
            Innk,
            "\u{feff}---\r\ntitle: '한글: 저장'\r\n---\r\n",
            Some("한글: 저장"),
        ),
        (Hugo, "+++\ntitle = '글 제목'\n+++\n", Some("글 제목")),
        (Hugo, "{\"title\":\"Part 2\"}\ntext", Some("Part 2")),
        (Hugo, "---\ntitle: |\n  새\n  글\n---\n", Some("새 글")),
        (Markdown, "\n# 메모\n\n## 내용", Some("메모")),
        (Markdown, "본문\n# 본문 속 제목", None),
        (Innk, "---\ntitle: '  '\n---\n# 본문", None),
        (Innk, "---\ntitle: [1, 2]\n---\n", None),
        (Hugo, "+++\ntitle = 'unclosed'\n", None),
    ] {
        assert_eq!(document_title(profile, text).as_deref(), expected);
    }
}

pub struct Workspace {
    pub info: WorkspaceInfo,
    store: Store,
    images: ImageLayout,
    engine: Box<dyn BlogEngine>,
    cache: Mutex<cache::Cache>,
    // B88. Scope uncommitted uploads and undo history to this connection.
    attachments: Mutex<assets::Attachments>,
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
                agent: store.agent().is_some(),
                capabilities: layout.capabilities(store.is_remote()),
                profile: layout.engine.profile(),
                content_dir: layout.content,
                shared_password: layout.shared,
                config_file: layout.config,
                site_url: layout.site_url,
            },
            store,
            images: layout.images,
            engine: layout.engine,
            cache: Mutex::default(),
            attachments: Mutex::default(),
        })
    }

    // B57. Use the actual opened root and TOML layout for local plugin requests.
    pub fn local_root(&self) -> Option<&std::path::Path> {
        self.store.local_root()
    }

    pub fn static_dir(&self) -> Option<&str> {
        match &self.images {
            ImageLayout::HugoStatic(dir) => Some(dir),
            _ => None,
        }
    }

    // B54. Section actions use a different tree and creation strategy.
    pub fn uses_sections(&self) -> bool {
        self.info.capabilities.tree_mode == TreeMode::Sections
    }

    // B79. Hash locally, including for SFTP and agent-backed connections.
    pub fn hash_post_password(&self, password: &str) -> Result<String> {
        self.engine.hash_post_password(password)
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
            title: document_title(self.info.profile, &text),
            fields: if self.is_folder_index(store::split(path).1) {
                Vec::new()
            } else {
                self.engine.fields(path)
            },
            path: path.into(),
            hidden: published != path
                || (self.info.capabilities.metadata_visibility
                    && inn_agent::frontmatter::publication(text.as_bytes())
                        == inn_agent::frontmatter::Publication::Private),
            page_url: self
                .engine
                .page_url(self.info.site_url.as_deref(), published, &text),
            revision,
            text,
        }
    }

    fn full(&self, path: &str) -> String {
        join(&self.info.content_dir, path)
    }

    fn source(&self, path: &str) -> Result<String> {
        self.engine.path(path, false)?;
        let visible = self.full(path);
        if let Some(hidden) = &self.info.capabilities.hidden_dir {
            let other = self.full(&join(hidden, path));
            if self.store.kind(&other)? == Some(Kind::File) {
                self.store.vacant(&visible)?;
                return Ok(other);
            }
        }
        Ok(visible)
    }

    pub fn list(&self, directory: &str) -> Result<Vec<WorkspaceEntry>> {
        self.entries(directory, false)
    }

    // B189. Reuse the directory listing. No extra stat/read for folder rows.
    fn entries(&self, directory: &str, include_settings: bool) -> Result<Vec<WorkspaceEntry>> {
        let folder = if directory.is_empty() {
            self.info.content_dir.clone()
        } else {
            self.engine.path(directory, true)?;
            self.full(directory)
        };
        let mut entries = vec![];
        for (name, kind) in self.store.list(&folder)? {
            let path = join(directory, &name);
            let directory = kind == Kind::Directory;
            if directory
                && matches!(self.images, ImageLayout::Adjacent)
                && (name.ends_with(".assets") || self.bundle_images(&path, true)?)
            {
                continue;
            }
            if (include_settings && !directory && self.is_folder_index(&name))
                || self.engine.path(&path, directory).is_ok()
            {
                entries.push(WorkspaceEntry {
                    name,
                    path,
                    directory,
                });
            }
        }
        let folder_file = if include_settings {
            self.folder_filename()
        } else {
            None
        };
        entries.sort_by_cached_key(|entry| {
            (
                ExplorerGroup::of(entry.directory, &entry.name, folder_file),
                entry.name.to_lowercase(),
            )
        });
        Ok(entries)
    }

    // B69. Plain listing and full-text search never pay for a second metadata pass.
    pub fn editor_entries(
        &self,
        directory: &str,
    ) -> Result<Vec<(WorkspaceEntry, Option<inn_agent::frontmatter::PostState>)>> {
        let mut entries = self.entries(directory, true)?;
        let visibility = self.info.capabilities.metadata_visibility;
        let has_posts = visibility
            && entries
                .iter()
                .any(|e| !e.directory && !self.is_folder_index(&e.name));
        // B168. Keep search and regular file operations independent of menu metadata.
        self.order_page_folders(&mut entries);
        let folders = self.menu_folders(&entries);
        let (values, order) = self
            .store
            .agent()
            .filter(|_| has_posts || !folders.is_empty())
            .map(|agent| {
                let path = if directory.is_empty() {
                    self.info.content_dir.clone()
                } else {
                    self.full(directory)
                };
                agent.publications(&path, &folders, has_posts)
            })
            .unwrap_or_default();
        self.order_menu_folders(directory, &mut entries, folders, order);
        Ok(entries
            .into_iter()
            .map(|entry| {
                let state = if !visibility || entry.directory || self.is_folder_index(&entry.name) {
                    None
                } else {
                    let remote = values.get(&entry.name).copied();
                    // B83. B79 agents already know which files are open. Only refine locked ones.
                    Some(
                        remote
                            .filter(|s| PostLock::of(*s) != Some(PostLock::Unknown))
                            .or_else(|| self.store.post_state(&self.full(&entry.path)).ok())
                            .or(remote)
                            .unwrap_or(frontmatter::PostState::UNKNOWN),
                    )
                };
                (entry, state)
            })
            .collect())
    }

    pub fn read(&self, path: &str) -> Result<WorkspaceDocument> {
        if let Some(directory) = self.policy_directory(path) {
            return self.read_policy(path, directory);
        }
        let source = self.source(path)?;
        // B53. An explicit reload fetches the full file only on a miss or a new hash.
        let cached = self.cache().get(&source);
        if let Some(snapshot) = self.store.confirmed(&source, cached, None)? {
            return Ok(self.describe(path, &source, snapshot.text.to_string(), snapshot.revision));
        }
        Ok(self.document(path, &source, self.store.read(&source)?))
    }

    fn check_revision(&self, path: &str, expected: &str) -> Result<(String, String)> {
        let source = self.source(path)?;
        let cached = self.cache().get(&source);
        if let Some(snapshot) = self.store.confirmed(&source, cached, Some(expected))? {
            return Ok((source, snapshot.text.to_string()));
        }
        let text = self.store.existing_text(&source)?.ok_or(Conflict)?;
        // A write precondition does not need to parse Hugo front matter or resolve a URL.
        ensure!(revision(&text) == expected, Conflict);
        Ok((source, text))
    }

    fn check_new_path(&self, path: &str) -> Result<()> {
        self.engine.path(path, false)?;
        self.store.vacant(&self.full(path))?;
        if let Some(hidden) = &self.info.capabilities.hidden_dir {
            self.store.vacant(&self.full(&join(hidden, path)))?;
        }
        for other in self.engine.alternatives(path) {
            self.store.vacant(&self.full(&other))?;
        }
        Ok(())
    }

    pub fn create(&self, path: &str, title: &str) -> Result<WorkspaceDocument> {
        self.check_new_path(path)?;
        // B94. Never adopt a pre-existing attachment directory on creation.
        if self.info.profile == WorkspaceProfile::Innk {
            let folder = join(store::split(path).0, &profile::assets(path));
            ensure!(
                self.store.kind(&self.full(&folder))?.is_none(),
                "첨부 경로가 이미 존재합니다. 다른 글 이름을 선택하세요. {folder}"
            );
        }
        // B193. The validated path always ends in .md. Derive this once at
        // creation so renaming a post never changes its existing title.
        let title = match title.trim() {
            "" => {
                let file = store::split(path).1;
                file.strip_suffix(".md").unwrap_or(file).trim()
            }
            explicit => explicit,
        };
        ensure!(!title.is_empty(), "파일명을 입력하세요.");
        let text = self.engine.draft(path, title)?;
        let source = self.full(path);
        self.store.write(&source, text.as_bytes(), None)?;
        Ok(self.document(path, &source, text))
    }

    pub fn save(&self, path: &str, revision: &str, text: String) -> Result<WorkspaceDocument> {
        self.save_update(path, revision, |base| {
            Ok((inn_agent::difference(base, &text)?, text))
        })
        .map(|(doc, _, _)| doc)
    }

    // B53. The second result identifies the submitted snapshot, before any
    // generated IDs or Hugo image rewrites. The webview already holds that text.
    pub fn save_edits(
        &self,
        path: &str,
        expected: &str,
        edits: Vec<Edit>,
    ) -> Result<(WorkspaceDocument, String)> {
        self.save_with_images(path, expected, edits)
            .map(|(doc, submitted, _)| (doc, submitted))
    }

    // B88. Preserve the committed revision even if a later file cleanup fails.
    pub fn save_with_images(
        &self,
        path: &str,
        expected: &str,
        edits: Vec<Edit>,
    ) -> Result<(WorkspaceDocument, String, bool)> {
        self.save_update(path, expected, |base| {
            let text = inn_agent::apply(base, &edits)?;
            Ok((edits, text))
        })
    }

    fn save_update(
        &self,
        path: &str,
        expected: &str,
        update: impl FnOnce(&str) -> Result<(Vec<Edit>, String)>,
    ) -> Result<(WorkspaceDocument, String, bool)> {
        if let Some(directory) = self.policy_directory(path) {
            return self.update_policy(path, directory, expected, update);
        }
        let source = self.source(path)?;
        let cached = self.cache().get(&source);
        let base = match cached {
            Some(s) => s,
            None => {
                let text = self.store.existing_text(&source)?.ok_or(Conflict)?;
                Snapshot {
                    revision: revision(&text),
                    text: text.into(),
                }
            }
        };
        ensure!(base.revision == expected, Conflict);
        let (mut edits, mut text) = update(&base.text)?;
        let submitted = revision(&text);
        let target =
            match self
                .engine
                .prepare_save(path, &base.text, &mut text, self.info.shared_password)
            {
                Ok(None) => submitted.clone(),
                Ok(Some(range)) => {
                    // B53. A generated ID at the top and typing at EOF are independent edits.
                    include_insertion(&mut edits, range.start, &text[range])?;
                    revision(&text)
                }
                Err(err) => {
                    // External changes take precedence even when the draft itself is invalid.
                    self.store.ensure_unchanged(&source, &base)?;
                    return Err(err);
                }
            };
        let changes = self.image_changes(path, &source, &base, &text)?;
        self.store.update(&source, &base, &target, &text, edits)?;
        self.cache().remember(&source, &target, &text);
        let synced = changes.is_none_or(|changes| {
            let saved = Snapshot {
                revision: target.clone(),
                text: text.as_str().into(),
            };
            self.finish_images(path, &source, &saved, changes).is_ok()
        });
        Ok((
            self.describe(path, &source, text, target),
            submitted,
            synced,
        ))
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
