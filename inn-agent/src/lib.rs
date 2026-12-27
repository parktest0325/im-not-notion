//! CMS-20 · B53. Shared wire format for the editor and the standalone blog helper.
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod folder;
pub mod frontmatter;
pub mod inventory;
pub mod search;

// B192. Only regular files and directories may be traversed. Other entries
// are still significant when the name belongs to a folder policy.
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum EntryKind {
    File,
    Directory,
    Other,
}

pub const PROTOCOL: u32 = 1;
pub const MAX_MESSAGE: u64 = 64 * 1024 * 1024;

// Only portable, relative workspace paths are accepted on both ends.
pub fn validate(path: &str) -> Result<()> {
    for part in path.split('/') {
        ensure!(
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with([' ', '.'])
                && !part.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
                && !part.chars().any(char::is_control),
            "올바른 상대경로를 입력하세요. 예) rust/start.md"
        );
        let stem = part
            .split('.')
            .next()
            .unwrap()
            .trim_end()
            .to_ascii_uppercase();
        let numbered_device = stem.len() == 4
            && (stem.starts_with("LPT") || stem.starts_with("COM"))
            && stem.as_bytes()[3].is_ascii_digit();
        ensure!(
            !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") && !numbered_device,
            "예약된 파일명입니다."
        );
    }
    Ok(())
}

/// Half-open byte offsets in the original UTF-8 file, including BOM and CRLF.
/// No paths, shell arguments or unchanged text are embedded in a hunk.
pub type Edit = (u32, u32, String);

#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Hello,
    Hash {
        path: String,
    },
    Patch {
        path: String,
        base: String,
        target: String,
        edits: Vec<Edit>,
    },
    CopyImages {
        directory: String,
        post: String,
        sources: Vec<String>,
    },
    // B69. Only direct Markdown children, no article text.
    Publications {
        directory: String,
        #[serde(default)]
        include_protection: bool,
        // B168. Only the siblings the editor is displaying. Empty keeps the old wire format.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        folders: Vec<String>,
    },
    // B192. One read-only subtree query, including a registered Hugo mirror.
    FolderInventory {
        directory: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hidden: Option<String>,
        innk: bool,
    },
    Tree {
        directory: String,
        sections: Vec<String>,
        depth: u8,
    },
    Search {
        directory: String,
        query: String,
        tags: Vec<String>,
        all: bool,
        innk: bool,
    },
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    Ready {
        protocol: u32,
    },
    Revision {
        revision: String,
    },
    Matches {
        matches: Vec<search::Hit>,
    },
    Tree {
        entries: Vec<TreeEntry>,
    },
    Publications {
        entries: std::collections::BTreeMap<String, frontmatter::Publication>,
    },
    PostStates {
        entries: std::collections::BTreeMap<String, frontmatter::PostState>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folder_order: Option<Vec<String>>,
    },
    FolderInventory {
        inventory: inventory::Inventory,
    },
    Copied {
        names: Vec<Option<String>>,
    },
    Conflict,
    Invalid,
    Failed,
}

/// A registered Hugo section needs only the path and its sorting fields.
#[derive(Serialize, Deserialize, Debug)]
pub struct TreeEntry {
    pub path: String,
    pub directory: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

pub fn revision(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

pub fn apply(base: &str, edits: &[Edit]) -> Result<String> {
    let mut next = String::with_capacity(base.len());
    let mut at = 0;
    for (from, to, insert) in edits {
        let (from, to) = (*from as usize, *to as usize);
        ensure!(
            from <= to && base.is_char_boundary(to),
            "잘못된 변경 범위입니다."
        );
        next.push_str(
            base.get(at..from)
                .context("변경 범위가 겹치거나 잘못되었습니다.")?,
        );
        next.push_str(insert);
        at = to;
    }
    next.push_str(&base[at..]);
    Ok(next)
}

// Direct Rust saves and editor-generated metadata can lack a CodeMirror change set.
// Trim matching prefixes and suffixes on UTF-8 boundaries, including very long lines.
pub fn difference(old: &str, new: &str) -> Result<Vec<Edit>> {
    if old == new {
        return Ok(Vec::new());
    }
    let mut prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let mut suffix = old[prefix..]
        .bytes()
        .rev()
        .zip(new[prefix..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix) {
        suffix -= 1;
    }
    Ok(vec![(
        prefix.try_into()?,
        (old.len() - suffix).try_into()?,
        new[prefix..new.len() - suffix].to_owned(),
    )])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b53_offsets_are_ordered_utf8_bytes_in_the_unmodified_file() {
        let base = "가\r\n🚀b!";
        assert_eq!(
            apply(
                base,
                &[(0, 3, "A".into()), (5, 9, "🌟".into()), (10, 11, "".into())]
            )
            .unwrap(),
            "A\r\n🌟b"
        );
        for edits in [
            vec![(1, 3, "bad".into())],
            vec![(0, 2, "".into())],
            vec![(3, 0, "".into())],
            vec![(3, 90, "".into())],
            vec![(0, 5, "".into()), (3, 5, "".into())],
        ] {
            assert!(apply(base, &edits).is_err());
        }
    }

    #[test]
    fn b53_generated_edits_keep_shared_unicode_and_final_newlines() -> Result<()> {
        for (old, new) in [
            ("", "한글"),
            ("abc", ""),
            ("a🚀", "a🚁"),
            ("😊", "😁"),
            ("\u{feff}한글\r\n", "\u{feff}한글\r\n추가\r\n"),
            ("가나", "가나다"),
            ("same", "same"),
            ("abc\n", "abc"),
        ] {
            assert_eq!(apply(old, &difference(old, new)?)?, new);
        }
        Ok(())
    }
}
