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
