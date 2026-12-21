//! CMS-05/07. Publish complete files over SFTP. Used for posts and the site's binding.
use crate::workspace::Conflict;
use anyhow::{ensure, Context, Result};
use ssh2::{ErrorCode, OpenFlags, OpenType, RenameFlags, Sftp};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

// Remote paths always use forward slashes, even when the app runs on Windows.
fn sibling(full: &Path, kind: &str) -> Result<PathBuf> {
    let (parent, _) = full
        .to_str()
        .and_then(|path| path.rsplit_once('/'))
        .context("원격 파일 경로를 확인하세요.")?;
    Ok(PathBuf::from(format!(
        "{parent}/.inn-{kind}{}",
        Uuid::new_v4()
    )))
}

fn check(sftp: &Sftp, path: &Path, expected: Option<&str>) -> Result<()> {
    match sftp.lstat(path) {
        Err(e) if matches!(e.code(), ErrorCode::SFTP(2 | 10)) => {
            ensure!(expected.is_none(), Conflict)
        }
        Err(e) => return Err(e.into()),
        Ok(meta) => {
            ensure!(meta.is_file(), Conflict);
            let original = expected.ok_or(Conflict)?;
            let mut actual = Vec::new();
            sftp.open(path)?.read_to_end(&mut actual)?;
            ensure!(actual == original.as_bytes(), Conflict);
        }
    }
    Ok(())
}

// SFTP v3 may reject replacing an existing path. Keep the original until publication
// succeeds. A concurrent writer is never overwritten during rollback.
fn replace_v3(sftp: &Sftp, tmp: &Path, full: &Path, original: &str) -> Result<()> {
    let backup = sibling(full, "backup-")?;
    let no_replace = Some(RenameFlags::empty());
    sftp.rename(full, &backup, no_replace)?;
    let publish = check(sftp, &backup, Some(original)).and_then(|()| {
        sftp.rename(tmp, full, no_replace)?;
        Ok(())
    });
    if let Err(error) = publish {
        sftp.rename(&backup, full, no_replace).with_context(|| {
            format!(
                "원본 복구에 실패했습니다. 보관 위치를 확인하세요. {}",
                backup.display()
            )
        })?;
        return Err(error.context("교체에 실패해 기존 파일을 복구했습니다."));
    }
    sftp.unlink(&backup).with_context(|| {
        format!(
            "파일을 저장했지만 이전 파일이 남았습니다. {}",
            backup.display()
        )
    })?;
    Ok(())
}

/// A caller supplies a verified parent and the text it read, or None for a new file.
pub fn write_checked(
    sftp: &Sftp,
    full: &Path,
    bytes: &[u8],
    expected: Option<&str>,
    default_mode: u32,
) -> Result<()> {
    write(sftp, full, bytes, expected, default_mode, Replace::Ordinary)
}

// B162. SFTP v3 may reject atomic replacement. Moving an old _index.md
// out of the way, even briefly, would remove its restrictions. Use a single
// same-directory rename via the existing SSH session, or leave it untouched.
enum Replace<'a> {
    Ordinary,
    Policy(Option<&'a ssh2::Session>),
}

pub(crate) fn write_folder(
    sftp: &Sftp,
    session: Option<&ssh2::Session>,
    full: &Path,
    bytes: &[u8],
    expected: Option<&str>,
) -> Result<()> {
    write(sftp, full, bytes, expected, 0o600, Replace::Policy(session))
}

fn replace_policy(
    sftp: &Sftp,
    session: Option<&ssh2::Session>,
    tmp: &Path,
    full: &Path,
    old: &str,
) -> Result<()> {
    fn quote(path: &Path) -> Result<String> {
        let raw = path.to_str().context("UTF-8 경로가 필요합니다.")?;
        ensure!(
            raw.starts_with('/') && !raw.chars().any(char::is_control),
            "폴더 경로를 확인하세요."
        );
        Ok(format!("'{}'", raw.replace('\'', "'\\''")))
    }
    let ssh = session.context("서버에서 폴더 설정을 한 번에 교체할 수 없습니다.")?;
    let mut channel = ssh.channel_session()?;
    channel.handle_extended_data(ssh2::ExtendedData::Ignore)?;
    let command = format!("mv -fT -- {} {}", quote(tmp)?, quote(full)?);
    check(sftp, full, Some(old))?;
    channel.exec(&command)?;
    channel.send_eof()?;
    std::io::copy(&mut channel, &mut std::io::sink())?;
    channel.wait_close()?;
    ensure!(
        channel.exit_status()? == 0,
        "서버에서 폴더 설정을 교체하지 못했습니다."
    );
    Ok(())
}

fn write(
    sftp: &Sftp,
    full: &Path,
    bytes: &[u8],
    expected: Option<&str>,
    default_mode: u32,
    replace: Replace<'_>,
) -> Result<()> {
    let tmp = sibling(full, "")?;
    let mode = if expected.is_some() {
        let stat = match sftp.lstat(full) {
            Ok(stat) => stat,
            Err(e) if matches!(e.code(), ErrorCode::SFTP(2 | 10)) => return Err(Conflict.into()),
            Err(e) => return Err(e.into()),
        };
        ensure!(stat.is_file(), Conflict);
        stat.perm.unwrap_or(default_mode) & 0o777
    } else {
        default_mode
    };
    let mut file = sftp.open_mode(
        &tmp,
        OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUSIVE,
        mode as i32,
        OpenType::File,
    )?;
    let result = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.flush()?;
        file.close()?;
        check(sftp, full, expected)?;
        let flags = expected.is_none().then(RenameFlags::empty);
        if let Err(error) = sftp.rename(&tmp, full, flags) {
            if let (Some(old), ErrorCode::SFTP(4 | 8 | 11)) = (expected, error.code()) {
                return match replace {
                    Replace::Ordinary => replace_v3(sftp, &tmp, full, old),
                    Replace::Policy(session) => replace_policy(sftp, session, &tmp, full, old),
                };
            }
            return Err(error).context("서버에서 임시 파일을 교체하지 못했습니다.");
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = sftp.unlink(&tmp);
    }
    result
}
