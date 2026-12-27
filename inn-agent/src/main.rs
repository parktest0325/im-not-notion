//! B53, CMS-20. One SSH request per process. No daemon, network listener or disk cache.
mod images;
use anyhow::{ensure, Context, Result};
use inn_agent::{
    apply, revision, search::Filter, validate, Edit, Reply, Request, MAX_MESSAGE, PROTOCOL,
};
use same_file::Handle;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};

fn regular(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_dir() || meta.is_file()
}

// The executable lives next to the blog's config. Never resolve a request via cwd.
fn resolve(root: &Path, relative: &str, folder: bool) -> Result<Option<PathBuf>> {
    validate(relative)?;
    let mut path = root.to_owned();
    let mut parts = relative.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        ensure!(
            regular(&meta) && meta.is_dir() == (folder || parts.peek().is_some()),
            "invalid path"
        );
    }
    Ok(Some(path))
}

// Hash-only requests and the final version check do not need a second string.
fn digest(mut input: impl Read) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut input, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn markdown(root: &Path, relative: &str) -> Result<Option<PathBuf>> {
    ensure!(relative.ends_with(".md"), "Markdown only");
    resolve(root, relative, false)
}

fn patch(root: &Path, name: &str, base: &str, target: &str, edits: &[Edit]) -> Result<Reply> {
    let Some(path) = markdown(root, name)? else {
        return Ok(Reply::Conflict);
    };
    let mut source = File::open(&path)?;
    // Serialize cooperating writers. A writer that opened an old inode must also
    // pass the final path identity and content checks before publishing.
    match source.try_lock() {
        Ok(()) => (),
        Err(fs::TryLockError::WouldBlock) => return Ok(Reply::Conflict),
        Err(fs::TryLockError::Error(error)) => return Err(error.into()),
    }
    let mut text = String::new();
    source.read_to_string(&mut text)?;
    if revision(&text) != base {
        return Ok(Reply::Conflict);
    }
    let Ok(next) = apply(&text, edits) else {
        return Ok(Reply::Invalid);
    };
    let result = revision(&next);
    if result != target {
        return Ok(Reply::Invalid);
    }
    if next != text {
        let permissions = source.metadata()?.permissions();
        ensure!(!permissions.readonly(), "read-only");
        let mut tmp = tempfile::Builder::new()
            .prefix(".inn-")
            .tempfile_in(path.parent().context("parent")?)?;
        tmp.write_all(next.as_bytes())?;
        tmp.as_file().set_permissions(permissions)?;
        tmp.as_file().sync_all()?;

        source.rewind()?;
        if digest(&source)? != base
            || markdown(root, name)?.is_none()
            || Handle::from_file(source.try_clone()?)? != Handle::from_path(&path)?
        {
            return Ok(Reply::Conflict);
        }
        // Windows refuses to replace a locked destination. On Unix retain
        // the lock on the original inode through the rename.
        #[cfg(windows)]
        drop(source);
        tmp.persist(&path)?;
    }
    Ok(Reply::Revision { revision: result })
}

// B53. A section scan and a search use the same rules for regular paths.
fn walk(
    root: &Path,
    directory: &str,
    innk: bool,
    depth: Option<u8>,
    mut visit: impl FnMut(&Path, &str, bool) -> Result<()>,
) -> Result<()> {
    let Some(folder) = resolve(root, directory, true)? else {
        // A registered section or its hidden counterpart may not exist yet.
        ensure!(depth.is_some(), "content folder missing");
        return Ok(());
    };
    let mut pending = vec![(folder, String::new(), depth)];
    while let Some((dir, prefix, depth)) = pending.pop() {
        if depth == Some(0) {
            continue;
        }
        let mut entries = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_cached_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for entry in entries {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if validate(&name).is_err() {
                continue;
            }
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            if !regular(&meta) {
                continue;
            }
            let relative = format!("{prefix}{name}");
            if meta.is_dir() {
                if innk && !inn_agent::folder::content_directory(&name) {
                    continue;
                }
                visit(&path, &relative, true)?;
                pending.push((path, format!("{relative}/"), depth.map(|d| d - 1)));
            } else if name.ends_with(".md") && (!innk || inn_agent::folder::article_name(&name)) {
                visit(&path, &relative, false)?;
            }
        }
    }
    Ok(())
}

fn search(root: &Path, directory: &str, filter: Filter, innk: bool) -> Result<Reply> {
    let mut matches = Vec::new();
    if !filter.empty() {
        walk(root, directory, innk, None, |path, relative, folder| {
            if folder {
                return Ok(());
            }
            match fs::read_to_string(path) {
                Ok(content) => filter.collect(relative, &content, &mut matches),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.into()),
            }
        })?;
    }
    // B79. Leave the Hugo response unchanged, including files with look-alike YAML fields.
    if !innk {
        for hit in &mut matches {
            hit.protected = None;
            hit.draft = None;
            hit.individual = None;
        }
    }
    Ok(Reply::Matches { matches })
}

fn tree(root: &Path, directory: &str, sections: Vec<String>, depth: u8) -> Result<Reply> {
    validate(directory)?;
    let mut entries = Vec::new();
    for section in sections {
        validate(&section)?;
        let dir = format!("{directory}/{section}");
        walk(root, &dir, false, Some(depth), |path, relative, folder| {
            let (weight, date) = if folder {
                (None, None)
            } else {
                inn_agent::frontmatter::ordering(io::BufReader::new(File::open(path)?))?
            };
            entries.push(inn_agent::TreeEntry {
                path: format!("{section}/{relative}"),
                directory: folder,
                weight,
                date,
            });
            Ok(())
        })?;
    }
    Ok(Reply::Tree { entries })
}

