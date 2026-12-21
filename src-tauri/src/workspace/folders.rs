//! B161, B162. The directory owns _index.md. Do not treat it as a post.
use super::{
    profile::folder_visibility,
    store::{join, Kind},
    Conflict, Workspace,
};
use anyhow::{ensure, Context, Result};
use inn_agent::revision;
use serde::Serialize;
use typeshare::typeshare;

const INDEX: &str = "_index.md";

#[typeshare]
#[derive(Debug, Serialize)]
pub struct FolderDocument {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub revision: String,
    pub inherited: String,
}

impl Workspace {
    pub(super) fn is_folder_index(&self, name: &str) -> bool {
        self.info.capabilities.folder_settings && name == INDEX
    }

    pub fn folder(&self, directory: &str) -> Result<FolderDocument> {
        ensure!(
            self.info.capabilities.folder_settings,
            "폴더 설정을 지원하지 않는 연결입니다."
        );
        self.engine.path(directory, true)?;
        ensure!(
            self.store.kind(&self.full(directory))? == Some(Kind::Directory)
                && !self.bundle_images(directory, false)?,
            "글 폴더를 선택하세요."
        );
        // Only read parent policies when this dialog is opened. A large tree
        // over SFTP must not pay a read for every closed directory.
        let mut inherited = "public";
        for parent in
            std::iter::once("").chain(directory.match_indices('/').map(|(i, _)| &directory[..i]))
        {
            let index = self.full(&join(parent, INDEX));
            if let Some(text) = self.store.existing_text(&index)? {
                let policy = folder_visibility(&text)
                    .with_context(|| format!("상위 설정을 확인하세요. {index}"))?;
                if policy != "public" {
                    inherited = policy;
                }
                if policy == "draft" {
                    break;
                }
            }
        }
        let path = self.full(&join(directory, INDEX));
        let text = self.store.existing_text(&path)?;
        if let Some(value) = text.as_ref() {
            folder_visibility(value)?;
        }
        // Changing a parent's effective visibility while the dialog is open
        // changes the save precondition even if this file stayed identical.
        let version = revision(&format!(
            "{path}\0{inherited}\0{}",
            text.as_deref().unwrap_or_default()
        ));
        Ok(FolderDocument {
            text,
            revision: version,
            inherited: inherited.into(),
        })
    }

    pub fn save_folder(&self, directory: &str, expected: &str, text: &str) -> Result<()> {
        folder_visibility(text)?;
        let previous = self.folder(directory)?;
        ensure!(expected == previous.revision, Conflict);
        let path = self.full(&join(directory, INDEX));
        if previous.text.as_deref() != Some(text) {
            self.store
                .write_folder(&path, text.as_bytes(), previous.text.as_deref())?;
        }
        Ok(())
    }
}
