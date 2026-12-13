//! CMS-08, B43. Post-relative assets and site-wide Hugo static files have different lifetimes.
use super::{
    profile::assets,
    store::{join, split, validate, Kind},
    Workspace, WorkspaceDocument,
};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::ImageFormat;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use uuid::Uuid;

fn encoded(name: &str) -> String {
    const PATH: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'/');
    utf8_percent_encode(name, PATH).to_string()
}

// Collect byte offsets from the Markdown parser. A global replacement also changes
// code samples and front matter, and normalizing the AST would rewrite unrelated text.
fn change_links(text: &str, old: &str, new: &str) -> String {
    use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};
    use std::collections::BTreeSet;

    if old == new {
        return text.to_owned();
    }
    let body = text.trim_start_matches('\u{feff}');
    let bom = text.len() - body.len();
    let parser = Parser::new_ext(
        body,
        Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
            | Options::ENABLE_TABLES
            | Options::ENABLE_FOOTNOTES,
    );
    let mut edits = BTreeSet::new();
    let mut record = |range: std::ops::Range<usize>, delimiter: &str, url: &str| {
        let url = url.strip_prefix("./").unwrap_or(url);
        let Some((folder, _)) = url.split_once('/') else {
            return;
        };
        if percent_encoding::percent_decode_str(folder)
            .decode_utf8()
            .as_deref()
            != Ok(old)
        {
            return;
        }
        let raw = &body[range.clone()];
        for (pos, mark) in raw.match_indices(delimiter) {
            let start = raw[pos + mark.len()..].trim_start();
            let start = start.strip_prefix('<').unwrap_or(start);
            let start = start.strip_prefix("./").unwrap_or(start);
            if start.starts_with(folder) && start[folder.len()..].starts_with('/') {
                let offset = bom + range.end - start.len();
                edits.insert((offset, offset + folder.len()));
                break;
            }
        }
    };
    for (_, def) in parser.reference_definitions().iter() {
        record(def.span.clone(), "]:", &def.dest);
    }
    for (event, range) in parser.into_offset_iter() {
        if let Event::Start(
            Tag::Image {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }
            | Tag::Link {
                link_type: LinkType::Inline,
                dest_url,
                ..
            },
        ) = event
        {
            record(range, "](", &dest_url);
        }
    }
    let mut result = text.to_owned();
    let next = encoded(new);
    for (from, to) in edits.into_iter().rev() {
        result.replace_range(from..to, &next);
    }
    result
}

impl Workspace {
    // This IPC is local to the authoring app. No image route is added to the blog server.
    pub fn image(&self, path: &str, link: &str) -> Result<String> {
        let source = self.source(path)?;
        ensure!(
            self.store.kind(&source)? == Some(Kind::File),
            "글 파일이 없습니다."
        );
        let raw = link.split(['#', '?']).next().unwrap_or_default();
        let decoded = percent_encoding::percent_decode_str(raw).decode_utf8()?;
        let name = decoded.strip_prefix("./").unwrap_or(&decoded);
        let file = if let Some(dir) = &self.static_dir {
            let relative = name.strip_prefix('/').unwrap_or(name);
            validate(relative)?;
            join(dir, relative)
        } else {
            self.info.profile.validate_image(path, name)?;
            self.full(&join(split(path).0, name))
        };
        let bytes = self.store.bytes(&file)?;
        let mime = match image::guess_format(&bytes)? {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpeg",
            ImageFormat::WebP => "webp",
            ImageFormat::Gif => "gif",
            _ => bail!("미리보기를 지원하지 않는 이미지입니다."),
        };
        Ok(format!(
            "data:image/{mime};base64,{}",
            STANDARD.encode(bytes)
        ))
    }

    pub fn attach(&self, path: &str, revision: &str, bytes: &[u8]) -> Result<String> {
        self.check_revision(path, revision)?;
        let ext = match image::guess_format(bytes)? {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Gif => "gif",
            ImageFormat::WebP => "webp",
            _ => bail!("PNG, JPEG, GIF, WebP 이미지를 선택하세요."),
        };
        let name = format!("{}.{ext}", Uuid::new_v4());
        let (destination, link) = if let Some(static_dir) = &self.static_dir {
            // The URL stays valid when moving a Hugo post to another section.
            let relative = if self.info.hugo_tools {
                format!("{path}/{name}")
            } else {
                format!("blog/{name}")
            };
            (join(static_dir, &relative), format!("/{relative}"))
        } else {
            let relative = join(&assets(path), &name);
            (
                self.full(&join(split(path).0, &relative)),
                encoded(&relative),
            )
        };
        self.store.write(&destination, bytes, None)?;
        Ok(link)
    }

    fn check_bundle(&self, folder: &str) -> Result<()> {
        let mut stack = vec![folder.to_string()];
        while let Some(dir) = stack.pop() {
            for (name, kind) in self.store.list(&dir)? {
                if kind == Kind::Directory {
                    stack.push(join(&dir, &name));
                } else {
                    ensure!(
                        !name.ends_with(".md") || (dir == folder && name == "index.md"),
                        "다른 글이 들어 있는 폴더를 한 글과 함께 이동할 수 없습니다."
                    );
                }
            }
        }
        Ok(())
    }

    pub fn move_post(&self, path: &str, revision: &str, dest: &str) -> Result<WorkspaceDocument> {
        ensure!(
            !self.info.hugo_tools,
            "서버의 Hugo 메뉴에서 글을 이동하세요."
        );
        let (src, current) = self.check_revision(path, revision)?;
        self.check_new_path(dest)?;
        self.info.profile.validate_move(path, dest)?;
        let (dir, name) = split(path);
        let (target, next) = split(dest);
        let dst = self.full(dest);
        let mut updated = current.text.clone();

        if name == "index.md" || next == "index.md" {
            ensure!(
                name == next && !dir.is_empty() && !target.is_empty(),
                "묶음 글은 다른 폴더의 index.md로 옮겨 주세요."
            );
            ensure!(
                !target.starts_with(&format!("{dir}/")),
                "자기 폴더 아래로 이동할 수 없습니다."
            );
            self.check_bundle(&self.full(dir))?;
            self.store.rename(&self.full(dir), &self.full(target))?;
        } else {
            let mut moved = None;
            if self.static_dir.is_none() {
                let before = self.full(&join(dir, &assets(path)));
                let after = self.full(&join(target, &assets(dest)));
                self.store.vacant(&after)?;
                if let Some(kind) = self.store.kind(&before)? {
                    ensure!(kind == Kind::Directory, "첨부 폴더를 확인하세요.");
                    updated = change_links(&current.text, &assets(path), &assets(dest));
                    self.store.rename(&before, &after)?;
                    moved = Some((before, after));
                }
            }
            let result = self.store.rename(&src, &dst).and_then(|()| {
                if current.text != updated {
                    if let Err(error) =
                        self.store
                            .write(&dst, updated.as_bytes(), Some(&current.text))
                    {
                        self.store
                            .rename(&dst, &src)
                            .context("원래 글 위치를 복구하지 못했습니다.")?;
                        return Err(error);
                    }
                }
                Ok(())
            });
            if let Err(error) = result {
                if let Some((before, after)) = moved {
                    self.store
                        .rename(&after, &before)
                        .context("원래 첨부 위치를 복구하지 못했습니다.")?;
                }
                return Err(error);
            }
        }
        Ok(WorkspaceDocument::new(dest, updated))
    }
}
