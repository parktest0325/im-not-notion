//! CMS-08, B43. Move one article, preserving its original text if a later step fails.
use super::{
    links::change_links,
    profile::{assets, ImageLayout},
    store::{join, split, Kind},
    Workspace, WorkspaceDocument,
};
use anyhow::{ensure, Context, Result};

impl Workspace {
    pub fn move_post(&self, path: &str, revision: &str, dest: &str) -> Result<WorkspaceDocument> {
        ensure!(
            !self.info.hugo_tools,
            "서버의 Hugo 메뉴에서 글을 이동하세요."
        );
        let (source, current) = self.check_revision(path, revision)?;
        self.check_new_path(dest)?;
        self.info.profile.validate_move(path, dest)?;

        let (dir, name) = split(path);
        let (target, next) = split(dest);
        let text = match (name, next) {
            ("index.md", "index.md") => {
                self.move_bundle(dir, target)?;
                current.text
            }
            ("index.md", _) | (_, "index.md") => {
                anyhow::bail!("묶음 글은 다른 폴더의 index.md로 옮겨 주세요.")
            }
            _ => self.move_single(&source, current, dest)?,
        };
        Ok(WorkspaceDocument::new(dest, text))
    }

    // A bundle may contain its own index. A .assets directory must not contain any articles.
    fn check_articles(&self, folder: &str, bundle: bool) -> Result<()> {
        let mut stack = vec![folder.to_string()];
        while let Some(dir) = stack.pop() {
            for (name, kind) in self.store.list(&dir)? {
                if kind == Kind::Directory {
                    stack.push(join(&dir, &name));
                } else {
                    ensure!(
                        !name.ends_with(".md") || (bundle && dir == folder && name == "index.md"),
                        "다른 글이 들어 있는 폴더를 한 글과 함께 이동할 수 없습니다."
                    );
                }
            }
        }
        Ok(())
    }

    fn move_bundle(&self, dir: &str, target: &str) -> Result<()> {
        ensure!(
            !dir.is_empty() && !target.is_empty(),
            "콘텐츠 최상위 폴더는 이동할 수 없습니다."
        );
        ensure!(
            !target.starts_with(&format!("{dir}/")),
            "자기 폴더 아래로 이동할 수 없습니다."
        );
        let folder = self.full(dir);
        self.check_articles(&folder, true)?;
        self.store.rename(&folder, &self.full(target))
    }

    fn move_single(&self, source: &str, current: WorkspaceDocument, dest: &str) -> Result<String> {
        let dst = self.full(dest);
        let path = &current.path;
        if matches!(self.images, ImageLayout::Adjacent) {
            let old = assets(path);
            let new = assets(dest);
            let before = self.full(&join(split(path).0, &old));
            let after = self.full(&join(split(dest).0, &new));
            self.store.vacant(&after)?;
            if let Some(kind) = self.store.kind(&before)? {
                ensure!(kind == Kind::Directory, "첨부 폴더를 확인하세요.");
                ensure!(
                    !dst.starts_with(&format!("{before}/")),
                    "첨부 폴더 아래로 이동할 수 없습니다."
                );
                self.check_articles(&before, false)?;
                let updated = change_links(&current.text, &old, &new);
                self.store.rename(&before, &after)?;
                if let Err(error) = self.move_and_update(source, &dst, &current.text, &updated) {
                    self.store
                        .rename(&after, &before)
                        .context("원래 첨부 위치를 복구하지 못했습니다.")?;
                    return Err(error);
                }
                return Ok(updated);
            }
        }
        // Shared Hugo static files and posts without attachments need only one rename.
        self.store.rename(source, &dst)?;
        Ok(current.text)
    }

    fn move_and_update(&self, src: &str, dst: &str, original: &str, updated: &str) -> Result<()> {
        self.store.rename(src, dst)?;
        if original == updated {
            return Ok(());
        }
        if let Err(error) = self.store.write(dst, updated.as_bytes(), Some(original)) {
            self.store
                .rename(dst, src)
                .context("원래 글 위치를 복구하지 못했습니다.")?;
            return Err(error);
        }
        Ok(())
    }
}
