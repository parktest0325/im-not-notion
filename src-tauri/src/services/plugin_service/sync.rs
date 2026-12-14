//! B71. Compare only portable plugin files, and verify both sides when applying a decision.
use super::{install_plugin, list_all_plugins, pull_plugin, PluginSite};
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) fn compute_local_hash(base: &Path) -> Result<String> {
    const TEXT: &[&str] = &[
        "py", "sh", "json", "toml", "txt", "md", "yaml", "yml", "js", "ts", "css", "html", "xml",
        "svg", "csv", "ini", "cfg", "conf", "sql", "rs",
    ];
    let mut entries = vec![];
    for entry in walkdir::WalkDir::new(base)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| {
            !e.file_name().to_string_lossy().starts_with('.') && e.file_name() != "__pycache__"
        })
    {
        let entry = entry?;
        let kind = entry.file_type();
        ensure!(
            !entry.path_is_symlink() && (kind.is_file() || kind.is_dir()),
            "플러그인 링크와 특수 파일은 동기화할 수 없습니다."
        );
        if kind.is_dir() {
            continue;
        }
        let name = entry
            .path()
            .strip_prefix(base)?
            .to_str()
            .context("파일 이름을 확인하세요.")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        ensure!(
            !name.contains(['\n', '\r', '\\']),
            "파일 이름을 확인하세요."
        );
        let bytes = std::fs::read(entry.path())?;
        let ext = entry
            .path()
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let normalized;
        let data = if TEXT.contains(&ext.as_str()) && !bytes.contains(&0) {
            if let Ok(text) = std::str::from_utf8(&bytes) {
                normalized = text.replace("\r\n", "\n");
                normalized.as_bytes()
            } else {
                &bytes[..]
            }
        } else {
            &bytes[..]
        };
        entries.push(format!("{:x}  ./{name}\n", Sha256::digest(data)));
    }
    ensure!(!entries.is_empty(), "플러그인 폴더가 비었습니다.");
    entries.sort();
    Ok(format!("{:x}", Sha256::digest(entries.concat().as_bytes())))
}

// Missing and unreadable are different. An unreadable checkout must not authorize an overwrite.
pub(super) fn key(source: Option<&str>, target: Option<&str>) -> Option<String> {
    if [source, target]
        .into_iter()
        .flatten()
        .any(|h| h.len() != 64 || !h.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return None;
    }
    Some(format!("{}:{}", source.unwrap_or(""), target.unwrap_or("")))
}

pub(crate) fn synchronize(
    site: &PluginSite,
    local: &str,
    name: &str,
    expected: &str,
    upload: bool,
) -> Result<()> {
    ensure!(!local.is_empty(), "원본 폴더를 선택하세요.");
    let item = list_all_plugins(site, local, true)?
        .into_iter()
        .find(|plugin| plugin.manifest.name == name)
        .context("플러그인 목록을 다시 읽어 주세요.")?;
    ensure!(
        item.sync_key.as_deref() == Some(expected),
        "비교 후 파일이 바뀌었습니다. 다시 확인하세요."
    );
    ensure!(
        if upload { item.local } else { item.installed },
        "복사할 플러그인을 확인하세요."
    );
    if !upload && !item.local {
        ensure!(
            !Path::new(local).join(name).try_exists()?,
            "같은 이름의 다른 원본 폴더가 있습니다."
        );
    }
    if item.synced && item.installed && item.local {
        return Ok(());
    }
    if upload {
        install_plugin(site, local, name)
    } else {
        pull_plugin(site, local, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn b71_compare_canonicalizes_only_text_line_endings_and_never_private_state() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let path = root.join("예제.py");
        fs::write(&path, b"x\r\ny\r\n")?;
        let first = compute_local_hash(root)?;
        fs::write(&path, b"x\ny\n")?;
        fs::write(root.join(".disabled"), b"")?;
        fs::create_dir(root.join("__pycache__"))?;
        fs::write(root.join("__pycache__/other.py"), b"ignored")?;
        assert_eq!(first, compute_local_hash(root)?);
        fs::write(&path, b"x\ry\n")?;
        assert_ne!(first, compute_local_hash(root)?);
        fs::write(root.join("data.bin"), b"\r\n")?;
        let binary = compute_local_hash(root)?;
        fs::write(root.join("data.bin"), b"\n")?;
        assert_ne!(binary, compute_local_hash(root)?);
        assert!(key(Some(&first), None).is_some());
        assert!(key(Some(&first), Some("")).is_none());
        Ok(())
    }
}
