//! CMS-08, B43, B58. Resolve preview and upload through the same site-specific image layout.
use super::{
    cache::Snapshot,
    links,
    links::{decode_path, encode_path},
    profile::{assets, ImageLayout},
    store::{join, split, Kind},
    Workspace, WorkspaceProfile,
};
use anyhow::{bail, ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::ImageFormat;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Read, Seek, Write},
    sync::MutexGuard,
};
use uuid::Uuid;

// The file extension and the subtype in a data URL differ for JPEG.
fn image_format(bytes: &[u8]) -> Result<(&'static str, &'static str)> {
    match image::guess_format(bytes)? {
        ImageFormat::Png => Ok(("png", "png")),
        ImageFormat::Jpeg => Ok(("jpg", "jpeg")),
        ImageFormat::Gif => Ok(("gif", "gif")),
        ImageFormat::WebP => Ok(("webp", "webp")),
        _ => bail!("PNG, JPEG, GIF, WebP 이미지를 선택하세요."),
    }
}

pub(super) fn attachment_name(name: &str, innk: bool) -> bool {
    let Some((_, extension)) = name.rsplit_once('.') else {
        return false;
    };
    match extension.to_ascii_lowercase().as_str() {
        "png" | "gif" | "jpeg" | "jpg" | "webp" => true,
        "svg" => innk,
        _ => false,
    }
}

impl ImageLayout {
    fn link(&self, post: &str, name: &str) -> String {
        let relative = match self {
            Self::Adjacent => join(&assets(post), name),
            // B58. The storage root can vary, the public path is always post-relative.
            Self::HugoStatic(_) | Self::HugoSections(_) => format!("/{post}/{name}"),
        };
        encode_path(&relative)
    }
}

impl Workspace {
    fn image_file(&self, post: &str, link: &str) -> Result<String> {
        let raw = link.split(['#', '?']).next().unwrap_or_default();
        let raw = raw.strip_prefix("./").unwrap_or(raw);
        match &self.images {
            ImageLayout::Adjacent => {
                let relative = decode_path(raw)?;
                self.engine.validate_image(post, &relative)?;
                Ok(self.full(&join(split(post).0, &relative)))
            }
            ImageLayout::HugoStatic(root) | ImageLayout::HugoSections(root) => {
                let relative = decode_path(raw.strip_prefix('/').unwrap_or(raw))?;
                Ok(join(root, &relative))
            }
        }
    }

    // The editor also previews drafts. Public browsers use innk's B87 route.
    pub fn image(&self, path: &str, link: &str) -> Result<String> {
        ensure!(
            self.store.kind(&self.source(path)?)? == Some(Kind::File),
            "글 파일이 없습니다."
        );
        let file = self.image_file(path, link)?;
        let bytes = match self.store.bytes(&file) {
            Ok(data) => data,
            Err(error) => {
                let mut attachments = self.attachments();
                let Some(saved) = attachments.undo.get_mut(&file) else {
                    return Err(error);
                };
                read_backup(saved)?
            }
        };
        // B88. Existing SVG attachments use the same file type as the innk
        // renderer. The client only assigns this URL to an <img> element.
        let mime = if self.info.profile == WorkspaceProfile::Innk
            && file
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("svg"))
        {
            "svg+xml"
        } else {
            image_format(&bytes)?.1
        };
        Ok(format!(
            "data:image/{mime};base64,{}",
            STANDARD.encode(bytes)
        ))
    }

    pub fn attach(&self, path: &str, revision: &str, bytes: &[u8]) -> Result<String> {
        self.check_revision(path, revision)?;
        let (ext, _) = image_format(bytes)?;
        let name = format!("{}.{ext}", Uuid::new_v4());
        let link = self.images.link(path, &name);
        let file = self.image_file(path, &link)?;
        self.store.write(&file, bytes, None)?;
        if self.info.profile == WorkspaceProfile::Innk {
            self.attachments()
                .pending
                .entry(path.to_owned())
                .or_default()
                .insert(file, Sha256::digest(bytes).into());
        }
        Ok(link)
    }
}

// B88. Uploaded files belong to the current document. Never sweep a folder
// for "orphans": other editors may have staged files in the same folder.
#[derive(Default)]
pub(super) struct Attachments {
    pending: BTreeMap<String, BTreeMap<String, [u8; 32]>>,
    // Unnamed, temporary, client-side files for CodeMirror undo after autosave.
    undo: BTreeMap<String, File>,
}

