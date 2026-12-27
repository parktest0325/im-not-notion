//! B161, B162, B189. The engine owns the file format and the directory owns the file.
use super::{
    profile::FolderOrder,
    store::{join, split, validate, Kind},
    Conflict, FolderField, Snapshot, Workspace, WorkspaceDocument, WorkspaceEntry,
};
use anyhow::{ensure, Context, Result};
use inn_agent::revision;
use serde::Serialize;
use std::collections::HashMap;
use typeshare::typeshare;

#[typeshare]
#[derive(Debug, Serialize)]
pub struct FolderDocument {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub revision: String,
    pub inherited: String,
    pub fields: Vec<FolderField>,
}

impl Workspace {
    // B168. Only the direct children of the directory being shown are needed.
    pub(super) fn menu_folders(&self, entries: &[WorkspaceEntry]) -> Vec<String> {
        let mut names: Vec<_> = entries
            .iter()
            .filter(|e| e.directory && self.engine.folder_order(&e.path) == FolderOrder::Menu)
            .map(|e| e.name.clone())
            .collect();
        if names.len() < 2 {
            names.clear();
        }
        names
    }

    // B189. Registered SFTP-only and local page directories share the same
    // bounded header parser. Neither needs the Markdown body.
    pub fn page_folder_order(&self, directory: &str) -> (Option<i32>, Option<String>) {
        use std::io::{BufReader, Read};
        let Some(filename) = self.folder_filename() else {
            return (None, None);
        };
        let source = self.full(&join(directory, filename));
        self.store
            .header_reader(&source)
            .ok()
            .and_then(|reader| {
                inn_agent::frontmatter::ordering(BufReader::new(reader.take(256 * 1024))).ok()
            })
            .unwrap_or_default()
    }

