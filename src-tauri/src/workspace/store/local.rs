//! B54. Local disk publication preserves permissions and never clobbers a new path.
use super::{checked_kind, Conflict, Kind, Storage};
use anyhow::{ensure, Context, Result};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub(super) struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    pub(super) fn open(root: &Path) -> Result<Self> {
        ensure!(
            root.is_absolute() && root.is_dir(),
            "로컬 작업 폴더를 선택하세요."
        );
        Ok(Self {
            root: root.canonicalize()?,
        })
    }

    fn kind(path: &Path) -> Result<Option<Kind>> {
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

impl Storage for LocalStorage {
    fn local_root(&self) -> Option<&Path> {
        Some(&self.root)
    }

    fn stat(&self, path: &str) -> Result<Option<Kind>> {
        Self::kind(&self.root.join(path))
    }

    fn entries(&self, path: &str) -> Result<Vec<(Option<String>, Kind)>> {
        fs::read_dir(self.root.join(path))?
            .map(|entry| {
                let item = entry?;
                let kind = Self::kind(&item.path())?.unwrap_or(Kind::Other);
                Ok((item.file_name().into_string().ok(), kind))
            })
            .collect()
    }

    fn publication(&self, path: &str) -> Result<inn_agent::frontmatter::Publication> {
        Ok(inn_agent::frontmatter::publication(fs::File::open(
            self.root.join(path),
        )?))
    }

    fn read_file(&self, path: &str) -> Result<Vec<u8>> {
        Ok(fs::read(self.root.join(path))?)
    }

    fn publish(&self, path: &str, bytes: &[u8], expected: Option<&str>) -> Result<()> {
        let full = self.root.join(path);
        let mut tmp = tempfile::NamedTempFile::new_in(full.parent().context("폴더 누락")?)?;
        tmp.write_all(bytes)?;
        if expected.is_some() {
            ensure!(self.stat(path)? == Some(Kind::File), Conflict);
            let permissions = fs::metadata(&full)?.permissions();
            ensure!(!permissions.readonly(), "읽기 전용 파일입니다.");
            tmp.as_file().set_permissions(permissions)?;
        }
        tmp.as_file().sync_all()?;
        let actual = checked_kind(self, path)?;
        if let Some(old) = expected {
            ensure!(
                actual == Some(Kind::File) && self.read_file(path)? == old.as_bytes(),
                Conflict
            );
            tmp.persist(full)?;
        } else {
            ensure!(actual.is_none(), "이미 존재하는 경로입니다. {path}");
            tmp.persist_noclobber(full)?;
        }
        Ok(())
    }

    fn mkdir(&self, path: &str) -> Result<()> {
        Ok(fs::create_dir(self.root.join(path))?)
    }

    fn remove(&self, path: &str, kind: Kind) -> Result<()> {
        let full = self.root.join(path);
        if kind == Kind::Directory {
            fs::remove_dir(full)?;
        } else {
            fs::remove_file(full)?;
        }
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> Result<()> {
        Ok(fs::rename(self.root.join(from), self.root.join(to))?)
    }
}
