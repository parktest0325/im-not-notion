//! B47, CMS-14. The content tree uses the same paths and site rules as the document editor.
use super::{
    assets::attachment_name,
    move_hugo::HugoMove,
    profile::{assets, ImageLayout},
    store::{join, split, validate, Kind},
    Workspace, WorkspaceProfile,
};
use anyhow::{ensure, Context, Result};

impl Workspace {
    // B48, B53. A visibility toggle moves the existing file, including its cache key.
    pub fn toggle_hugo_hidden(&self, path: &str, was_hidden: bool) -> Result<()> {
        let path = path.trim_start_matches('/');
        self.engine.path(path, false)?;
        ensure!(
            !self.is_folder_index(split(path).1),
            "섹션 인덱스는 숨길 수 없습니다."
        );
        let dir = self
            .info
            .capabilities
            .hidden_dir
            .as_deref()
            .context("Hugo 숨김 폴더 설정을 확인하세요.")?;
        let public = self.full(path);
        let hidden = self.full(&join(dir, path));
        let (from, to) = if was_hidden {
            (hidden, public)
        } else {
            (public, hidden)
        };
        ensure!(
            self.store.kind(&from)? == Some(Kind::File),
            "글 파일이 없습니다."
        );
        self.store.rename(&from, &to)?;
        self.cache().relocate(&from, &to);
        Ok(())
    }

    // A registered Hugo rename or removal can affect both section roots.
    pub fn update_hugo_cache(&self, path: &str, destination: Option<&str>) {
        let mut cache = self.cache();
        for dir in std::iter::once("").chain(self.info.capabilities.hidden_dir.as_deref()) {
            let full = |name: &str| self.full(&join(dir, name.trim_matches('/')));
            let source = full(path);
            match destination {
                Some(dest) => cache.relocate(&source, &full(dest)),
                None => cache.forget(&source),
            }
        }
    }

    // B88. A folder named images may also be a category. Keep any articles
    // visible, but do not let a folder move separate images from index.md.
    pub(super) fn bundle_images(&self, path: &str, listing: bool) -> Result<bool> {
        let (parent, name) = split(path);
        if self.info.profile != WorkspaceProfile::Innk
            || name != "images"
            || self.store.kind(&self.full(&join(parent, "index.md")))? != Some(Kind::File)
            || (!listing && self.store.kind(&self.full(path))? != Some(Kind::Directory))
        {
            return Ok(false);
        }
        let entries = self.store.list(&self.full(path))?;
        let image = |(n, k): &(String, Kind)| *k == Kind::File && attachment_name(n, true);
        Ok(!entries.is_empty()
            && if listing {
                entries.iter().all(image)
            } else {
                entries.iter().any(image)
            })
    }

    fn check_directory(&self, path: &str) -> Result<()> {
        self.check_independent_path(path)?;
        ensure!(!self.uses_sections(), "등록된 Hugo 섹션 작업을 사용하세요.");
        self.engine.path(path, true)?;
        self.engine.validate_directory_change(path)?;
        if matches!(self.images, ImageLayout::Adjacent) {
            ensure!(
                !path.split('/').any(|part| part.ends_with(".assets"))
                    && !self.bundle_images(path, false)?,
                "첨부 폴더는 글과 함께 이동합니다."
            );
        }
        Ok(())
    }

    pub fn create_directory(&self, path: &str) -> Result<()> {
        self.check_directory(path)?;
        let directory = self.full(path);
        self.store.mkdir(&directory)?;
        // B194. Only an explicit new content folder gets an index. Never
        // initialize parents, attachments, or existing folders as a side effect.
        if let Err(error) = self.initialize_folder(path) {
            // Non-recursive rmdir fails safely if another writer added anything.
            if self.store.remove(&directory, Kind::Directory).is_err() {
                return Err(
                    error.context("폴더 설정 파일 생성에 실패했습니다. 남은 폴더를 확인하세요.")
                );
            }
            return Err(error.context("폴더 설정 파일을 만들 수 없습니다."));
        }
        Ok(())
    }

    pub fn move_directory(&self, from: &str, to: &str) -> Result<()> {
        self.check_directory(from)?;
        self.check_directory(to)?;
        let source = from.to_lowercase();
        let dest = to.to_lowercase();
        ensure!(
            source != dest && !dest.starts_with(&format!("{source}/")),
            "같은 폴더나 그 하위로 이동할 수 없습니다."
        );
        self.engine.validate_move(from, to)?;
        self.store.vacant(&self.full(to))?;
        // Check every descendant before a single rename. Bundles and .assets stay together.
        let mut plan = HugoMove::default();
        let mut pending = vec![(from.to_owned(), to.to_owned())];
        while let Some((old, new)) = pending.pop() {
            for (name, kind) in self.store.checked_list(&self.full(&old))? {
                validate(&name)?;
                let path = join(&old, &name);
                let dest = join(&new, &name);
                if kind == Kind::Directory {
                    pending.push((path, dest));
                } else if self.engine.article_name(&name) {
                    // B161/B191. A directory rename carries the settings and
                    // ignored files intact, without treating them as articles.
                    self.engine.path(&path, false)?;
                    self.engine.validate_move(&path, &dest)?;
                    self.check_new_path(&dest)?;
                    plan.add(self, &path, &dest, None)?;
                }
            }
        }
        let (src, dst) = (self.full(from), self.full(to));
        if plan.commit(self, &src, &dst)?.is_some() {
            self.cache().forget(&src);
        } else {
            self.cache().relocate(&src, &dst);
        }
        self.forget_images(from, true);
        Ok(())
    }

