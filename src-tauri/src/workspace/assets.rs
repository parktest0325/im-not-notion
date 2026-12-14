//! CMS-08, B43, B58. Resolve preview and upload through the same site-specific image layout.
use super::{
    links::{decode_path, encode_path},
    profile::{assets, ImageLayout},
    store::{join, split, Kind},
    Workspace,
};
use anyhow::{bail, ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::ImageFormat;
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

    // Only the editor reads these files. The blog does not expose an image route.
    pub fn image(&self, path: &str, link: &str) -> Result<String> {
        ensure!(
            self.store.kind(&self.source(path)?)? == Some(Kind::File),
            "글 파일이 없습니다."
        );
        let bytes = self.store.bytes(&self.image_file(path, link)?)?;
        let (_, mime) = image_format(&bytes)?;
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
        self.store
            .write(&self.image_file(path, &link)?, bytes, None)?;
        Ok(link)
    }
}
