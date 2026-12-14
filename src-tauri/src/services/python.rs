//! B57, B74. Use a trusted executable path for local tools.
use anyhow::{bail, Result};
use std::path::PathBuf;

// Resolve an installed interpreter before changing the working directory.
pub(super) fn python() -> Result<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let names = if cfg!(windows) {
        ["python.exe", "python3.exe"]
    } else {
        ["python3", "python"]
    };
    for name in names {
        for dir in std::env::split_paths(&path).filter(|p| p.is_absolute()) {
            let file = dir.join(name);
            if file.is_file() {
                return Ok(file);
            }
        }
    }
    bail!("로컬 실행에 필요한 Python 3을 찾지 못했습니다. 설치 후 PATH를 확인하세요.")
}
