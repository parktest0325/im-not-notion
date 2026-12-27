//! B198. The shortcut always reads a local numeric build ID, never a command or path.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const APP: &str = "im_not_notion.exe";
pub const POINTER: &str = "current.txt";
pub const PAYLOADS: &str = "payloads";

pub fn valid_id(id: &str) -> bool {
    id.len() == 13 && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn check_path(path: &Path, directory: bool) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other(format!(
                "Unexpected reparse point: {}",
                path.display()
            )));
        }
    }
    if (directory && meta.is_dir()) || (!directory && meta.is_file()) {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "Unexpected file type: {}",
        path.display()
    )))
}

pub fn current_id(root: &Path) -> io::Result<String> {
    let pointer = root.join(POINTER);
    check_path(&pointer, false)?;
    let id = fs::read_to_string(&pointer)?.trim().to_owned();
    if !valid_id(&id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid current.txt",
        ));
    }
    Ok(id)
}

pub fn current_app(root: &Path) -> io::Result<PathBuf> {
    let payloads = root.join(PAYLOADS);
    check_path(&payloads, true)?;
    let dir = payloads.join(current_id(root)?);
    check_path(&dir, true)?;
    let app = dir.join(APP);
    check_path(&app, false)?;
    Ok(app)
}
