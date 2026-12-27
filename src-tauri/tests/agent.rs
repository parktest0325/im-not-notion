//! B53, CMS-20. The Python fixture runs the actual helper beside a disposable blog.
use im_not_notion::workspace::{
    Conflict, FolderScan, FolderStats, Store, Workspace, WorkspaceProfile,
};
use std::{env, fs, net::TcpStream, path::PathBuf};

fn counts(site: &Workspace, directory: &str) -> anyhow::Result<FolderStats> {
    let mut job = FolderScan::start(site, directory)?;
    loop {
        if let Some(data) = job.advance(site)? {
            return Ok(data);
        }
    }
}

#[test]
#[ignore = "python tests/loopback_agent.py"]
fn b53_agent_workspace() -> anyhow::Result<()> {
    let port = env::var("WORKSPACE_TEST_PORT")?.parse::<u16>()?;
    let disk = PathBuf::from(env::var("WORKSPACE_TEST_SITE")?).join("content");
    let mut session = ssh2::Session::new()?;
    session.set_timeout(5000);
    session.set_tcp_stream(TcpStream::connect(("127.0.0.1", port))?);
    session.handshake()?;
    session.userauth_password("editor", "test-only")?;
    let open = |root, enabled| {
        Workspace::open(
            Store::ssh(session.clone(), root, enabled)?,
            WorkspaceProfile::Innk,
            None,
        )
    };
    // No opt-in, no helper, exec unavailable or a protocol mismatch all retain SFTP.
    for (root, enabled) in [
        ("/site", false),
        ("/missing", true),
        ("/denied", true),
        ("/old", true),
    ] {
        let normal = open(root, enabled)?;
        assert!(!normal.info.agent);
        let doc = normal.read("plain.md")?;
        let offset = doc.text.find("🚀").unwrap() as u32;
        let (saved, _) = normal.save_edits(
            &doc.path,
            &doc.revision,
            vec![(offset, offset + 4, "🌙".into())],
        )?;
        assert_eq!(saved.text, doc.text.replace("🚀", "🌙"));
    }
    let site = open("/site/", true)?;
    assert!(site.info.agent && site.info.remote);
    // B54. Agent acceleration cannot switch the engine or grant server tools.
    let basic = open("/site", false)?;
    assert_eq!(site.info.capabilities, basic.info.capabilities);
    assert!(site.info.capabilities.terminal && site.info.capabilities.file_explorer);
    assert!(site.info.capabilities.plugins && site.info.capabilities.server_restart);
    assert!(!site.info.capabilities.cron);
    // B168. The same menu and lock indicators on SFTP, agent and legacy replies.
    assert!(site.info.capabilities.folder_navigation);
    for (client, path) in [
        (&site, "menu"),
        (&basic, "plain-order"),
        (&site, "stale-order"),
        (&site, "legacy-order"),
        (&site, "legacy-order"),
    ] {
        let entries = client.editor_entries(path)?;
        assert_eq!(
            entries
                .iter()
                .map(|(e, _)| e.name.as_str())
                .collect::<Vec<_>>(),
            ["zeta", "_alpha", "post.md"]
        );
        let flags = entries[2].1.unwrap();
        assert!(flags.protected && flags.individual == Some(false));
        assert_eq!(
            flags.visibility,
            inn_agent::frontmatter::Publication::Private
        );
    }
    // B191. Distinguish a leading underscore on a directory from one on a file.
    let hits = site.search("Mark191", &[], false)?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file_path, "_work/__deep/post.md");
    // B192. Same saved documents over SSH and plain SFTP. Older protocol-1
    // helpers must fall back once, then skip unsupported inventory requests.
    let summary = counts(&site, "_summary")?;
    assert_eq!((summary.direct.folders, summary.total.folders), (1, 2));
    let raw = &summary.total.posts;
    assert_eq!((raw.public, raw.private, raw.draft), (2, 1, 1));
    assert_eq!(summary.total.nested.public, 1);
    assert_eq!(summary.total.nested.private, 2);
    assert_eq!(summary, counts(&basic, "plain-summary")?);
    assert_eq!(summary, counts(&site, "old-summary")?);
    assert_eq!(summary, counts(&site, "old-summary")?);
    drop(basic);
    assert_eq!(session.timeout(), 5000);
    let doc = site.read("한글/long.md")?;
    assert_eq!(doc.text.len(), 102400);
    assert_eq!(site.read(&doc.path)?.text, doc.text);
    let (same, _) = site.save_edits(&doc.path, &doc.revision, vec![])?;
    assert_eq!(same.revision, doc.revision);

    let offset = doc.text.find("🚀").unwrap() as u32;
    let (saved, submitted) = site.save_edits(
        &doc.path,
        &doc.revision,
        vec![(offset, offset + 4, "🌙".into())],
    )?;
    assert_eq!(saved.text, doc.text.replace("🚀", "🌙"));
    assert_eq!(saved.revision, submitted);
    assert_eq!(site.read(&doc.path)?.text, saved.text);
    assert_eq!(fs::read_to_string(disk.join(&doc.path))?, saved.text);
    assert!(site
        .save_edits(&doc.path, &doc.revision, vec![])
        .unwrap_err()
        .is::<Conflict>());
    let end = saved.text.len() as u32;
    let (edited, _) = site.save_edits(
        &doc.path,
        &saved.revision,
        vec![
            (offset, offset + 4, "🎯".into()),
            (end - 2, end, " 고침\r\n".into()),
        ],
    )?;
    assert!(edited.text.contains("🎯"));
    assert!(edited.text.ends_with(" 고침\r\n"));
    let matches = site.search("고침", &["Rust".into(), "기술".into()], true)?;
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].file_path, doc.path);
    assert!(!matches[0].is_hidden);
    assert!(site.search("고침", &["missing".into()], true)?.is_empty());

    // A same-length external edit must block publication without a full SFTP read.
    let other = edited.text.replace("고침", "외부");
    fs::write(disk.join(&doc.path), &other)?;
    let err = site
        .save_edits(
            &doc.path,
            &edited.revision,
            vec![(offset, offset + 4, "✏".into())],
        )
        .unwrap_err();
    assert!(err.is::<Conflict>());
    assert_eq!(fs::read_to_string(disk.join(&doc.path))?, other);
    assert_eq!(site.read(&doc.path)?.text, other);
    fs::remove_file(disk.join(&doc.path))?;
    assert!(site
        .save(&doc.path, &inn_agent::revision(&other), edited.text)
        .unwrap_err()
        .is::<Conflict>());
    assert!(!disk.join(&doc.path).exists());

    // If the helper commits and the response is interrupted the editor must not
    // retry via SFTP. A reload recovers the actual revision.
    let lost = site.read("lost.md")?;
    let changed = format!("{}written once", lost.text);
    assert!(site
        .save(&lost.path, &lost.revision, changed.clone())
        .is_err());
    assert_eq!(site.read(&lost.path)?.text, changed);
    assert_eq!(session.timeout(), 5000);

    // An old innk article receives its first ID independently of an edit at EOF.
    let old = site.read("old.md")?;
    let len = old.text.len() as u32;
    let (with_id, submitted) =
        site.save_edits(&old.path, &old.revision, vec![(len, len, "끝".into())])?;
    assert_ne!(submitted, with_id.revision);
    assert_eq!(with_id.text.matches("id: ").count(), 1);
    assert!(with_id.text.ends_with("끝"));
    assert_eq!(site.read(&old.path)?.text, with_id.text);

    let hugo = Workspace::configured_hugo(
        Store::ssh(session.clone(), "/site", true)?,
        "hidden",
        "static",
    )?;
    // B192. The visible directory does not yet exist.
    let stats = counts(&hugo, "posts")?;
    assert_eq!(
        (stats.total.posts.public, stats.total.posts.private),
        (0, 1)
    );
    // B189. The page can be large and can live under the hidden root.
    // Opening the form after the tab must only check its hash.
    let index = "posts/_index.md";
    let body = format!("---\ntitle: Page\nweight: 12\n---\n{}", "x".repeat(100_000));
    fs::write(disk.join("hidden").join(index), &body)?;
    let raw = hugo.read(index)?;
    assert!(raw.hidden && raw.fields.is_empty());
    let form = hugo.folder("posts")?;
    assert_eq!(form.text.as_deref(), Some(body.as_str()));
    let updated = body.replace("weight: 12", "weight: -7");
    hugo.save_folder("posts", &form.revision, &updated)?;
    assert_eq!(hugo.read(index)?.text, updated);
    assert!(!disk.join(index).exists());
    assert_eq!(
        fs::read_to_string(disk.join("hidden").join(index))?,
        updated
    );
    assert!(hugo
        .save(index, &raw.revision, body)
        .unwrap_err()
        .is::<Conflict>());
    let hidden = hugo.read("posts/note.md")?;
    assert!(hidden.hidden);
    hugo.toggle_hugo_hidden(&hidden.path, true)?;
    assert!(!hugo.read(&hidden.path)?.hidden);
    hugo.toggle_hugo_hidden(&hidden.path, false)?;
    assert!(hugo.read(&hidden.path)?.hidden);
    let hits = hugo.search("Hugo contents", &["toml".into()], true)?;
    assert_eq!(hits.len(), 1);
    assert!(hits[0].is_hidden);
    assert_eq!(hits[0].file_path, hidden.path);
    let saved = hugo.save(&hidden.path, &hidden.revision, format!("{}!", hidden.text))?;
    assert!(saved.hidden);
    assert_eq!(
        fs::read_to_string(disk.join("hidden/posts/note.md"))?,
        saved.text
    );
    assert!(!disk.join("posts/note.md").exists());
    drop(hugo);
    drop(site);
    session.disconnect(None, "fixture complete", None)?;
    Ok(())
}
