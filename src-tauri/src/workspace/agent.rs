//! B53, CMS-20. One fixed executable at the selected site's root on the same SSH session.
use super::Conflict;
use anyhow::{bail, ensure, Context, Result};
use inn_agent::{Edit, Reply, Request, MAX_MESSAGE, PROTOCOL};
use ssh2::{ExtendedData, Session};
use std::{
    cell::Cell,
    collections::BTreeMap,
    io::{Read, Write},
};

pub(super) struct Agent {
    session: Session,
    command: String,
    folder_order: Cell<bool>,
    folder_inventory: Cell<bool>,
}

impl Agent {
    pub fn connect(session: Session, root: &str) -> Result<Self> {
        let root = root.trim_end_matches('/').replace('\'', "'\\''");
        let agent = Self {
            session,
            command: format!("'{root}/inn-agent' --stdio"),
            folder_order: Cell::new(true),
            folder_inventory: Cell::new(true),
        };
        ensure!(
            matches!(
                agent.request(Request::Hello)?,
                Reply::Ready { protocol: PROTOCOL }
            ),
            "inn-agent 버전을 확인하세요."
        );
        Ok(agent)
    }

    fn send(&self, request: &Request) -> Result<Reply> {
        let input = serde_json::to_vec(request)?;
        ensure!(
            input.len() as u64 <= MAX_MESSAGE,
            "변경 요청이 너무 큽니다."
        );
        let previous = self.session.timeout();
        self.session.set_timeout(30_000);
        let result = self.exchange(&input);
        self.session.set_timeout(previous);
        let output =
            result.context("inn-agent 응답을 확인하지 못했습니다. 원격 파일 상태를 확인하세요.")?;
        serde_json::from_slice(&output)
            .map_err(|_| anyhow::anyhow!("inn-agent 응답이 올바르지 않습니다."))
    }

    fn request(&self, request: Request) -> Result<Reply> {
        match self.send(&request)? {
            Reply::Conflict => Err(Conflict.into()),
            Reply::Invalid => bail!("변경 범위나 결과 해시가 일치하지 않습니다."),
            Reply::Failed => {
                bail!("inn-agent가 파일을 처리하지 못했습니다. 경로와 권한을 확인하세요.")
            }
            other => Ok(other),
        }
    }

    fn exchange(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        let mut channel = self.session.channel_session()?;
        channel.handle_extended_data(ExtendedData::Ignore)?;
        channel.exec(&self.command)?;
        channel.write_all(bytes)?;
        channel.send_eof()?;
        let mut output = Vec::new();
        Read::by_ref(&mut channel)
            .take(MAX_MESSAGE + 1)
            .read_to_end(&mut output)?;
        ensure!(
            output.len() as u64 <= MAX_MESSAGE,
            "inn-agent 응답이 너무 큽니다."
        );
        channel.wait_close()?;
        ensure!(channel.exit_status()? == 0, "inn-agent가 종료되었습니다.");
        Ok(output)
    }

    // B69, B168. One read-only request for both kinds of metadata. A protocol-1
    // agent predating folder order rejects the extra field once per connection.
    pub fn publications(
        &self,
        directory: &str,
        folders: &[String],
        has_posts: bool,
    ) -> (
        BTreeMap<String, inn_agent::frontmatter::PostState>,
        Option<Vec<String>>,
    ) {
        let read = |folders| {
            self.send(&Request::Publications {
                directory: directory.into(),
                include_protection: true,
                folders,
            })
        };
        if !folders.is_empty() && self.folder_order.get() {
            match read(folders.to_vec()) {
                Ok(Reply::PostStates {
                    entries,
                    folder_order,
                }) => return (entries, folder_order),
                Ok(Reply::Invalid) => self.folder_order.set(false),
                _ => return Default::default(),
            }
        }
        if has_posts {
            if let Ok(Reply::PostStates { entries, .. }) = read(Vec::new()) {
                return (entries, None);
            }
        }
        Default::default()
    }

