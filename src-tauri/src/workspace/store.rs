//! CMS-02, CMS-05, CMS-07. Local and SFTP paths share the same relative namespace.
use super::agent::Agent;
use anyhow::{bail, ensure, Context, Result};
use ssh2::{ErrorCode, RenameFlags, Sftp};
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

pub struct Store {
    root: PathBuf,
    remote: Option<Sftp>,
    pub(super) agent: Option<Agent>,
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub(super) enum Kind {
    File,
    Directory,
    Other,
}

pub(super) use inn_agent::validate;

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

impl Store {
    pub(super) fn is_remote(&self) -> bool {
        self.remote.is_some()
    }

    pub fn local(root: &Path) -> Result<Self> {
        ensure!(
            root.is_absolute() && root.is_dir(),
            "로컬 작업 폴더를 선택하세요."
        );
        Ok(Self {
            root: root.canonicalize()?,
            remote: None,
            agent: None,
        })
    }

    pub fn sftp(sftp: Sftp, root: &str) -> Result<Self> {
        ensure!(
            root.starts_with('/') && !root.contains('\\'),
            "서버의 절대경로를 입력하세요."
        );
        let root = sftp.realpath(Path::new(root))?;
        ensure!(sftp.stat(&root)?.is_dir(), "서버 폴더가 없습니다.");
        Ok(Self {
            root,
            remote: Some(sftp),
            agent: None,
        })
    }

    // B53. Probe once on an opted-in site. SFTP-only servers never need a shell.
    pub fn ssh(session: ssh2::Session, root: &str, enabled: bool) -> Result<Self> {
        let mut store = Self::sftp(session.sftp()?, root)?;
        if enabled && store.kind("inn-agent")? == Some(Kind::File) {
            let site = store
                .root
                .to_str()
                .context("블로그 경로가 UTF-8이 아닙니다.")?;
            store.agent = Agent::connect(session, site).ok();
        }
        Ok(store)
    }

    // Only the selected root may be absolute. Every child component is checked with lstat.
    fn absolute(&self, path: &str) -> PathBuf {
        if self.remote.is_some() {
            let root = self.root.to_string_lossy();
            PathBuf::from(format!("{}/{}", root.trim_end_matches('/'), path))
        } else {
            self.root.join(path)
        }
    }

