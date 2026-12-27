//! B54, CMS-21. Only Store accepts caller paths. Backends receive paths relative
//! to the selected root and implement just their own filesystem operations.
mod local;
mod sftp;

use super::{agent::Agent, cache::Snapshot, Conflict};
use anyhow::{bail, ensure, Context, Result};
use inn_agent::Edit;
use local::LocalStorage;
use sftp::SftpStorage;
use std::{io::Read, path::Path};

pub struct Store {
    storage: Box<dyn Storage>,
    agent: Option<Agent>,
}

pub(super) use inn_agent::{validate, EntryKind as Kind};

pub(super) fn join(dir: &str, file: &str) -> String {
    if dir.is_empty() {
        file.to_string()
    } else {
        format!("{dir}/{file}")
    }
}

pub(super) fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

// The common namespace, link checks, and create-vs-replace policy apply equally
// to both implementations. A backend owns the last check at publication time.
trait Storage: Send {
    fn local_root(&self) -> Option<&Path> {
        None
    }
    fn stat(&self, path: &str) -> Result<Option<Kind>>;
    fn entries(&self, path: &str) -> Result<Vec<(Option<String>, Kind)>>;
    fn read_file(&self, path: &str) -> Result<Vec<u8>>;
    fn header_reader(&self, path: &str) -> Result<Box<dyn Read>>;
    fn publish(&self, path: &str, bytes: &[u8], expected: Option<&str>) -> Result<()>;
    // B162. A folder policy must never be absent between two versions.
    fn publish_folder(&self, path: &str, bytes: &[u8], expected: Option<&str>) -> Result<()> {
        self.publish(path, bytes, expected)
    }
    fn mkdir(&self, path: &str) -> Result<()>;
    fn remove(&self, path: &str, kind: Kind) -> Result<()>;
    fn rename(&self, from: &str, to: &str) -> Result<()>;
}

fn checked_kind(storage: &dyn Storage, path: &str) -> Result<Option<Kind>> {
    if !path.is_empty() {
        validate(path)?;
        for (i, _) in path.match_indices('/') {
            match storage.stat(&path[..i])? {
                Some(Kind::Directory) => (),
                None => return Ok(None),
                _ => bail!("하위 경로에 파일 또는 링크가 있습니다."),
            }
        }
    }
    storage.stat(path)
}

impl Store {
    fn new(storage: impl Storage + 'static) -> Self {
        Self {
            storage: Box::new(storage),
            agent: None,
        }
    }

    pub(super) fn is_remote(&self) -> bool {
        self.storage.local_root().is_none()
    }

    pub(super) fn local_root(&self) -> Option<&Path> {
        self.storage.local_root()
    }

    pub(super) fn agent(&self) -> Option<&Agent> {
        self.agent.as_ref()
    }

    pub fn local(root: &Path) -> Result<Self> {
        Ok(Self::new(LocalStorage::open(root)?))
    }

    pub fn sftp(sftp: ssh2::Sftp, root: &str) -> Result<Self> {
        Ok(Self::new(SftpStorage::open(sftp, root)?))
    }

    // B53. Negotiate only at connection time and keep SFTP for ordinary files.
    pub fn ssh(session: ssh2::Session, root: &str, enabled: bool) -> Result<Self> {
        let storage = SftpStorage::open(session.sftp()?, root)?.with_session(session.clone());
        let agent = if enabled && checked_kind(&storage, "inn-agent")? == Some(Kind::File) {
            Agent::connect(session, storage.site_root()?).ok()
        } else {
            None
        };
        Ok(Self {
            storage: Box::new(storage),
            agent,
        })
    }

    pub(super) fn kind(&self, path: &str) -> Result<Option<Kind>> {
        checked_kind(self.storage.as_ref(), path)
    }

    // B192. A registered Hugo section can exist on only one side. Preserve
    // Kind::Other for invalid _index.md entries without following any links.
    pub(super) fn inventory_entries(&self, path: &str) -> Result<Option<Vec<(String, Kind)>>> {
        match self.kind(path)? {
            None => Ok(None),
            Some(Kind::Directory) => Ok(Some(
                self.storage
                    .entries(path)?
                    .into_iter()
                    .filter_map(|(name, kind)| Some((name?, kind)))
                    .collect(),
            )),
            _ => bail!("글 폴더를 선택하세요."),
        }
    }

    pub(super) fn list(&self, path: &str) -> Result<Vec<(String, Kind)>> {
        self.entries(path, false)
    }

    // B47. Refuse a recursive operation on a partial view (e.g. a link or unknown filename).
    pub(super) fn checked_list(&self, path: &str) -> Result<Vec<(String, Kind)>> {
        self.entries(path, true)
    }

    fn entries(&self, path: &str, strict: bool) -> Result<Vec<(String, Kind)>> {
        ensure!(
            self.kind(path)? == Some(Kind::Directory),
            "폴더를 찾지 못했습니다."
        );
        let mut entries = Vec::new();
        for (name, kind) in self.storage.entries(path)? {
            let Some(name) = name else {
                ensure!(!strict, "처리할 수 없는 파일 이름입니다.");
                continue;
            };
            if kind == Kind::Other {
                ensure!(!strict, "링크나 특수 파일이 있는 폴더입니다.");
                continue;
            }
            entries.push((name, kind));
        }
        Ok(entries)
    }

