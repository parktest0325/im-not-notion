//! CMS-08, B43. Image synchronization for registered Hugo sites only.
use super::{get_file, mkdir_recursive, sftp_and_config, HugoConfig, Workspace, WorkspaceDocument};
use anyhow::{bail, ensure, Result};
use im_not_notion::{
    sftp_file::write_checked,
    workspace::links::{decode_path, encode_path, image_spans, rewrite_images},
};
use indexmap::IndexSet;
use inn_agent::{apply, Edit};
use ssh2::Sftp;
use std::{
    io::{Read, Write},
    path::Path,
};
use uuid::Uuid;

/// 이미지 절대경로: {base_path}/{image_path}/{rel}
pub(super) fn image_abs(config: &HugoConfig, rel: &str) -> String {
    format!(
        "{}/{}/{}",
        config.base_path.trim_end_matches('/'),
        im_not_notion::workspace::hugo_image_dir(&config.image_path),
        rel.trim_start_matches('/')
    )
}

/// 경로에서 섹션 접두사를 제거하여 legacy 경로 반환
/// e.g. "/posts/my-post/_index.md" → Some("my-post/_index.md")
fn strip_section_prefix<'a>(config: &HugoConfig, rel: &'a str) -> Option<&'a str> {
    let clean = rel.trim_start_matches('/');
    for section in &config.content_paths {
        let prefix = format!("{}/", section);
        if clean.starts_with(&prefix) {
            return Some(&clean[prefix.len()..]);
        }
    }
    None
}