fn read_backup(file: &mut File) -> Result<Vec<u8>> {
    file.rewind()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(super) struct Changes {
    removed: BTreeSet<String>,
    kept: BTreeSet<String>,
}

impl Workspace {
    fn attachments(&self) -> MutexGuard<'_, Attachments> {
        self.attachments.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn owned_image(&self, path: &str, link: &str) -> Option<String> {
        let (relative, _) = links::local_ref(link)?;
        let (folder, name) = relative.split_once('/')?;
        if link.starts_with('/') || folder != assets(path) || name.contains('/') {
            return None;
        }
        if !attachment_name(name, true) {
            return None;
        }
        self.image_file(path, link).ok()
    }

    fn referenced_images(&self, path: &str, text: &str) -> BTreeSet<String> {
        links::image_spans(text)
            .filter_map(|span| self.owned_image(path, &text[span]))
            .collect()
    }

    // B88. Restore a removed image before publishing an undo that uses it.
    // Saving a conflict must never remove a single live attachment.
    pub(super) fn image_changes(
        &self,
        path: &str,
        source: &str,
        base: &Snapshot,
        next: &str,
    ) -> Result<Option<Changes>> {
        if self.info.profile != WorkspaceProfile::Innk {
            return Ok(None);
        }
        let mut pending = self.attachments();
        let mut removed = pending
            .pending
            .get(path)
            .map(|p| p.keys().cloned().collect::<BTreeSet<_>>())
            .unwrap_or_default();
        if removed.is_empty() && pending.undo.is_empty() && !base.text.contains("![") {
            return Ok(None);
        }
        removed.extend(self.referenced_images(path, &base.text));
        let mut kept = self.referenced_images(path, next);
        kept.extend(links::adjacent_links(next).filter_map(|link| self.owned_image(path, link)));
        removed.retain(|file| !kept.contains(file));
        for file in &kept {
            if let Some(backup) = pending.undo.get_mut(file) {
                self.store.ensure_unchanged(source, base)?;
                let bytes = read_backup(backup)?;
                match self.store.kind(file)? {
                    None => self.store.write(file, &bytes, None)?,
                    Some(Kind::File) if self.store.bytes(file)? == bytes => (),
                    _ => bail!("같은 이름의 다른 이미지가 있어 복원하지 않았습니다."),
                }
                pending
                    .pending
                    .entry(path.to_owned())
                    .or_default()
                    .insert(file.clone(), Sha256::digest(&bytes).into());
            }
        }
        Ok(Some(Changes { removed, kept }))
    }

    pub(super) fn finish_images(
        &self,
        path: &str,
        source: &str,
        saved: &Snapshot,
        changes: Changes,
    ) -> Result<()> {
        let mut state = self.attachments();
        for file in changes.kept {
            state.undo.remove(&file);
            if let Some(pending) = state.pending.get_mut(path) {
                pending.remove(&file);
            }
        }
        for file in changes.removed {
            if self.store.kind(&file)?.is_some() {
                let bytes = self.store.bytes(&file)?;
                if let Some(expected) = state.pending.get(path).and_then(|p| p.get(&file)) {
                    ensure!(
                        Sha256::digest(&bytes).as_slice() == expected,
                        "첨부 파일이 바뀌어 삭제하지 않았습니다."
                    );
                }
                let mut backup = tempfile::tempfile()?;
                backup.write_all(&bytes)?;
                self.store.ensure_unchanged(source, saved)?;
                self.store.remove(&file, Kind::File)?;
                state.undo.insert(file.clone(), backup);
            }
            if let Some(pending) = state.pending.get_mut(path) {
                pending.remove(&file);
            }
            let dir = split(&file).0;
            if self.store.kind(dir)? == Some(Kind::Directory)
                && self.store.checked_list(dir)?.is_empty()
            {
                self.store.remove(dir, Kind::Directory)?;
            }
        }
        if state.pending.get(path).is_some_and(BTreeMap::is_empty) {
            state.pending.remove(path);
        }
        Ok(())
    }

    // Discard only this session's unsaved uploads, keeping any that another
    // editor has already referenced in the current version of the document.
    pub fn discard_images(&self, path: &str) -> Result<()> {
        if !self.attachments().pending.contains_key(path) {
            return Ok(());
        }
        let source = self.source(path)?;
        let text = self.store.read(&source)?;
        let saved = Snapshot {
            revision: inn_agent::revision(&text),
            text: text.into(),
        };
        if let Some(changes) = self.image_changes(path, &source, &saved, &saved.text)? {
            self.finish_images(path, &source, &saved, changes)?;
        }
        Ok(())
    }

    pub(super) fn forget_images(&self, path: &str, directory: bool) {
        let mut state = self.attachments();
        let root = if directory {
            self.full(path)
        } else {
            self.full(&join(split(path).0, &assets(path)))
        };
        state
            .undo
            .retain(|k, _| !k.starts_with(&format!("{root}/")));
        state
            .pending
            .retain(|p, _| p != path && !(directory && p.starts_with(&format!("{path}/"))));
    }
}
