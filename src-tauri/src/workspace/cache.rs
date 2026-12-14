//! B53. A bounded list of confirmed snapshots belongs to one opened workspace.
//! Keys are resolved file paths, including the hidden directory on a Hugo site.
use std::{collections::VecDeque, sync::Arc};

const MAX_FILES: usize = 32;
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub(super) struct Snapshot {
    pub revision: String,
    pub text: Arc<str>,
}

#[derive(Default)]
pub(super) struct Cache {
    entries: VecDeque<(String, Snapshot)>,
    bytes: usize,
}

impl Cache {
    pub fn get(&mut self, source: &str) -> Option<Snapshot> {
        let index = self.entries.iter().position(|(name, _)| name == source)?;
        let item = self.entries.remove(index)?;
        let result = item.1.clone();
        self.entries.push_front(item);
        Some(result)
    }

    // Moving a snapshot only changes its lookup key. Agent reads still verify the
    // destination hash, including when a post-move hook rewrote the document.
    pub fn relocate(&mut self, source: &str, dest: &str) {
        self.forget(dest);
        for (name, _) in &mut self.entries {
            if name == source
                || name
                    .strip_prefix(source)
                    .is_some_and(|s| s.starts_with('/'))
            {
                name.replace_range(..source.len(), dest);
            }
        }
    }

    pub fn forget(&mut self, source: &str) {
        self.entries.retain(|(name, value)| {
            if name == source
                || name
                    .strip_prefix(source)
                    .is_some_and(|suffix| suffix.starts_with('/'))
            {
                self.bytes -= value.text.len();
                false
            } else {
                true
            }
        });
    }

    pub fn remember(&mut self, source: &str, revision: &str, text: &str) {
        self.forget(source);
        if text.len() > MAX_BYTES {
            return;
        }
        while self.entries.len() >= MAX_FILES || self.bytes + text.len() > MAX_BYTES {
            let Some((_, old)) = self.entries.pop_back() else {
                break;
            };
            self.bytes -= old.text.len();
        }
        self.bytes += text.len();
        self.entries.push_front((
            source.to_owned(),
            Snapshot {
                revision: revision.to_owned(),
                text: text.into(),
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b53_eviction_uses_bytes_and_recency_and_forgets_only_the_selected_path() {
        let mut cache = Cache::default();
        for i in 0..MAX_FILES {
            cache.remember(&format!("a/{i}.md"), "hash", "한글");
        }
        assert_eq!(cache.bytes, 6 * MAX_FILES);
        cache.get("a/0.md").unwrap();
        cache.remember("aa/0.md", "first", "different");
        assert!(cache.get("a/1.md").is_none());
        assert!(cache.get("a/0.md").is_some());
        cache.relocate("a", "folder");
        assert!(cache.get("folder/0.md").is_some());
        assert!(cache.get("a/0.md").is_none());
        cache.forget("folder");
        assert_eq!(cache.entries.len(), 1);
        cache.remember("aa/0.md", "new", "x");
        assert_eq!(cache.bytes, 1);
        assert_eq!(cache.get("aa/0.md").unwrap().revision, "new");
        let large = "x".repeat(MAX_BYTES + 1);
        cache.remember("a.md", "max", &large[..MAX_BYTES]);
        assert!(cache.get("aa/0.md").is_none());
        assert_eq!(cache.bytes, MAX_BYTES);
        cache.remember("a.md", "too large", &large);
        assert!(cache.get("a.md").is_none());
        assert_eq!(cache.bytes, 0);
    }
}