// B192. Recheck each site-relative path before reading its metadata. The
// helper returns the two roots as a single logical tree for registered Hugo.
fn folder_inventory(
    root: &Path,
    directory: String,
    hidden: Option<String>,
    innk: bool,
) -> Result<Reply> {
    let mut scan = inn_agent::inventory::Scan::new(directory, hidden, innk)?;
    loop {
        let inventory = scan.step(
            |path| {
                let Some(dir) = resolve(root, path, true)? else {
                    return Ok(None);
                };
                let mut entries = Vec::new();
                for entry in fs::read_dir(dir)? {
                    let entry = entry?;
                    let metadata = fs::symlink_metadata(entry.path())?;
                    let kind = if !regular(&metadata) {
                        inn_agent::EntryKind::Other
                    } else if metadata.is_dir() {
                        inn_agent::EntryKind::Directory
                    } else {
                        inn_agent::EntryKind::File
                    };
                    if let Ok(name) = entry.file_name().into_string() {
                        entries.push((name, kind));
                    }
                }
                Ok(Some(entries))
            },
            |path| {
                Ok(File::open(
                    markdown(root, path)?.context("missing header")?,
                )?)
            },
        )?;
        if let Some(inventory) = inventory {
            return Ok(Reply::FolderInventory { inventory });
        }
    }
}

fn execute(root: &Path, request: Request) -> Result<Reply> {
    match request {
        Request::Hello => Ok(Reply::Ready { protocol: PROTOCOL }),
        Request::FolderInventory {
            directory,
            hidden,
            innk,
        } => folder_inventory(root, directory, hidden, innk),
        Request::Hash { path } => match markdown(root, &path)? {
            Some(path) => Ok(Reply::Revision {
                revision: digest(File::open(path)?)?,
            }),
            None => Ok(Reply::Conflict),
        },
        Request::Patch {
            path,
            base,
            target,
            edits,
        } => patch(root, &path, &base, &target, &edits),
        Request::CopyImages {
            directory,
            post,
            sources,
        } => images::copy(root, &directory, &post, sources),
        Request::Publications {
            directory,
            include_protection,
            mut folders,
        } => {
            // B168. Only direct, ordinary sibling folders are eligible. Recheck
            // each path including _index.md before opening it, just like a post.
            let folder_order = if folders.is_empty() {
                None
            } else {
                ensure!(include_protection, "folder order requires post states");
                let mut seen = std::collections::HashSet::new();
                for name in &folders {
                    validate(name)?;
                    ensure!(
                        !name.contains('/')
                            && inn_agent::folder::content_directory(name)
                            && seen.insert(name),
                        "expected distinct child folders"
                    );
                }
                inn_agent::folder::sort(&mut folders, |name| {
                    let path = markdown(
                        root,
                        &format!("{directory}/{name}/{}", inn_agent::folder::FILENAME),
                    )
                    .ok()??;
                    File::open(path).ok()
                });
                Some(folders)
            };
            // B69. A single call per expanded folder, even for large posts.
            let mut entries = std::collections::BTreeMap::new();
            walk(root, &directory, true, Some(1), |path, relative, folder| {
                if !folder {
                    let value = File::open(path)
                        .map(inn_agent::frontmatter::post_state)
                        .unwrap_or(inn_agent::frontmatter::PostState::UNKNOWN);
                    entries.insert(relative.to_owned(), value);
                }
                Ok(())
            })?;
            // B79. An older editor still receives exactly the B69 wire format.
            if include_protection {
                Ok(Reply::PostStates {
                    entries,
                    folder_order,
                })
            } else {
                Ok(Reply::Publications {
                    entries: entries
                        .into_iter()
                        .map(|(name, state)| (name, state.visibility))
                        .collect(),
                })
            }
        }
        Request::Tree {
            directory,
            sections,
            depth,
        } => tree(root, &directory, sections, depth),
        Request::Search {
            directory,
            query,
            tags,
            all,
            innk,
        } => search(root, &directory, Filter::new(&query, &tags, all), innk),
    }
}

fn serve() -> Result<()> {
    let executable = env::current_exe()?;
    let root = executable.parent().context("no site root")?;
    let mut input = Vec::new();
    io::stdin().take(MAX_MESSAGE + 1).read_to_end(&mut input)?;
    let reply = match serde_json::from_slice(&input) {
        Ok(req) if input.len() as u64 <= MAX_MESSAGE => {
            execute(root, req).unwrap_or_else(|error| {
                if cfg!(debug_assertions) {
                    eprintln!("{error:#}");
                }
                Reply::Failed
            })
        }
        _ => Reply::Invalid,
    };
    let mut bytes = serde_json::to_vec(&reply)?;
    if bytes.len() as u64 > MAX_MESSAGE {
        bytes = serde_json::to_vec(&Reply::Failed)?;
    }
    io::stdout().write_all(&bytes)?;
    Ok(())
}

fn main() -> Result<()> {
    match env::args().nth(1).as_deref() {
        Some("--stdio") => serve(),
        Some("--version") => {
            println!(
                "inn-agent {} (protocol {PROTOCOL})",
                env!("CARGO_PKG_VERSION")
            );
            Ok(())
        }
        _ => {
            println!("inn-agent — INN Markdown editor helper for this blog\nChecks SHA-256, applies edits, searches Markdown, lists Hugo sections and copies site images over SSH (--stdio).\nNo service or cache to uninstall. Remove this executable to disable it.");
            Ok(())
        }
    }
}