    pub(super) fn order_page_folders(&self, entries: &mut [WorkspaceEntry]) {
        let count = entries.partition_point(|e| e.directory);
        let folders = &mut entries[..count];
        let is_page =
            |e: &WorkspaceEntry| self.engine.folder_order(&e.path) == FolderOrder::WeightDate;
        if folders.iter().filter(|e| is_page(e)).nth(1).is_none() {
            return;
        }
        folders.sort_by_cached_key(|entry| {
            if !is_page(entry) {
                return (true, i32::MAX, std::cmp::Reverse(None), String::new());
            }
            let (weight, date) = self.page_folder_order(&entry.path);
            (
                false,
                weight.unwrap_or(i32::MAX),
                std::cmp::Reverse(date),
                entry.name.clone(),
            )
        });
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
                    let index = join(&join(directory, name), self.folder_filename()?);
                    self.store.header_reader(&self.full(&index)).ok()
                });
                positions(names)
            });
        // The stable sort preserves file order. Section roots are grouped by the UI.
        entries.sort_by_key(|e| ranks.get(&e.name).copied().unwrap_or(usize::MAX));
    }

    pub fn folder_filename(&self) -> Option<&str> {
        self.info
            .capabilities
            .folder
            .as_ref()
            .map(|f| f.filename.as_str())
    }

    // B194. Match folderSource's empty form. Leave title and weight unset
    // so renames and sorting keep using the real folder name by default.
    pub(super) fn initialize_folder(&self, directory: &str) -> Result<()> {
        let Some(index) = self.folder_filename() else {
            return Ok(());
        };
        let text = if self
            .engine
            .folder_fields(directory)
            .contains(&FolderField::Visibility)
        {
            "---\nvisibility: public\n---\n"
        } else {
            "---\ndraft: false\n---\n"
        };
        let path = self.full(&join(directory, index));
        self.publish_folder(&path, None, text)
    }

    pub(super) fn is_folder_index(&self, name: &str) -> bool {
        self.folder_filename() == Some(name)
    }

    // B189. A folder document follows the directory. Moving it as an ordinary
    // file could silently publish the entire subtree it used to protect.
    pub fn check_independent_path(&self, path: &str) -> Result<()> {
        let name = split(path).1;
        ensure!(
            !self
                .folder_filename()
                .is_some_and(|filename| filename.eq_ignore_ascii_case(name)),
            "폴더 설정 파일은 폴더와 함께 이동하거나 삭제하세요."
        );
        Ok(())
    }

    // An engine that publishes the folder as a page retains its ordinary
    // document transport, including images, site links and incremental saves.
    pub fn policy_directory<'p>(&self, path: &'p str) -> Option<&'p str> {
        let spec = self.info.capabilities.folder.as_ref()?;
        let (directory, name) = split(path);
        (!spec.page && spec.filename == name).then_some(directory)
    }

    // B189. Only a directory is accepted from the UI. The engine supplies
    // the file name, supported fields and rules for validating the content.
    fn folder_snapshot(&self, directory: &str) -> Result<(String, FolderDocument)> {
        let spec = self
            .info
            .capabilities
            .folder
            .as_ref()
            .context("폴더 설정을 지원하지 않는 연결입니다.")?;
        let index = &spec.filename;
        if !directory.is_empty() {
            self.engine.path(directory, true)?;
        }
        let relative = join(directory, index);
        let path = if spec.page {
            self.source(&relative)?
        } else {
            self.full(&relative)
        };
        ensure!(
            self.store.kind(split(&path).0)? == Some(Kind::Directory)
                && (directory.is_empty() || !self.bundle_images(directory, false)?),
            "글 폴더를 선택하세요."
        );
        let fields = self.engine.folder_fields(directory);
        let mut inherited = "public";
        if !directory.is_empty() && fields.contains(&FolderField::Visibility) {
            for parent in std::iter::once("")
                .chain(directory.match_indices('/').map(|(i, _)| &directory[..i]))
            {
                let ancestor = self.full(&join(parent, index));
                if let Some(text) = self.store.existing_text(&ancestor)? {
                    let policy = self
                        .engine
                        .folder_visibility(&text)
                        .with_context(|| format!("상위 설정을 확인하세요. {ancestor}"))?;
                    if policy != "public" {
                        inherited = policy;
                    }
                    if policy == "draft" {
                        break;
                    }
                }
            }
        }
        let text = if spec.page && self.store.agent().is_some() {
            // B53/B189. A large section page may already be open in the editor.
            let cached = self.cache().get(&path);
            if let Some(snapshot) = self.store.confirmed(&path, cached, None)? {
                Some(snapshot.text.to_string())
            } else {
                let text = self.store.existing_text(&path)?;
                if let Some(raw) = &text {
                    self.cache().remember(&path, &revision(raw), raw);
                }
                text
            }
        } else {
            self.store.existing_text(&path)?
        };
        let token = folder_revision(&path, inherited, text.as_deref());
        Ok((
            path,
            FolderDocument {
                text,
                fields,
                revision: token,
                inherited: inherited.into(),
            },
        ))
    }

    pub fn folder(&self, directory: &str) -> Result<FolderDocument> {
        let (_, doc) = self.folder_snapshot(directory)?;
        if let Some(value) = &doc.text {
            self.engine.folder_visibility(value)?;
        }
        Ok(doc)
    }

    fn publish_folder(&self, path: &str, previous: Option<&str>, text: &str) -> Result<()> {
        self.engine.folder_visibility(text)?;
        if previous == Some(text) {
            return Ok(());
        }
        if self.policy_directory(path).is_some() {
            // A policy must never disappear between two renames on SFTP v3.
            self.store.write_folder(path, text.as_bytes(), previous)?;
        } else {
            // A page uses the same SFTP replacement or agent patch as its source tab.
            let target = revision(text);
            if let Some(old) = previous {
                let base = Snapshot {
                    revision: revision(old),
                    text: old.into(),
                };
                self.store.update(
                    path,
                    &base,
                    &target,
                    text,
                    inn_agent::difference(old, text)?,
                )?;
            } else {
                self.store.write(path, text.as_bytes(), None)?;
            }
            self.cache().remember(path, &target, text);
        }
        Ok(())
    }

    pub fn save_folder(&self, directory: &str, expected: &str, text: &str) -> Result<()> {
        let (path, previous) = self.folder_snapshot(directory)?;
        ensure!(expected == previous.revision, Conflict);
        self.publish_folder(&path, previous.text.as_deref(), text)
    }

    // B189. Allow an invalid folder header to be repaired in the raw editor,
    // but never save it without validating it and checking parent visibility.
    pub(super) fn read_policy(&self, path: &str, directory: &str) -> Result<WorkspaceDocument> {
        validate(path)?;
        let (_, doc) = self.folder_snapshot(directory)?;
        let text = doc
            .text
            .context("폴더 설정 파일이 없습니다. 폴더 속성에서 먼저 저장하세요.")?;
        Ok(policy_document(path, text, doc.revision))
    }

    pub(super) fn update_policy(
        &self,
        path: &str,
        directory: &str,
        expected: &str,
        update: impl FnOnce(&str) -> Result<(Vec<inn_agent::Edit>, String)>,
    ) -> Result<(WorkspaceDocument, String, bool)> {
        validate(path)?;
        let (source, old) = self.folder_snapshot(directory)?;
        ensure!(expected == old.revision, Conflict);
        let (_, text) = update(old.text.as_deref().ok_or(Conflict)?)?;
        self.publish_folder(&source, old.text.as_deref(), &text)?;
        let token = folder_revision(&source, &old.inherited, Some(&text));
        Ok((policy_document(path, text, token.clone()), token, true))
    }
}

// A blank file and a missing file are different revisions.
fn folder_revision(path: &str, inherited: &str, text: Option<&str>) -> String {
    revision(&format!(
        "{path}\0{inherited}\0{}\0{}",
        text.is_some(),
        text.unwrap_or_default()
    ))
}

fn policy_document(path: &str, text: String, revision: String) -> WorkspaceDocument {
    WorkspaceDocument {
        path: path.to_owned(),
        text,
        revision,
        title: None,
        fields: Vec::new(),
        hidden: false,
        page_url: None,
    }
}
