//! B54. SFTP paths use forward slashes even on Windows.
use super::{Kind, Storage};
use anyhow::{ensure, Context, Result};
use ssh2::{ErrorCode, FileStat, RenameFlags, Sftp};
use std::{
    io::Read,
    path::{Path, PathBuf},
};

pub(super) struct SftpStorage {
    sftp: Sftp,
    root: PathBuf,
    session: Option<ssh2::Session>,
}

impl SftpStorage {
    pub(super) fn open(sftp: Sftp, root: &str) -> Result<Self> {
        ensure!(
            root.starts_with('/') && !root.contains('\\'),
            "서버의 절대경로를 입력하세요."
        );
        let root = sftp.realpath(Path::new(root))?;
        ensure!(sftp.stat(&root)?.is_dir(), "서버 폴더가 없습니다.");
        Ok(Self {
            sftp,
            root,
            session: None,
        })
    }

    pub(super) fn with_session(mut self, session: ssh2::Session) -> Self {
        self.session = Some(session);
        self
    }

    pub(super) fn site_root(&self) -> Result<&str> {
        self.root
            .to_str()
            .context("블로그 경로가 UTF-8이 아닙니다.")
    }

    fn absolute(&self, path: &str) -> PathBuf {
        if path.is_empty() {
            return self.root.clone();
        }
        let root = self.root.to_string_lossy();
        PathBuf::from(format!("{}/{}", root.trim_end_matches('/'), path))
    }

    fn kind(stat: &FileStat) -> Kind {
        if stat.is_dir() {
            Kind::Directory
        } else if stat.is_file() {
            Kind::File
        } else {
            Kind::Other
        }
    }
}

impl Storage for SftpStorage {
    fn stat(&self, path: &str) -> Result<Option<Kind>> {
        match self.sftp.lstat(&self.absolute(path)) {
            Ok(stat) => Ok(Some(Self::kind(&stat))),
            Err(e) if matches!(e.code(), ErrorCode::SFTP(2 | 10)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn entries(&self, path: &str) -> Result<Vec<(Option<String>, Kind)>> {
        Ok(self
            .sftp
            .readdir(self.absolute(path))?
            .into_iter()
            .map(|(item, stat)| {
                let name = item.file_name().and_then(|n| n.to_str()).map(str::to_owned);
                (name, Self::kind(&stat))
            })
            .collect())
    }

    fn post_state(&self, path: &str) -> Result<inn_agent::frontmatter::PostState> {
        Ok(inn_agent::frontmatter::post_state(
            self.sftp.open(self.absolute(path))?,
        ))
    }

    fn read_file(&self, path: &str) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        self.sftp
            .open(self.absolute(path))?
            .read_to_end(&mut data)?;
        Ok(data)
    }

    fn publish(&self, path: &str, bytes: &[u8], expected: Option<&str>) -> Result<()> {
        crate::sftp_file::write_checked(&self.sftp, &self.absolute(path), bytes, expected, 0o644)
    }

    fn publish_folder(&self, path: &str, bytes: &[u8], expected: Option<&str>) -> Result<()> {
        crate::sftp_file::write_folder(
            &self.sftp,
            self.session.as_ref(),
            &self.absolute(path),
            bytes,
            expected,
        )
    }

    fn mkdir(&self, path: &str) -> Result<()> {
        Ok(self.sftp.mkdir(&self.absolute(path), 0o755)?)
    }

    fn remove(&self, path: &str, kind: Kind) -> Result<()> {
        let full = self.absolute(path);
        if kind == Kind::Directory {
            self.sftp.rmdir(&full)?;
        } else {
            self.sftp.unlink(&full)?;
        }
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> Result<()> {
        Ok(self.sftp.rename(
            &self.absolute(from),
            &self.absolute(to),
            Some(RenameFlags::empty()),
        )?)
    }
}
