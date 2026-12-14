//! B43, B53. Copy existing Hugo images within a single configured asset folder.
use super::{digest, regular, resolve};
use anyhow::{ensure, Context, Result};
use inn_agent::{validate, Reply};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

fn destination(root: &Path, post: &str) -> Result<PathBuf> {
    let mut dir = root.to_owned();
    for part in post.split('/') {
        dir.push(part);
        if let Err(error) = fs::create_dir(&dir) {
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error.into());
            }
        }
        let meta = fs::symlink_metadata(&dir)?;
        ensure!(regular(&meta) && meta.is_dir(), "invalid image directory");
    }
    Ok(dir)
}

fn copy_one(root: &Path, post: &str, source: &str) -> Result<String> {
    validate(source)?;
    let name = source.rsplit('/').next().context("missing name")?;
    let ext = name.rsplit_once('.').context("missing extension")?.1;
    ensure!(
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "apng" | "avif" | "svg" | "ico"
        ),
        "unsupported image"
    );
    let current = resolve(root, &format!("{post}/{name}"), false)?;
    let Some(from) = resolve(root, source, false)? else {
        // A move may already have carried the original into this post's directory.
        ensure!(current.is_some(), "missing image");
        return Ok(name.into());
    };
    let mut target = name.to_owned();
    if let Some(existing) = current {
        let hash = digest(File::open(&from)?)?;
        if digest(File::open(existing)?)? == hash {
            return Ok(target);
        }
        // A retry uses the same name and never overwrites an unrelated image.
        target = format!("{hash}.{ext}");
        if let Some(copy) = resolve(root, &format!("{post}/{target}"), false)? {
            ensure!(digest(File::open(copy)?)? == hash, "name already taken");
            return Ok(target);
        }
    }
    let dir = destination(root, post)?;
    let mut input = File::open(from)?;
    let mut tmp = tempfile::Builder::new().prefix(".inn-").tempfile_in(&dir)?;
    io::copy(&mut input, &mut tmp)?;
    tmp.as_file()
        .set_permissions(input.metadata()?.permissions())?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(dir.join(&target))?;
    Ok(target)
}

pub(super) fn copy(
    root: &Path,
    directory: &str,
    post: &str,
    sources: Vec<String>,
) -> Result<Reply> {
    validate(post)?;
    ensure!(post.ends_with(".md"), "Markdown only");
    let assets = resolve(root, directory, true)?;
    // As with SFTP, a missing image leaves its link intact without losing other edits.
    let names = sources
        .iter()
        .map(|source| copy_one(assets.as_deref()?, post, source).ok())
        .collect();
    Ok(Reply::Copied { names })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b53_missing_duplicate_and_colliding_images_are_not_overwritten() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let post = "blog/post.md";
        fs::write(root.join("p.png"), b"first")?;
        assert_eq!(copy_one(root, post, "p.png")?, "p.png");
        assert_eq!(copy_one(root, post, "p.png")?, "p.png");
        fs::write(root.join("p.png"), b"second")?;
        let new = copy_one(root, post, "p.png")?;
        assert_ne!(new, "p.png");
        assert_eq!(new, copy_one(root, post, "p.png")?);
        let output = root.join(post);
        assert_eq!(fs::read(output.join("p.png"))?, b"first");
        assert_eq!(fs::read(output.join(new))?, b"second");
        assert!(copy_one(root, post, "gone.jpg").is_err());
        assert!(copy_one(root, post, "../p.png").is_err());
        assert!(copy_one(root, post, "config.toml").is_err());
        assert_eq!(fs::read_dir(output)?.count(), 2);
        Ok(())
    }
}
