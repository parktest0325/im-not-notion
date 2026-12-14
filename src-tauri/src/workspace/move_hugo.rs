//! B58. A TOML Hugo site uses post-scoped static files, even for index.md.
//! Keep the original URL alive for other articles. Never move the shared static tree.
use super::{
    links::{encode_path, image_spans, local_ref},
    store::{join, Kind},
    Workspace,
};
use anyhow::{ensure, Result};
use std::collections::BTreeMap;

struct Update {
    destination: String,
    original: String,
    text: String,
}

#[derive(Default)]
pub(super) struct HugoMove {
    copies: BTreeMap<String, String>,
    updates: Vec<Update>,
}

impl HugoMove {
    pub fn add(
        &mut self,
        site: &Workspace,
        old: &str,
        new: &str,
        snapshot: Option<&str>,
    ) -> Result<()> {
        let Some(root) = site.static_dir() else {
            return Ok(());
        };
        if site.store.kind(&join(root, old))? != Some(Kind::Directory) {
            return Ok(());
        }
        let text;
        let original = match snapshot {
            Some(current) => current,
            None => {
                text = site.store.read(&site.full(old))?;
                &text
            }
        };
        let prefix = format!("{old}/");
        let mut updated = String::new();
        let mut cursor = 0;
        for span in image_spans(original) {
            let Some((path, suffix)) = local_ref(&original[span.clone()]) else {
                continue;
            };
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            let source = join(root, &path);
            let dest = join(new, rest);
            if site.store.kind(&source)? != Some(Kind::File) {
                continue;
            }
            self.copies.insert(join(root, &dest), source);
            updated.push_str(&original[cursor..span.start]);
            updated.push('/');
            updated.push_str(&encode_path(&dest));
            updated.push_str(suffix);
            cursor = span.end;
        }
        if cursor > 0 {
            updated.push_str(&original[cursor..]);
            self.updates.push(Update {
                destination: site.full(new),
                original: original.to_owned(),
                text: updated,
            });
        }
        Ok(())
    }

    // A return trip to the old name may reuse an identical image. Never overwrite
    // an existing asset or undo edits made by a different writer during rollback.
    pub fn commit(mut self, site: &Workspace, from: &str, to: &str) -> Result<Option<String>> {
        let store = &site.store;
        let mut created = Vec::new();
        let mut moved = false;
        let mut written = 0;
        let result = (|| -> Result<()> {
            for (dest, source) in &self.copies {
                let bytes = store.bytes(source)?;
                if store.kind(dest)?.is_some() {
                    ensure!(
                        store.bytes(dest)? == bytes,
                        "대상 이미지가 이미 존재합니다. {dest}"
                    );
                } else {
                    store.write(dest, &bytes, None)?;
                    created.push((dest, source));
                }
            }
            store.rename(from, to)?;
            moved = true;
            for item in &self.updates {
                store.write(
                    &item.destination,
                    item.text.as_bytes(),
                    Some(&item.original),
                )?;
                written += 1;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let mut failed = vec![];
            for item in self.updates[..written].iter().rev() {
                if store
                    .write(
                        &item.destination,
                        item.original.as_bytes(),
                        Some(&item.text),
                    )
                    .is_err()
                {
                    failed.push(item.destination.as_str());
                }
            }
            if moved && store.rename(to, from).is_err() {
                failed.push(to);
            }
            // If an article could still reference a new file, leave the copy in place.
            if failed.is_empty() {
                for (dest, source) in created {
                    if !matches!((store.bytes(dest), store.bytes(source)), (Ok(a), Ok(b)) if a == b)
                        || store.remove(dest, Kind::File).is_err()
                    {
                        failed.push(dest);
                    }
                }
            }
            if !failed.is_empty() {
                return Err(error.context(format!(
                    "원래 상태로 복구하지 못했습니다. {}",
                    failed.join(", ")
                )));
            }
            return Err(error);
        }
        // The one-post caller needs the exact post-move text for its revision.
        Ok(self.updates.pop().map(|item| item.text))
    }
}
