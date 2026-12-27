//! B192. Counts of saved documents, never a request to open or change them.
use im_not_notion::workspace::{FolderScan, FolderStats, Store, Workspace, WorkspaceProfile::*};
use std::{fs, path::Path};

fn counts(site: &Workspace, directory: &str) -> anyhow::Result<FolderStats> {
    let mut scan = FolderScan::start(site, directory)?;
    loop {
        if let Some(stats) = scan.advance(site)? {
            return Ok(stats);
        }
    }
}

fn write(base: &Path, relative: &str, text: &str) -> anyhow::Result<()> {
    let file = base.join(relative);
    fs::create_dir_all(file.parent().unwrap())?;
    fs::write(file, text)?;
    Ok(())
}

#[test]
fn b192_ordinary_and_effective_states_are_independent_of_the_edited_folder() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    write(dir, "config.toml", "content_dir='content'\n")?;
    let root = dir.join("content/_memo");
    for (file, header) in [
        ("_index.md", "visibility: draft"),
        ("a.md", "visibility: public\nprotected: true"),
        ("b.md", "visibility: private"),
        ("c.md", "title: No explicit visibility"),
        ("bad.md", "visibility: broken"),
        ("inner/_index.md", "visibility: private"),
        ("inner/read.md", "visibility: public"),
        ("inner/deep/_index.md", "visibility: draft"),
        ("inner/deep/wip.md", "visibility: private"),
        ("bundle/index.md", "visibility: public"),
        ("_ignored.md", "visibility: public"),
        ("a.assets/not-an-article.md", "visibility: public"),
        (".hidden/ignored.md", "visibility: public"),
    ] {
        write(&root, file, &format!("---\n{header}\n---\n본문\n"))?;
    }
    write(&root, "bundle/images/figure.PNG", "content")?;
    write(&root, "bundle/snapshot.html", "not a post")?;
    fs::create_dir_all(root.join("empty"))?;
    let site = Workspace::open(Store::local(dir)?, Innk, None)?;
    let revision = site.folder("_memo")?.revision;
    let data = counts(&site, "_memo")?;
    assert_eq!((data.direct.folders, data.total.folders), (3, 4));
    let immediate = data.direct.posts;
    assert_eq!(
        (
            immediate.public,
            immediate.private,
            immediate.draft,
            immediate.unknown
        ),
        (1, 1, 1, 1)
    );
    let raw = data.total.posts;
    let applied = data.total.nested;
    assert_eq!(
        (raw.public, raw.private, raw.draft, raw.unknown),
        (3, 2, 1, 1)
    );
    assert_eq!(
        (
            applied.public,
            applied.private,
            applied.draft,
            applied.unknown
        ),
        (2, 2, 2, 1)
    );
    assert_eq!(counts(&site, "_memo/empty")?, FolderStats::default());
    assert_eq!(site.folder("_memo")?.revision, revision);
    assert!(!root.join("empty/_index.md").exists());
    write(&root, "inner/_index.md", "---\nvisibility: invalid\n---\n")?;
    assert_eq!(counts(&site, "_memo")?.total.nested.draft, 3);
    write(&root, "extra.md", "---\nvisibility: public\n---\n")?;
    assert_eq!(counts(&site, "_memo")?.direct.posts.public, 2);
    assert_eq!(counts(&site, "")?.total.nested.public, 0);
    for bad in [
        "_memo/..",
        "_memo/_index.md",
        "_memo/a.assets",
        "/outside",
        "no-such-dir",
    ] {
        assert!(counts(&site, bad).is_err(), "{bad}");
    }
    // A directory in the place of _index.md invalidates the policy. It must
    // never contribute a new folder or count descendants as publicly readable.
    fs::create_dir_all(root.join("broken/_index.md"))?;
    write(&root, "broken/visible.md", "---\nvisibility: public\n---\n")?;
    let broken = counts(&site, "_memo")?;
    assert_eq!(broken.total.folders, 5);
    assert_eq!(broken.total.nested.draft, 4);
    let another = Workspace::open(Store::local(dir)?, Innk, None)?;
    assert!(FolderScan::start(&site, "_memo")?
        .advance(&another)
        .is_err());
    Ok(())
}

#[test]
fn b192_respects_section_routes_and_keeps_real_images_categories() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    write(dir,"config.toml", "content_dir='content'\nsections=[{id='blog',label='Blog',folder='blog'},{id='projects',label='Projects',layout='cards',folder='projects'}]")?;
    for path in [
        "other/outside.md",
        "blog/index.md",
        "blog/images/text.md",
        "projects/index.md",
        "projects/one.md",
    ] {
        write(
            dir,
            &format!("content/{path}"),
            "---\nvisibility: public\n---\n",
        )?;
    }
    let site = Workspace::open(Store::local(dir)?, Innk, None)?;
    let root = counts(&site, "")?;
    assert_eq!(
        (
            root.direct.folders,
            root.total.folders,
            root.total.posts.public
        ),
        (2, 3, 3)
    );
    assert_eq!(counts(&site, "projects")?.direct.posts.public, 1);
    assert!(counts(&site, "other").is_err());
    Ok(())
}

#[test]
fn b192_hugo_merges_hidden_content_and_does_not_inherit_page_draft() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let root = dir.join("content");
    for (path, body) in [
        ("blog/_index.md", "---\ndraft: true\n---\n"),
        ("blog/live.md", "no header\n"),
        ("blog/posts/a.md", "+++\ndraft = true\n+++\n"),
        ("blog/posts/b.md", "{\"draft\":false}\ntext"),
        ("blog/posts/c.md", "---\ndraft: yes-please\n---\n"),
        ("hidden/blog/live.md", "duplicate hidden entry"),
        ("hidden/blog/posts/d.md", "hidden but readable"),
        ("hidden/blog/only/secret.md", "---\ndraft: true\n---\n"),
    ] {
        write(&root, path, body)?;
    }
    let site = Workspace::configured_hugo(Store::local(dir)?, "hidden", "static")?;
    let data = counts(&site, "blog")?;
    assert_eq!((data.direct.folders, data.total.folders), (2, 2));
    assert_eq!(data.total.posts, data.total.nested);
    let raw = data.total.posts;
    assert_eq!(
        (raw.public, raw.private, raw.draft, raw.unknown),
        (2, 1, 2, 1)
    );
    assert_eq!(counts(&site, "blog/only")?.total.posts.draft, 1);
    assert_eq!(counts(&site, "")?.direct.folders, 1);
    assert!(counts(&site, "absent").is_err());
    Ok(())
}
