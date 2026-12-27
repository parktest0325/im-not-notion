//! CMS-05. This test only runs with the disposable fixture in tests/loopback_sftp.py.
use im_not_notion::workspace::{Store, Workspace, WorkspaceProfile};
use std::net::TcpStream;

#[test]
#[ignore = "python tests/loopback_sftp.py"]
fn sftp_workspace() -> anyhow::Result<()> {
    let port = std::env::var("WORKSPACE_TEST_PORT")?.parse::<u16>()?;
    let mut session = ssh2::Session::new()?;
    session.set_timeout(5000);
    session.set_tcp_stream(TcpStream::connect(("127.0.0.1", port))?);
    session.handshake()?;
    session.userauth_password("editor", "test-only")?;
    let site = Workspace::open(
        Store::sftp(session.sftp()?, "/site")?,
        WorkspaceProfile::Innk,
        None,
    )?;
    // B46, B47. These operations run even on an SFTP-only server with no shell.
    assert!(site.info.remote);
    assert!(site.create_directory("blocked-index").is_err());
    assert!(site.create_directory("busy-index").is_err());
    site.create_directory("신규")?;
    // B194. Creating an index is a create-only operation even on SFTP v3.
    let initial = site.folder("신규")?;
    assert_eq!(
        initial.text.as_deref(),
        Some("---\nvisibility: public\n---\n")
    );
    let ssh = Workspace::open(
        Store::ssh(session.clone(), "/site", false)?,
        WorkspaceProfile::Innk,
        None,
    )?;
    // B162. SFTP-only v3 cannot replace a policy without a visibility gap.
    // The read-only old policy stays in place if the capability is absent.
    let original = "---\ntitle: 문서\nvisibility: private\n---\n";
    let updated = original.replace("문서", "개발 기록");
    site.save_folder("분류", &site.folder("분류")?.revision, original)?;
    let checkpoint = site.folder("분류")?;
    assert!(site
        .save_folder("분류", &checkpoint.revision, &updated)
        .is_err());
    assert_eq!(site.folder("분류")?.text.as_deref(), Some(original));
    ssh.save_folder("분류", &checkpoint.revision, &updated)?;
    assert_eq!(site.folder("분류")?.text.as_deref(), Some(updated.as_str()));
    assert!(ssh
        .save_folder("분류", &checkpoint.revision, original)
        .is_err());
    // B189. The raw editor uses the very same protected replacement path.
    let raw = site.read("분류/_index.md")?;
    assert!(raw.fields.is_empty());
    assert!(site
        .save(&raw.path, &raw.revision, original.into())
        .is_err());
    assert_eq!(site.read(&raw.path)?.text, updated);
    let result = ssh.save(&raw.path, &raw.revision, original.into())?;
    assert_eq!(result.text, original);
    assert_eq!(ssh.folder("분류")?.revision, result.revision);
    ssh.save_folder("분류", &result.revision, &updated)?;
    drop(ssh);
    // B193. Remote drafts also accept just the filename.
    let draft = site.create("분류/first.md", "")?;
    assert_eq!(draft.title.as_deref(), Some("first"));
    let body = draft
        .text
        .replace("visibility: draft", "visibility: draft\ntags: [Rust, SSH]");
    let draft = site.save(&draft.path, &draft.revision, format!("{body}태그 검색\n"))?;
    assert_eq!(
        site.search("태그", &["ssh".into(), "rust".into()], true)?[0].file_path,
        draft.path
    );
    site.move_directory("분류", "문서/새 폴더")?;
    assert_eq!(
        site.folder("문서/새 폴더")?.text.as_deref(),
        Some(updated.as_str())
    );
    assert!(site
        .remove_entry("문서/새 폴더/first.md", false, Some("stale"))
        .is_err());
    site.remove_entry("문서", true, None)?;
    assert!(site.search("태그", &[], false)?.is_empty());

    let doc = site.create("개발/test.md", "원격 글")?;
    assert_eq!(site.list("개발")?[0].path, doc.path);
    let link = site.attach(&doc.path, &doc.revision, b"\x89PNG\r\n\x1a\n")?;
    let edited = site.save(&doc.path, &doc.revision, format!("{}![]({link})", doc.text))?;
    assert!(site
        .save(&doc.path, &doc.revision, doc.text.clone())
        .is_err());
    let moved = site.move_post(&edited.path, &edited.revision, "rust/new.md")?;
    assert_eq!(site.read(&moved.path)?.text, moved.text);
    let link = link.replace("test.assets/", "new.assets/");
    assert!(site
        .image(&moved.path, &link)?
        .starts_with("data:image/png;base64,"));
    let blocked = site.create("blocked.md", "original")?;
    assert!(site
        .save(
            &blocked.path,
            &blocked.revision,
            format!("{}reject", blocked.text)
        )
        .is_err());
    assert_eq!(site.read("blocked.md")?.text, blocked.text);
    // A stale site edit must not replace a server-side change. Exercise the same
    // SFTP v3 fallback used for posts, including a brand-new binding.
    let sftp = session.sftp()?;
    let path = std::path::Path::new("/.inn_server_config.json");
    let save = |text: &str, expected: Option<&str>| {
        im_not_notion::sftp_file::write_checked(&sftp, path, text.as_bytes(), expected, 0o600)
    };
    save("original", None)?;
    save("updated", Some("original"))?;
    let error = save("third", Some("original")).unwrap_err();
    assert!(error.is::<im_not_notion::workspace::Conflict>());
    let mut observed = String::new();
    std::io::Read::read_to_string(&mut sftp.open(path)?, &mut observed)?;
    assert_eq!(observed, "updated");
    drop(sftp);
    drop(site);
    session.disconnect(None, "fixture complete", None)?;
    Ok(())
}