    // B181. Match innk's snapshot contract without downloading the entire HTML over SFTP.
    // A similarly named file without both the article link and the marker is not ours.
    fn is_snapshot(&self, path: &str, text: Option<&str>) -> Result<bool> {
        use std::io::Read;
        const SIGNATURE: &[u8] = b"<!-- INN Wayback v3 -->";
        if self.info.profile != WorkspaceProfile::Innk || split(path).1 != "snapshot.html" {
            return Ok(false);
        }
        let page;
        let markdown = match text {
            Some(content) => content,
            None => {
                page = self
                    .store
                    .read(&self.full(&join(split(path).0, "index.md")))?;
                &page
            }
        };
        if !markdown.contains("](./snapshot.html)") {
            return Ok(false);
        }
        let full = self.full(path);
        if self.store.kind(&full)? != Some(Kind::File) {
            return Ok(false);
        }
        let mut bytes = Vec::with_capacity(SIGNATURE.len());
        self.store
            .header_reader(&full)?
            .take(SIGNATURE.len() as u64)
            .read_to_end(&mut bytes)?;
        Ok(bytes == SIGNATURE)
    }

    // Work out the entire deletion first, including private article attachments. Unknown
    // files must survive even if someone kept other data inside their Markdown folder.
    fn deletion_plan(&self, root: &str, attachments: bool) -> Result<Vec<(String, Kind)>> {
        let mut pending = vec![(root.to_owned(), attachments)];
        let mut plan = vec![(self.full(root), Kind::Directory)];
        while let Some((folder, images)) = pending.pop() {
            let entries = self.store.checked_list(&self.full(&folder))?;
            let bundle = entries
                .iter()
                .any(|(n, k)| n == "index.md" && *k == Kind::File);
            // B162. Delete a restrictive policy only after all descendants.
            // The plan is reversed before execution.
            if let Some(filename) = self.folder_filename().filter(|name| {
                !images && entries.iter().any(|(n, k)| n == name && *k == Kind::File)
            }) {
                let index = self.full(&join(&folder, filename));
                self.engine.folder_visibility(&self.store.read(&index)?)?;
                plan.push((index, Kind::File));
            }
            for (name, kind) in entries {
                if !images && kind == Kind::File && self.is_folder_index(&name) {
                    continue;
                }
                validate(&name)?;
                let path = join(&folder, &name);
                if kind == Kind::Directory {
                    let owned = matches!(self.images, ImageLayout::Adjacent)
                        && (name.ends_with(".assets") || (bundle && name == "images"));
                    if !images && !owned {
                        self.check_directory(&path)?;
                    }
                    pending.push((path.clone(), images || owned));
                } else if !images && self.engine.article_name(&name) {
                    self.engine.path(&path, false)?;
                } else {
                    ensure!(
                        ((images || bundle)
                            && attachment_name(&name, self.info.profile == WorkspaceProfile::Innk))
                            || (bundle && !images && self.is_snapshot(&path, None)?),
                        "글이나 첨부 이미지 외의 파일이 있어 삭제하지 않았습니다. {path}"
                    );
                }
                plan.push((self.full(&path), kind));
            }
        }
        plan.reverse();
        Ok(plan)
    }

    pub fn remove_entry(&self, path: &str, directory: bool, revision: Option<&str>) -> Result<()> {
        ensure!(!self.uses_sections(), "등록된 Hugo 섹션 작업을 사용하세요.");
        self.check_independent_path(path)?;
        let plan = if directory {
            self.check_directory(path)?;
            self.deletion_plan(path, false)?
        } else {
            let (source, markdown) = self.check_revision(path, revision.unwrap_or_default())?;
            let mut plan = vec![];
            // B88. An innk bundle owns its images/ folder just as a single file owns .assets.
            if matches!(self.images, ImageLayout::Adjacent)
                && (split(path).1 != "index.md" || self.info.profile == WorkspaceProfile::Innk)
            {
                let folder = join(split(path).0, &assets(path));
                if self.store.kind(&self.full(&folder))?.is_some() {
                    plan = self.deletion_plan(&folder, true)?;
                }
            }
            if split(path).1 == "index.md" {
                let page = join(split(path).0, "snapshot.html");
                if self.is_snapshot(&page, Some(&markdown))? {
                    plan.push((self.full(&page), Kind::File));
                }
            }
            plan.insert(0, (source, Kind::File));
            plan
        };
        for (path, kind) in plan {
            self.store.remove(&path, kind)?;
            self.cache().forget(&path);
        }
        self.forget_images(path, directory);
        Ok(())
    }
}