    // B69, B168. Read just the header, with the same link and path checks as a post.
    pub(super) fn header_reader(&self, path: &str) -> Result<Box<dyn Read>> {
        ensure!(
            self.kind(path)? == Some(Kind::File),
            "파일을 찾지 못했습니다."
        );
        self.storage.header_reader(path)
    }

    pub(super) fn post_state(&self, path: &str) -> Result<inn_agent::frontmatter::PostState> {
        Ok(inn_agent::frontmatter::post_state(
            self.header_reader(path)?,
        ))
    }

    pub(super) fn read(&self, path: &str) -> Result<String> {
        self.existing_text(path)?
            .with_context(|| format!("파일을 찾지 못했습니다. {path}"))
    }

    // One walk per revision check. A removed document is a conflict, while I/O errors
    // (for example a dropped SFTP connection) must reach the editor as errors.
    pub(super) fn existing_text(&self, path: &str) -> Result<Option<String>> {
        match self.kind(path)? {
            Some(Kind::File) => Ok(Some(String::from_utf8(self.storage.read_file(path)?)?)),
            None => Ok(None),
            _ => bail!("일반 파일이 아닙니다. {path}"),
        }
    }

    pub(super) fn bytes(&self, path: &str) -> Result<Vec<u8>> {
        ensure!(
            self.kind(path)? == Some(Kind::File),
            "일반 파일이 아닙니다. {path}"
        );
        self.storage.read_file(path)
    }

    fn prepare(&self, path: &str) -> Result<()> {
        validate(path)?;
        for (i, _) in path.match_indices('/') {
            let dir = &path[..i];
            match self.storage.stat(dir)? {
                None => self.storage.mkdir(dir)?,
                Some(Kind::Directory) => (),
                _ => bail!("대상 경로에 파일 또는 링크가 있습니다."),
            }
        }
        Ok(())
    }

    pub(super) fn vacant(&self, path: &str) -> Result<()> {
        ensure!(
            self.kind(path)?.is_none(),
            "이미 존재하는 경로입니다. {path}"
        );
        Ok(())
    }

    pub(super) fn write(&self, path: &str, bytes: &[u8], expected: Option<&str>) -> Result<()> {
        if expected.is_some() {
            // B53. A cached base must never recreate a removed directory.
            ensure!(self.kind(path)? == Some(Kind::File), Conflict);
        } else {
            self.prepare(path)?;
        }
        self.storage.publish(path, bytes, expected)
    }

    pub(super) fn write_folder(
        &self,
        path: &str,
        bytes: &[u8],
        expected: Option<&str>,
    ) -> Result<()> {
        // B189. Workspace::folder_snapshot already derived the path from the engine.
        validate(path)?;
        ensure!(self.kind(split(path).0)? == Some(Kind::Directory), Conflict);
        let kind = self.kind(path)?;
        ensure!(kind == expected.map(|_| Kind::File), Conflict);
        self.storage.publish_folder(path, bytes, expected)
    }

    // B53. Check a cached document with a digest only when supported. Without
    // an agent both reads and preconditions still check the actual bytes.
    pub(super) fn confirmed(
        &self,
        path: &str,
        cached: Option<Snapshot>,
        expected: Option<&str>,
    ) -> Result<Option<Snapshot>> {
        let (Some(agent), Some(snapshot)) = (&self.agent, cached) else {
            return Ok(None);
        };
        if expected.is_some_and(|hash| hash != snapshot.revision) {
            return Ok(None);
        }
        let hash = agent.hash(path)?;
        ensure!(expected.is_none_or(|value| hash == value), Conflict);
        Ok((hash == snapshot.revision).then_some(snapshot))
    }

    pub(super) fn ensure_unchanged(&self, path: &str, base: &Snapshot) -> Result<()> {
        if let Some(agent) = &self.agent {
            ensure!(agent.hash(path)? == base.revision, Conflict);
        } else {
            ensure!(
                self.existing_text(path)?.as_deref() == Some(base.text.as_ref()),
                Conflict
            );
        }
        Ok(())
    }

    pub(super) fn update(
        &self,
        path: &str,
        base: &Snapshot,
        target: &str,
        text: &str,
        edits: Vec<Edit>,
    ) -> Result<()> {
        if base.text.as_ref() == text {
            self.ensure_unchanged(path, base)
        } else if let Some(agent) = &self.agent {
            // A lost response can mean the patch was applied. Never retry a full upload.
            agent.patch(path, &base.revision, target, edits)
        } else {
            self.write(path, text.as_bytes(), Some(&base.text))
        }
    }

    // B47. Only remove individual checked files and empty directories.
    pub(super) fn remove(&self, path: &str, kind: Kind) -> Result<()> {
        ensure!(
            !path.is_empty() && self.kind(path)? == Some(kind),
            "파일이나 폴더가 변경되었습니다."
        );
        ensure!(
            kind != Kind::Other,
            "링크나 특수 파일은 삭제할 수 없습니다."
        );
        self.storage.remove(path, kind)
    }

    pub(super) fn mkdir(&self, path: &str) -> Result<()> {
        self.vacant(path)?;
        self.prepare(path)?;
        self.storage.mkdir(path)
    }

    pub(super) fn rename(&self, from: &str, to: &str) -> Result<()> {
        ensure!(
            matches!(self.kind(from)?, Some(Kind::File | Kind::Directory)),
            "이동할 경로가 없습니다."
        );
        self.vacant(to)?;
        self.prepare(to)?;
        self.storage.rename(from, to)
    }
}
