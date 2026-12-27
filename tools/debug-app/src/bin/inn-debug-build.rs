//! B198. Run the complete Tauri build under one lock, then publish an immutable copy.
use inn_debug_app::{check_path, current_id, valid_id, APP, PAYLOADS, POINTER};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

const OWNER: &str = ".inn-debug";

fn lock_build(root: &Path) -> io::Result<File> {
    fs::create_dir_all(root)?;
    check_path(root, true)?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(".build.lock"))?;
    lock.try_lock()
        .map_err(|e| io::Error::other(format!("INN debug build lock: {e}")))?;
    Ok(lock)
}

// A temp file on the same volume can replace the destination in one rename.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

fn install_launcher(root: &Path, source: &Path) -> io::Result<()> {
    let path = root.join(APP);
    let bytes = fs::read(source)?;
    if bytes.is_empty() {
        return Err(io::Error::other("Empty INN debug launcher"));
    }
    if path.try_exists()? {
        check_path(&path, false)?;
        if path.metadata()?.len() == bytes.len() as u64 && fs::read(&path)? == bytes {
            return Ok(());
        }
    }
    replace(&path, &bytes).map_err(|e| io::Error::other(format!(
        "Cannot install {}. If the old single-file debug app is running, close it once and retry: {e}", path.display()
    )))
}

fn retire(dir: &Path) -> io::Result<()> {
    // Never recursively delete a directory, follow a junction, or touch an unowned EXE.
    check_path(dir, true)?;
    let marker = dir.join(OWNER);
    if !marker.try_exists()? {
        return Ok(());
    }
    check_path(&marker, false)?;
    if fs::read_to_string(&marker)? != dir.file_name().unwrap().to_string_lossy() {
        return Ok(());
    }
    let app = dir.join(APP);
    if app.try_exists()? {
        check_path(&app, false)?;
        // The running image cannot be opened for writing on Windows. Retry next build.
        OpenOptions::new().write(true).open(&app)?;
        fs::remove_file(app)?;
    }
    fs::remove_file(marker)?;
    fs::remove_dir(dir)
}

fn prune(payloads: &Path, current: &str, previous: Option<&str>) -> io::Result<()> {
    for entry in fs::read_dir(payloads)? {
        let entry = entry?;
        let id = entry.file_name();
        let Some(id) = id.to_str() else { continue };
        if valid_id(id) && id != current && Some(id) != previous {
            if let Err(e) = retire(&entry.path()) {
                eprintln!("Keeping debug payload {id} for a later cleanup: {e}");
            }
        }
    }
    Ok(())
}