    fn kind_at(&self, path: &Path) -> Result<Option<Kind>> {
        if let Some(sftp) = &self.remote {
            let stat = match sftp.lstat(path) {
                Ok(stat) => stat,
                Err(e) if matches!(e.code(), ErrorCode::SFTP(2 | 10)) => return Ok(None),
                Err(e) => return Err(e.into()),
            };
            Ok(Some(if stat.is_dir() {
                Kind::Directory
            } else if stat.is_file() {
                Kind::File
            } else {
                Kind::Other
            }))
        } else {
            let meta = match fs::symlink_metadata(path) {
                Ok(v) => v,
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e.into()),
            };
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Ok(Some(Kind::Other));
                }
            }
            Ok(Some(if meta.is_dir() {
                Kind::Directory
            } else if meta.is_file() {
                Kind::File
            } else {
                Kind::Other
            }))
        }
    }

    pub(super) fn kind(&self, path: &str) -> Result<Option<Kind>> {
        if path.is_empty() {
            return self.kind_at(&self.root);
        }
        validate(path)?;
        for (i, _) in path.match_indices('/') {
            match self.kind_at(&self.absolute(&path[..i]))? {
                Some(Kind::Directory) => (),
                None => return Ok(None),
                _ => bail!("하위 경로에 파일 또는 링크가 있습니다."),
            }
        }
        self.kind_at(&self.absolute(path))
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
        let dir = self.absolute(path);
        let mut entries = Vec::new();
        if let Some(sftp) = &self.remote {
            for (item, stat) in sftp.readdir(&dir)? {
                let Some(name) = item.file_name().and_then(|n| n.to_str()) else {
                    ensure!(!strict, "처리할 수 없는 파일 이름입니다.");
                    continue;
                };
                ensure!(
                    !strict || stat.is_dir() || stat.is_file(),
                    "링크나 특수 파일이 있는 폴더입니다."
                );
                if stat.is_dir() || stat.is_file() {
                    entries.push((
                        name.into(),
                        if stat.is_dir() {
                            Kind::Directory
                        } else {
                            Kind::File
                        },
                    ));
                }
            }
        } else {
            for item in fs::read_dir(&dir)? {
                let item = item?;
                let Ok(name) = item.file_name().into_string() else {
                    ensure!(!strict, "처리할 수 없는 파일 이름입니다.");
                    continue;
                };
                if let Some(kind @ (Kind::File | Kind::Directory)) = self.kind_at(&item.path())? {
                    entries.push((name, kind));
                } else {
                    ensure!(!strict, "링크나 특수 파일이 있는 폴더입니다.");
                }
            }
        }
        Ok(entries)
    }

    pub(super) fn read(&self, path: &str) -> Result<String> {
        self.existing_text(path)?
            .with_context(|| format!("파일을 찾지 못했습니다. {path}"))
    }

    // One walk per revision check. A removed document is a conflict, while I/O errors
    // (for example a dropped SFTP connection) must reach the editor as errors.
    pub(super) fn existing_text(&self, path: &str) -> Result<Option<String>> {
        match self.kind(path)? {
            Some(Kind::File) => Ok(Some(String::from_utf8(self.read_file(path)?)?)),
            None => Ok(None),
            _ => bail!("일반 파일이 아닙니다. {path}"),
        }
    }

    pub(super) fn bytes(&self, path: &str) -> Result<Vec<u8>> {
        ensure!(
            self.kind(path)? == Some(Kind::File),
            "일반 파일이 아닙니다. {path}"
        );
        self.read_file(path)
    }

    fn read_file(&self, path: &str) -> Result<Vec<u8>> {
        let full = self.absolute(path);
        if let Some(sftp) = &self.remote {
            let mut data = Vec::new();
            sftp.open(&full)?.read_to_end(&mut data)?;
            Ok(data)
        } else {
            Ok(fs::read(full)?)
        }
    }

    fn prepare(&self, path: &str) -> Result<PathBuf> {
        validate(path)?;
        for (i, _) in path.match_indices('/') {
            let dir = self.absolute(&path[..i]);
            match self.kind_at(&dir)? {
                None => {
                    if let Some(sftp) = &self.remote {
                        sftp.mkdir(&dir, 0o755)?;
                    } else {
                        fs::create_dir(&dir)?;
                    }
                }
                Some(Kind::Directory) => (),
                _ => bail!("대상 경로에 파일 또는 링크가 있습니다."),
            }
        }
        Ok(self.absolute(path))
    }

    pub(super) fn vacant(&self, path: &str) -> Result<()> {
        ensure!(
            self.kind(path)?.is_none(),
            "이미 존재하는 경로입니다. {path}"
        );
        Ok(())
    }

    // Write a sibling first. Do the last comparison immediately before publishing it.
    pub(super) fn write(&self, path: &str, bytes: &[u8], expected: Option<&str>) -> Result<()> {
        let full = if expected.is_some() {
            // B53. A cached base must never recreate a directory removed by another editor.
            ensure!(self.kind(path)? == Some(Kind::File), super::Conflict);
            self.absolute(path)
        } else {
            self.prepare(path)?
        };
        if let Some(sftp) = &self.remote {
            return crate::sftp_file::write_checked(sftp, &full, bytes, expected, 0o644);
        }
        let mut tmp = tempfile::NamedTempFile::new_in(full.parent().context("폴더 누락")?)?;
        tmp.write_all(bytes)?;
        if expected.is_some() {
            ensure!(self.kind_at(&full)? == Some(Kind::File), super::Conflict);
            let permissions = fs::metadata(&full)?.permissions();
            ensure!(!permissions.readonly(), "읽기 전용 파일입니다.");
            tmp.as_file().set_permissions(permissions)?;
        }
        tmp.as_file().sync_all()?;
        match expected {
            Some(old) => ensure!(
                self.existing_text(path)?.as_deref() == Some(old),
                super::Conflict
            ),
            None => self.vacant(path)?,
        }
        if expected.is_some() {
            tmp.persist(full)?;
        } else {
            tmp.persist_noclobber(full)?;
        }
        Ok(())
    }

    // B47. Only remove individual checked files and empty directories.
    pub(super) fn remove(&self, path: &str, kind: Kind) -> Result<()> {
        ensure!(
            !path.is_empty() && self.kind(path)? == Some(kind),
            "파일이나 폴더가 변경되었습니다."
        );
        let full = self.absolute(path);
        match (kind, &self.remote) {
            (Kind::Directory, Some(sftp)) => sftp.rmdir(&full)?,
            (Kind::File, Some(sftp)) => sftp.unlink(&full)?,
            (Kind::Directory, None) => fs::remove_dir(full)?,
            (Kind::File, None) => fs::remove_file(full)?,
            (Kind::Other, _) => bail!("링크나 특수 파일은 삭제할 수 없습니다."),
        }
        Ok(())
    }

    pub(super) fn mkdir(&self, path: &str) -> Result<()> {
        self.vacant(path)?;
        let full = self.prepare(path)?;
        if let Some(sftp) = &self.remote {
            sftp.mkdir(&full, 0o755)?;
        } else {
            fs::create_dir(full)?;
        }
        Ok(())
    }

    pub(super) fn rename(&self, from: &str, to: &str) -> Result<()> {
        ensure!(
            matches!(self.kind(from)?, Some(Kind::File | Kind::Directory)),
            "이동할 경로가 없습니다."
        );
        self.vacant(to)?;
        let dest = self.prepare(to)?;
        let src = self.absolute(from);
        if let Some(sftp) = &self.remote {
            sftp.rename(&src, &dest, Some(RenameFlags::empty()))?;
        } else {
            fs::rename(src, dest)?;
        }
        Ok(())
    }
}