// Locate the current section path first, then try the former sectionless layout.
pub(super) fn find_image_dir(
    sftp: &Sftp,
    config: &HugoConfig,
    rel: &str,
) -> Result<Option<String>> {
    for candidate in [Some(rel), strip_section_prefix(config, rel)]
        .into_iter()
        .flatten()
    {
        let path = image_abs(config, candidate);
        if super::exists(sftp, &path)? {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// SFTP로 폴더 내 모든 .md 파일의 절대경로를 재귀 수집.
/// ssh2의 readdir가 반환하는 PathBuf는 Windows에서 '\'로 join되므로
/// 파일명만 취해 항상 '/'로 다시 조립한다.
fn find_md_files_recursive(sftp: &Sftp, dir: &str) -> Result<Vec<String>> {
    let mut result = Vec::new();
    let entries = sftp.readdir(Path::new(dir))?;
    for (child_path, stat) in entries {
        let Some(name) = child_path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let child = format!("{}/{}", dir.trim_end_matches('/'), name);
        if stat.is_dir() {
            result.extend(find_md_files_recursive(sftp, &child)?);
        } else if name.ends_with(".md") {
            result.push(child);
        }
    }
    Ok(result)
}

fn local_ref(url: &str) -> Option<(String, &str)> {
    let (raw, suffix) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
    let raw = raw
        .strip_prefix('/')
        .or_else(|| raw.strip_prefix("./"))
        .unwrap_or(raw);
    Some((decode_path(raw).ok()?, suffix))
}

// Interpret the original and legacy prefixes in a single pass over the original document.
fn rebase_images(content: &str, old: &str, legacy: Option<&str>, new: &str) -> String {
    rewrite_images(content, |url| {
        let (path, suffix) = local_ref(url)?;
        for prefix in [Some(old), legacy].into_iter().flatten() {
            if let Some(rest) = path.strip_prefix(prefix) {
                if rest.starts_with('/') {
                    return Some(format!("/{}{suffix}", encode_path(&format!("{new}{rest}"))));
                }
            }
        }
        None
    })
}

pub(super) fn sync_images_on_move(
    workspace: &Workspace,
    sftp: &Sftp,
    config: &HugoConfig,
    src: &str,
    dst: &str,
) -> Result<()> {
    let old = src.trim_start_matches('/');
    let new = dst.trim_start_matches('/');
    let legacy = strip_section_prefix(config, src);
    let content = config.content_abs(dst);
    let hidden = config.hidden_abs(dst);
    let mut roots = vec![(content, config.content_abs(""))];
    if !config.hidden_path.trim_matches('/').is_empty() {
        roots.push((hidden, config.hidden_abs("")));
    }
    let mut files = Vec::new();
    for (folder, base) in roots {
        match sftp.stat(Path::new(&folder)) {
            Ok(stat) if stat.is_dir() => {
                for file in find_md_files_recursive(sftp, &folder)? {
                    let relative = file
                        .strip_prefix(&base)
                        .expect("under content root")
                        .to_owned();
                    files.push((file, relative));
                }
            }
            Ok(_) if folder.ends_with(".md") => files.push((folder, dst.to_owned())),
            Ok(_) => {}
            Err(e) if matches!(e.code(), ssh2::ErrorCode::SFTP(2 | 10)) => {}
            Err(e) => return Err(e.into()),
        }
    }
    files.sort();
    // The caller moves the directories back on error. Restore the references first.
    let mut written: Vec<(String, String, String)> = Vec::new();
    for (file, relative) in files {
        let update = || -> Result<Option<(String, String)>> {
            let path = Path::new(&file);
            let initial = get_file(sftp, path)?;
            let rebased = rebase_images(&initial, old, legacy, new);
            let edits = sync_images(workspace, sftp, config, &relative, &rebased)?;
            let updated = apply(&rebased, &edits)?;
            if updated == initial {
                return Ok(None);
            }
            write_checked(sftp, path, updated.as_bytes(), Some(&initial), 0o644)?;
            Ok(Some((initial, updated)))
        };
        match update() {
            Ok(Some((initial, updated))) => written.push((file, initial, updated)),
            Ok(None) => (),
            Err(error) => {
                let mut failed = vec![];
                for (path, initial, updated) in written.iter().rev() {
                    if write_checked(
                        sftp,
                        Path::new(path),
                        initial.as_bytes(),
                        Some(updated),
                        0o644,
                    )
                    .is_err()
                    {
                        failed.push(path.as_str());
                    }
                }
                if !failed.is_empty() {
                    return Err(
                        error.context(format!("이미지 참조 복구 실패: {}", failed.join(", ")))
                    );
                }
                return Err(error);
            }
        }
    }
    Ok(())
}

/// SFTP 파일 내용을 바이트로 읽기
fn read_file_bytes(sftp: &Sftp, path: &Path) -> Result<Vec<u8>> {
    let mut file = sftp.open(path)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    Ok(data)
}

/// 해시 비교 복사: 대상에 이미 동일 파일이 있으면 스킵, 다르면 새 이름으로 복사
enum CopyResult {
    Copied,          // dst 없었음 → 복사 완료
    Skipped,         // dst 존재 + 내용 동일 → 복사 스킵
    Renamed(String), // dst 존재 + 내용 다름 → 새 이름으로 복사
}

fn copy_file_checked(sftp: &Sftp, src: &Path, dst: &Path) -> Result<CopyResult> {
    let src_data = read_file_bytes(sftp, src)?;

    if sftp.stat(dst).is_ok() {
        // 대상 파일 존재 → 바이트 비교
        if let Ok(dst_data) = read_file_bytes(sftp, dst) {
            if src_data == dst_data {
                return Ok(CopyResult::Skipped);
            }
        }
        // 내용이 다름 → 새 UUID 이름 생성
        let id = Uuid::new_v4().simple().to_string();
        let new_name = match dst.extension().and_then(|ext| ext.to_str()) {
            Some(ext) => format!("{id}.{ext}"),
            None => id,
        };
        // 원격 경로는 '/'로 조립 (Windows의 PathBuf::join은 '\'를 넣는다)
        let dst_str = dst.to_string_lossy();
        let parent_str = dst_str.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        let new_dst_str = format!("{}/{}", parent_str, new_name);
        let new_dst = Path::new(&new_dst_str);
        mkdir_recursive(sftp, Path::new(parent_str))?;
        let mut dst_file = sftp.create(new_dst)?;
        dst_file.write_all(&src_data)?;
        return Ok(CopyResult::Renamed(new_name));
    }

    // 대상 없음 → 일반 복사
    if let Some(parent) = dst.parent() {
        mkdir_recursive(sftp, parent)?;
    }
    let mut dst_file = sftp.create(dst)?;
    dst_file.write_all(&src_data)?;
    Ok(CopyResult::Copied)
}

/// URL에서 파일명 생성 (sha2 해시 12자 + 확장자)
fn generate_url_filename(url: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(url.as_bytes());
    let hex: String = hash.iter().take(6).map(|b| format!("{:02x}", b)).collect();

    // URL에서 확장자 추출
    let path_part = url.split(['?', '#']).next().unwrap_or(url);
    let ext = Path::new(path_part)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if !ext.is_empty() && ext.len() <= 5 && ext.bytes().all(|c| c.is_ascii_alphanumeric()) {
        format!("{}.{}", hex, ext)
    } else {
        hex.to_string()
    }
}

/// URL에서 이미지를 다운로드하여 SFTP로 업로드
fn download_url_to_sftp(sftp: &Sftp, url: &str, dst: &Path) -> Result<()> {
    let resp = ureq::get(url)
        .call()
        .map_err(|e| anyhow::anyhow!("Download failed: {}", e))?;

    let mut data = Vec::new();
    resp.into_reader().read_to_end(&mut data)?;

    if data.is_empty() {
        bail!("Downloaded empty content from {}", url);
    }

    if let Some(parent) = dst.parent() {
        mkdir_recursive(sftp, parent)?;
    }
    let mut dst_file = sftp.create(dst)?;
    dst_file.write_all(&data)?;
    Ok(())
}

// Leave unresolved images unchanged. Both paste and manual save use this same policy.
fn copy_local(sftp: &Sftp, config: &HugoConfig, post: &str, source: &str) -> Result<String> {
    let name = source.rsplit('/').next().unwrap();
    let src = image_abs(config, source);
    let dst = image_abs(config, &format!("{post}/{name}"));
    if sftp.stat(Path::new(&src)).is_err() {
        // A previous move may already have put the file in the destination.
        sftp.stat(Path::new(&dst))?;
    } else if let CopyResult::Renamed(new) =
        copy_file_checked(sftp, Path::new(&src), Path::new(&dst))?
    {
        return Ok(new);
    }
    Ok(name.to_owned())
}

fn copy_external(sftp: &Sftp, config: &HugoConfig, post: &str, url: &str) -> Result<String> {
    let name = generate_url_filename(url);
    let dst = image_abs(config, &format!("{post}/{name}"));
    if sftp.stat(Path::new(&dst)).is_err() {
        download_url_to_sftp(sftp, url, Path::new(&dst))?;
    }
    Ok(name)
}

// B43, B53. Parse destinations once, preserving all other bytes. Each local image
// is copied once per document even when multiple links use different fragments.
fn sync_refs(
    file_path: &str,
    content: &str,
    local: impl FnOnce(&str, &[String]) -> Result<Vec<Option<String>>>,
    mut download: impl FnMut(&str, &str) -> Result<String>,
) -> Result<Vec<Edit>> {
    let post = file_path.trim_start_matches('/');
    let prefix = format!("{post}/");
    let mut sources = IndexSet::new();
    let mut urls = IndexSet::new();
    let mut refs = Vec::new();
    for span in image_spans(content) {
        let url = &content[span.clone()];
        let external = url.starts_with("https://") || url.starts_with("http://");
        let (index, suffix) = if external {
            let (base, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
            (urls.insert_full(base).0, fragment)
        } else {
            let Some((source, suffix)) = local_ref(url) else {
                continue;
            };
            if source.starts_with(&prefix) {
                continue;
            }
            (sources.insert_full(source).0, suffix)
        };
        refs.push((span, external, index, suffix));
    }
    let sources: Vec<_> = sources.into_iter().collect();
    let copied = if sources.is_empty() {
        Vec::new()
    } else {
        local(post, &sources)?
    };
    ensure!(
        copied.len() == sources.len(),
        "이미지 복사 결과 수가 일치하지 않습니다."
    );
    let downloaded: Vec<_> = urls
        .into_iter()
        .map(|url| download(post, url).ok())
        .collect();
    let mut edits = Vec::new();
    for (span, external, index, suffix) in refs {
        let names = if external { &downloaded } else { &copied };
        if let Some(name) = &names[index] {
            let dest = encode_path(&format!("{prefix}{name}"));
            edits.push((
                span.start.try_into()?,
                span.end.try_into()?,
                format!("/{dest}{suffix}"),
            ));
        }
    }
    Ok(edits)
}

fn sync_images(
    workspace: &Workspace,
    sftp: &Sftp,
    config: &HugoConfig,
    file_path: &str,
    content: &str,
) -> Result<Vec<Edit>> {
    sync_refs(
        file_path,
        content,
        |post, sources| {
            Ok(workspace
                .copy_hugo_images(post, sources)?
                .unwrap_or_else(|| {
                    sources
                        .iter()
                        .map(|src| copy_local(sftp, config, post, src).ok())
                        .collect()
                }))
        },
        |post, url| copy_external(sftp, config, post, url),
    )
}

// B53. Reuse the last confirmed revision for generated Hugo link edits as well.
pub(super) fn sync_images_on_save(
    sftp: &Sftp,
    config: &HugoConfig,
    workspace: &Workspace,
    document: &WorkspaceDocument,
) -> Result<()> {
    let edits = sync_images(workspace, sftp, config, &document.path, &document.text)?;
    if !edits.is_empty() {
        workspace.save_edits(&document.path, &document.revision, edits)?;
    }
    Ok(())
}

pub fn sync_pasted_refs(
    workspace: &Workspace,
    file_path: &str,
    pasted_text: &str,
) -> Result<String> {
    ensure!(
        workspace.info.capabilities.sync_images,
        "이미지 동기화를 지원하지 않는 연결입니다."
    );
    if !file_path.ends_with(".md") {
        return Ok(pasted_text.to_owned());
    }
    let (sftp, config) = sftp_and_config()?;
    let edits = sync_images(workspace, &sftp, &config, file_path, pasted_text)?;
    apply(pasted_text, &edits)
}

#[cfg(test)]
mod tests {
    use super::*;

    // CMS-08, B43. Both Hugo directory forms and encoded names can occur in one article.
    #[test]
    fn moved_refs_preserve_fragments_titles_and_code_examples() {
        let body = "![a](/blog/old%20one.md/x.png#center \"Title\")\r\n\r\n<img src='/old%20one.md/y.jpg'>\r\n\r\n![b][img]\r\n\r\n[img]: </blog/old%20one.md/z.png?size=4>\r\n";
        let examples = "\r\n[link](/blog/old%20one.md/a.png)\r\n\r\n~~~md\r\n![a](/blog/old%20one.md/x.png)\r\n~~~\r\n\r\n![other](/blog/old%20one.md2/a.png)\r\n";
        let expected = body
            .replace("blog/old%20one.md/", "blog/new%23.md/")
            .replace("/old%20one.md/", "/blog/new%23.md/");
        let text = format!("{body}{examples}");
        assert_eq!(
            rebase_images(&text, "blog/old one.md", Some("old one.md"), "blog/new#.md"),
            format!("{expected}{examples}")
        );
    }

    #[test]
    fn paste_and_save_deduplicate_copies_and_ignore_non_images() {
        let text = "---\ntitle: '![a](/old/x.png)'\n---\n\n![own](/blog/my%20post.md/pic.png)\n\n![one](/old/a%20b.jpg#center)\n\n<img data-src=\"/old/lazy.png\" src=\"/old/a%20b.jpg#right\">\n\n![missing](/old/gone.png)\n\n![web](https://example.org/test.png?v=1#wide)\n\n[link](/old/x.png)\n\n~~~md\n![a](/old/x.png)\n~~~\n";
        let edits = sync_refs(
            "blog/my post.md",
            text,
            |post, sources| {
                assert_eq!(post, "blog/my post.md");
                assert_eq!(sources, &["old/a b.jpg", "old/gone.png"]);
                Ok(vec![Some("new name.jpg".to_owned()), None])
            },
            |post, url| {
                assert_eq!(post, "blog/my post.md");
                assert_eq!(url, "https://example.org/test.png?v=1");
                Ok("downloaded.png".into())
            },
        )
        .unwrap();
        assert_eq!(edits.len(), 3);
        let result = apply(text, &edits).unwrap();
        assert_eq!(
            result,
            text.replace("/old/a%20b.jpg", "/blog/my%20post.md/new%20name.jpg")
                .replace(
                    "https://example.org/test.png?v=1",
                    "/blog/my%20post.md/downloaded.png"
                )
        );
    }
}