fn next_directory(payloads: &Path) -> io::Result<(String, std::path::PathBuf)> {
    let mut millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis();
    loop {
        let id = millis.to_string();
        if !valid_id(&id) {
            return Err(io::Error::other("Invalid system time for a debug build"));
        }
        let dir = payloads.join(&id);
        match fs::create_dir(&dir) {
            Ok(()) => return Ok((id, dir)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => millis += 1,
            Err(e) => return Err(e),
        }
    }
}

fn publish(root: &Path, staged: &Path, launcher: &Path) -> io::Result<()> {
    check_path(staged, false)?;
    if staged.metadata()?.len() == 0 {
        return Err(io::Error::other("Empty INN debug app"));
    }
    let previous = match current_id(root) {
        Ok(id) => Some(id),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) if e.kind() == io::ErrorKind::InvalidData => None,
        Err(e) => return Err(e),
    };
    let payloads = root.join(PAYLOADS);
    fs::create_dir_all(&payloads)?;
    check_path(&payloads, true)?;
    let (id, dir) = next_directory(&payloads)?;

    let result = (|| -> io::Result<()> {
        fs::write(dir.join(OWNER), &id)?;
        let mut app = File::create_new(dir.join(APP))?;
        io::copy(&mut File::open(staged)?, &mut app)?;
        app.sync_all()?;
        drop(app);
        install_launcher(root, launcher)?;
        replace(&root.join(POINTER), format!("{id}\n").as_bytes())
    })();
    if let Err(e) = result {
        let _ = retire(&dir);
        return Err(e);
    }
    println!("INN Debug: {} (payload {id})", root.join(APP).display());
    if let Err(e) = prune(&payloads, &id, previous.as_deref()) {
        eprintln!("Deferred debug cleanup: {e}");
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let target = env::current_dir()?.join("src-tauri").join("target");
    let root = target.join("standalone-debug");
    let _lock = lock_build(&root)?;
    let embedded = target.join("embedded");
    let mut args = env::args_os().skip(1);
    let node = args
        .next()
        .ok_or_else(|| io::Error::other("Use npm run build:debug"))?;
    let status = Command::new(node)
        .args(args)
        .env("CARGO_TARGET_DIR", &embedded)
        .status()?;
    if !status.success() {
        return Err(io::Error::other(format!("Tauri build failed ({status})")));
    }
    publish(
        &root,
        &embedded.join("standalone-debug").join(APP),
        &env::current_exe()?.with_file_name("inn-debug-launcher.exe"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use inn_debug_app::current_app;

    // B198. All files in these tests are synthetic and confined to a temporary tree.
    #[test]
    fn b198_lock_excludes_overlap_and_releases_on_drop() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let first = lock_build(tmp.path())?;
        assert!(lock_build(tmp.path()).is_err());
        drop(first);
        lock_build(tmp.path())?;
        Ok(())
    }

    #[test]
    fn b198_invalid_pointer_cannot_launch_another_path() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        fs::create_dir(root.join(PAYLOADS))?;
        fs::write(root.join(APP), "shortcut")?;
        for id in [
            "",
            "..",
            "../1234567890",
            r"..\1234567890",
            "１２３４５６７８９０１２３",
            "1700000000000\n1",
        ] {
            fs::write(root.join(POINTER), id)?;
            assert_eq!(
                current_id(root).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
            assert!(current_app(root).is_err());
        }
        fs::write(root.join(POINTER), "1700000000000\r\n")?;
        assert_eq!(current_id(root)?, "1700000000000");
        assert!(current_app(root).is_err());
        Ok(())
    }

    #[test]
    fn b198_only_retire_owned_images_older_than_previous() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let other = root.join(PAYLOADS).join("1234567890000");
        fs::create_dir_all(&other)?;
        fs::write(other.join(APP), "not ours")?;
        let staged = root.join("built.exe");
        let launcher = root.join("tool.exe");
        fs::write(&launcher, "launcher")?;
        let mut images = vec![];
        for content in ["one", "two", "three", "four"] {
            fs::write(&staged, content)?;
            publish(root, &staged, &launcher)?;
            let selected = current_app(root)?;
            assert_eq!(fs::read_to_string(&selected)?, content);
            images.push(selected);
        }
        assert!(!images[0].exists() && !images[1].exists());
        assert_eq!(fs::read_to_string(&images[2])?, "three");
        assert_eq!(fs::read_to_string(&images[3])?, "four");
        assert_eq!(fs::read_to_string(other.join(APP))?, "not ours");
        Ok(())
    }

    #[test]
    fn b198_publish_error_preserves_the_working_build() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let staged = root.join("built.exe");
        let launcher = root.join("tool.exe");
        fs::write(&launcher, "launcher")?;
        fs::write(&staged, "good")?;
        publish(root, &staged, &launcher)?;
        let first = current_app(root)?;
        fs::write(&staged, "new")?;
        fs::remove_file(&launcher)?;
        assert!(publish(root, &staged, &launcher).is_err());
        assert_eq!(first, current_app(root)?);
        assert_eq!(fs::read_to_string(first)?, "good");
        assert_eq!(fs::read_dir(root.join(PAYLOADS))?.count(), 1);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn b198_locked_old_image_is_retried() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let file = root.join("stub.exe");
        fs::write(&file, "image")?;
        publish(root, &file, &file)?;
        let first = current_app(root)?;
        let lock = OpenOptions::new().read(true).share_mode(1).open(&first)?;
        publish(root, &file, &file)?;
        publish(root, &file, &file)?;
        assert_eq!(fs::read_to_string(&first)?, "image");
        drop(lock);
        publish(root, &file, &file)?;
        assert!(!first.exists());
        assert_eq!(fs::read_dir(root.join(PAYLOADS))?.count(), 2);
        Ok(())
    }
}