    // B192. Older protocol-1 helpers reject the new op. Remember this only
    // for the current connection. The fallback uses the same bounded parser.
    pub fn folder_inventory(
        &self,
        directory: &str,
        hidden: Option<&str>,
        innk: bool,
    ) -> Option<inn_agent::inventory::Inventory> {
        if !self.folder_inventory.get() {
            return None;
        }
        match self.send(&Request::FolderInventory {
            directory: directory.into(),
            hidden: hidden.map(str::to_owned),
            innk,
        }) {
            Ok(Reply::FolderInventory { inventory }) => return Some(inventory),
            Ok(Reply::Invalid) => self.folder_inventory.set(false),
            _ => {}
        }
        None
    }

    pub fn hash(&self, path: &str) -> Result<String> {
        let Reply::Revision { revision } = self.request(Request::Hash { path: path.into() })?
        else {
            bail!("inn-agent 해시 응답이 없습니다.");
        };
        ensure!(
            revision.len() == 64 && revision.bytes().all(|b| b.is_ascii_hexdigit()),
            "잘못된 해시입니다."
        );
        Ok(revision)
    }

    pub fn patch(&self, path: &str, base: &str, target: &str, edits: Vec<Edit>) -> Result<()> {
        let reply = self.request(Request::Patch {
            path: path.into(),
            base: base.into(),
            target: target.into(),
            edits,
        })?;
        ensure!(
            matches!(reply, Reply::Revision { revision } if revision == target),
            "저장 결과 해시가 일치하지 않습니다."
        );
        Ok(())
    }

    // B54. Keep protocol v1's wire names in this adapter. Engines express
    // traversal rules without constructing or parsing SSH messages.
    pub fn search(
        &self,
        directory: &str,
        query: &str,
        tags: &[String],
        all: bool,
        skip_ignored_paths: bool,
    ) -> Result<Vec<inn_agent::search::Hit>> {
        let reply = self.request(Request::Search {
            directory: directory.into(),
            query: query.into(),
            tags: tags.to_vec(),
            all,
            innk: skip_ignored_paths,
        })?;
        let Reply::Matches { matches } = reply else {
            bail!("inn-agent 검색 응답이 올바르지 않습니다.");
        };
        Ok(matches)
    }
}

impl super::Workspace {
    // B53. The selected, authenticated workspace is the only source of paths.
    pub fn hugo_sections(
        &self,
        sections: &[String],
        depth: u8,
    ) -> Result<Option<Vec<inn_agent::TreeEntry>>> {
        ensure!(
            self.uses_sections(),
            "등록된 Hugo 사이트에서만 사용할 수 있습니다."
        );
        let Some(agent) = self.store.agent() else {
            return Ok(None);
        };
        let reply = agent.request(Request::Tree {
            directory: self.info.content_dir.clone(),
            sections: sections.to_vec(),
            depth,
        })?;
        let Reply::Tree { entries } = reply else {
            bail!("inn-agent 목록 응답이 올바르지 않습니다.");
        };
        for entry in &entries {
            self.engine.path(&entry.path, entry.directory)?;
            ensure!(
                sections
                    .iter()
                    .any(|s| entry.path.strip_prefix(s).is_some_and(
                        |p| p.starts_with('/') && p.matches('/').count() <= usize::from(depth)
                    )),
                "등록된 섹션 외부의 경로입니다."
            );
        }
        Ok(Some(entries))
    }

    // A missing accelerator lets the caller use SFTP. A failed operation
    // propagates the error and is never silently replayed.
    pub fn copy_hugo_images(
        &self,
        post: &str,
        sources: &[String],
    ) -> Result<Option<Vec<Option<String>>>> {
        self.engine.path(post, false)?;
        let super::profile::ImageLayout::HugoSections(directory) = &self.images else {
            bail!("등록된 Hugo 사이트에서만 사용할 수 있습니다.");
        };
        let Some(agent) = self.store.agent() else {
            return Ok(None);
        };
        let reply = agent.request(Request::CopyImages {
            directory: directory.clone(),
            post: post.to_owned(),
            sources: sources.to_vec(),
        })?;
        let Reply::Copied { names } = reply else {
            bail!("inn-agent 이미지 응답이 올바르지 않습니다.");
        };
        ensure!(
            names.len() == sources.len(),
            "이미지 복사 결과 수가 일치하지 않습니다."
        );
        for name in names.iter().flatten() {
            inn_agent::validate(name)?;
            ensure!(!name.contains('/'), "잘못된 이미지 이름입니다.");
        }
        Ok(Some(names))
    }
}
