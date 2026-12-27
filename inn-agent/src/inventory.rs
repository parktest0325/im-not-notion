//! B192. A bounded header scan shared by the SSH helper and the local/SFTP reader.
//! Each step performs at most one listing or header read. No body, title or hash
//! crosses the wire. The editor owns section routing and count presentation.
use crate::{
    folder,
    frontmatter::{self, Publication},
    validate, EntryKind,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Read};

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    pub folders: BTreeMap<String, Publication>,
    pub posts: BTreeMap<String, Publication>,
}

// Saved paths in the queue are always relative to one of the validated roots.
struct Work {
    relative: String,
    hidden: bool,
    task: Task,
}

enum Task {
    List { bundle_images: bool },
    Policy,
    Article,
}

pub struct Scan {
    root: String,
    mirror: Option<String>,
    innk: bool,
    pending: Vec<Work>,
    result: Inventory,
    found: bool,
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.into()
    } else if name.is_empty() {
        parent.into()
    } else {
        format!("{parent}/{name}")
    }
}

pub fn attachment_name(name: &str, innk: bool) -> bool {
    let Some((_, extension)) = name.rsplit_once('.') else {
        return false;
    };
    match extension.to_ascii_lowercase().as_str() {
        "png" | "gif" | "jpeg" | "jpg" | "webp" => true,
        "svg" => innk,
        _ => false,
    }
}

impl Scan {
    pub fn new(root: String, mirror: Option<String>, innk: bool) -> Result<Self> {
        validate(&root)?;
        let start = |hidden| Work {
            relative: String::new(),
            hidden,
            task: Task::List {
                bundle_images: false,
            },
        };
        let mut pending = Vec::new();
        if let Some(dir) = &mirror {
            validate(dir)?;
            ensure!(!innk && dir != &root, "invalid hidden directory");
            pending.push(start(true));
        }
        // Hugo's visible entries win when a path exists in both locations.
        pending.push(start(false));
        Ok(Self {
            root,
            mirror,
            innk,
            pending,
            result: Inventory::default(),
            found: false,
        })
    }

    fn children(
        &mut self,
        relative: &str,
        hidden: bool,
        path: &str,
        entries: Vec<(String, EntryKind)>,
    ) {
        if !relative.is_empty() {
            self.result
                .folders
                .entry(relative.to_owned())
                .or_insert(Publication::Public);
        }
        let bundle = self.innk
            && entries
                .iter()
                .any(|(name, kind)| *kind == EntryKind::File && name == "index.md");
        for (name, kind) in entries {
            if name.contains('/') || validate(&name).is_err() {
                continue;
            }
            if name == folder::FILENAME && self.innk {
                // The selected folder already has its own editable policy.
                // A broken nested policy excludes that subtree on innk.
                if !relative.is_empty() {
                    if kind == EntryKind::File {
                        self.pending.push(Work {
                            relative: relative.into(),
                            hidden,
                            task: Task::Policy,
                        });
                    } else {
                        self.result
                            .folders
                            .insert(relative.into(), Publication::Draft);
                    }
                }
                continue;
            }
            let child = join(relative, &name);
            let task = match kind {
                EntryKind::Directory => {
                    if self.innk && !folder::content_directory(&name) {
                        continue;
                    }
                    if !hidden
                        && self
                            .mirror
                            .as_ref()
                            .is_some_and(|m| join(path, &name) == *m)
                    {
                        continue;
                    }
                    Task::List {
                        bundle_images: bundle && name == "images",
                    }
                }
                EntryKind::File if name != folder::FILENAME && name.ends_with(".md") => {
                    if (self.innk && !folder::article_name(&name))
                        || (hidden && self.result.posts.contains_key(&child))
                    {
                        continue;
                    }
                    Task::Article
                }
                _ => continue,
            };
            self.pending.push(Work {
                relative: child,
                hidden,
                task,
            });
        }
    }

    pub fn step<R: Read>(
        &mut self,
        list: impl FnOnce(&str) -> Result<Option<Vec<(String, EntryKind)>>>,
        open: impl FnOnce(&str) -> Result<R>,
    ) -> Result<Option<Inventory>> {
        let Some(Work {
            relative,
            hidden,
            task,
        }) = self.pending.pop()
        else {
            ensure!(self.found, "폴더를 찾지 못했습니다.");
            return Ok(Some(std::mem::take(&mut self.result)));
        };
        let root = if hidden {
            self.mirror.as_ref().unwrap()
        } else {
            &self.root
        };
        let path = join(root, &relative);
        match task {
            Task::List { bundle_images } => {
                let Some(entries) = list(&path)? else {
                    ensure!(
                        relative.is_empty() && self.mirror.is_some(),
                        "폴더 목록이 바뀌었습니다."
                    );
                    return Ok(None);
                };
                self.found = true;
                if bundle_images
                    && !entries.is_empty()
                    && entries
                        .iter()
                        .all(|(n, kind)| *kind == EntryKind::File && attachment_name(n, true))
                {
                    return Ok(None);
                }
                self.children(&relative, hidden, &path, entries);
            }
            Task::Policy => {
                let visibility = open(&join(&path, folder::FILENAME))
                    .ok()
                    .and_then(frontmatter::yaml_header)
                    .and_then(|yaml| folder::visibility(&yaml).ok());
                let value = match visibility {
                    Some("public") => Publication::Public,
                    Some("private") => Publication::Private,
                    _ => Publication::Draft,
                };
                self.result.folders.insert(relative, value);
            }
            Task::Article => {
                let value = match open(&path) {
                    Ok(input) if self.innk => frontmatter::publication(input),
                    Ok(input) => match frontmatter::hugo_publication(input) {
                        Publication::Public if hidden => Publication::Private,
                        state => state,
                    },
                    Err(_) => Publication::Unknown,
                };
                self.result.posts.insert(relative, value);
            }
        }
        Ok(None)
    }
}
