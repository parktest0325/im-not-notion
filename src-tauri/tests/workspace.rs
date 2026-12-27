//! CMS-02, CMS-03, CMS-06, CMS-07, CMS-08, B43.
use im_not_notion::workspace::{
    Conflict, FolderField, FolderSpec, Store, TreeMode, Workspace, WorkspaceProfile::*,
};
use std::fs;
use tempfile::{tempdir, TempDir};

const IMG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn site() -> (TempDir, Workspace) {
    let root = tempdir().unwrap();
    fs::create_dir(root.path().join("articles")).unwrap();
    fs::write(
        root.path().join("config.toml"),
        "content_dir = './articles/'\n",
    )
    .unwrap();
    let editor = Workspace::open(Store::local(root.path()).unwrap(), Innk, None).unwrap();
    (root, editor)
}

// B193. Only the final .md is omitted and names never include the parent path.
#[test]
fn b193_untitled_drafts_take_the_filename_once() -> anyhow::Result<()> {
    let (root, editor) = site();
    let note = editor.create("한글 경로/메모.v2.md", "  \t")?;
    assert_eq!(note.title.as_deref(), Some("메모.v2"));
    assert!(note.text.contains("visibility: draft"));
    assert!(note.text.contains("id: "));
    assert!(editor.create(&note.path, "다른 제목").is_err());
    let moved = "다른 곳/later.md";
    editor.move_post(&note.path, &note.revision, moved)?;
    assert_eq!(editor.read(moved)?.text, note.text);
    assert!(!root.path().join("articles/다른 곳/_index.md").exists());
    let custom = editor.create("notes/index.md", "  제목: #1  ")?;
    assert_eq!(custom.title.as_deref(), Some("제목: #1"));
    assert!(editor.create("empty/.md", "").is_err());
    assert!(editor.create("../unsafe.md", "").is_err());
    Ok(())
}

// B194. Initialize only requested content folders, not pre-existing directories or attachments.
#[test]
fn b194_new_indexes_are_neutral_and_cannot_replace_existing_policies() -> anyhow::Result<()> {
    let (root, editor) = site();
    let content = root.path().join("articles");
    for policy in ["private", "draft"] {
        let dir = content.join(policy);
        fs::create_dir(&dir)?;
        let parent = format!("---\nvisibility: {policy}\nweight: 47\n---\n");
        fs::write(dir.join("_index.md"), &parent)?;
        let path = format!("{policy}/새 폴더");
        editor.create_directory(&path)?;
        let doc = editor.folder(&path)?;
        assert_eq!(doc.text.as_deref(), Some("---\nvisibility: public\n---\n"));
        assert_eq!(doc.inherited, policy);
        let child = "---\nvisibility: private\nweight: 2\n---\n";
        editor.save_folder(&path, &doc.revision, child)?;
        assert!(editor.create_directory(&path).is_err());
        assert_eq!(editor.folder(&path)?.text.as_deref(), Some(child));
        assert_eq!(fs::read_to_string(dir.join("_index.md"))?, parent);
        assert!(editor.list(&path)?.is_empty());
        assert_eq!(editor.editor_entries(&path)?[0].0.name, "_index.md");
    }
    let note = editor.create("notes/post.md", "")?;
    editor.attach(&note.path, &note.revision, IMG)?;
    for folder in ["notes", "notes/post.assets"] {
        assert!(!content.join(folder).join("_index.md").exists());
    }
    let temp = tempdir()?;
    let markdown = Workspace::open(Store::local(temp.path())?, Markdown, None)?;
    markdown.create_directory("plain")?;
    assert!(fs::read_dir(temp.path().join("plain"))?.next().is_none());
    fs::write(temp.path().join("hugo.toml"), "contentDir='content'")?;
    fs::create_dir(temp.path().join("content"))?;
    let hugo = Workspace::open(Store::local(temp.path())?, Hugo, None)?;
    hugo.create_directory("dev")?;
    assert_eq!(
        hugo.folder("dev")?.text.as_deref(),
        Some("---\ndraft: false\n---\n")
    );
    Ok(())
}

#[test]
fn b169_visited_addresses_round_trip_through_the_innk_engine() {
    let (_dir, workspace) = site();
    for (page, stem) in [
        ("/blog/docs/%ED%95%9C%20%EA%B8%80/", "docs/한 글"),
        ("/blog/c%2B%2B/a%23b/", "c++/a#b"),
        ("/blog/100%25/", "100%"),
        ("/projects/inn/", "projects/inn"),
    ] {
        assert_eq!(
            workspace.visit_candidates(page).unwrap(),
            [format!("{stem}.md"), format!("{stem}/index.md")]
        );
    }
    assert_eq!(
        workspace.visit_candidates("/blog/notes/index/").unwrap(),
        ["notes/index/index.md"]
    );
    // B191. An underscore-prefixed URL can be a bundle, never _index.md.
    for name in ["_index", "_memo", "_"] {
        assert_eq!(
            workspace
                .visit_candidates(&format!("/blog/{name}/"))
                .unwrap(),
            [format!("{name}/index.md")]
        );
    }
    for invalid in [
        "/",
        "/blog/",
        "/projects/",
        "/guestbook/",
        "/unknown/a/",
        "https://example.com/blog/b/",
        "/blog/projects/a/",
        "/blog/../x/",
        "/blog/%2e%2e/x/",
        "/blog/%2Foutside/",
        "/blog/a%5Cb/",
        "/blog/a%00/",
        "/blog/a//b/",
        "/blog/a/?pw=x",
        "/blog/a/#x",
        "/blog/_index.md/page/",
        "/blog/entry.assets/pic/",
        "/blog/./",
        "//blog/entry/",
    ] {
        assert!(workspace.visit_candidates(invalid).is_err(), "{invalid}");
    }
    for invalid in [
        "../entry.md",
        "entry.txt",
        "/article.md",
        ".hidden/entry.md",
        "a/_index.md",
    ] {
        assert!(workspace.check_visit_post(invalid).is_err(), "{invalid}");
    }
}

// B181. Signed snapshots and generated images follow the same bundle on move and delete.
#[test]
fn b181_remove_only_a_linked_innk_snapshot() -> anyhow::Result<()> {
    for directory in [true, false] {
        let (root, site) = site();
        let doc = site.create("archive/web/page/index.md", "Example")?;
        let text = format!(
            "{}\n[copy](./snapshot.html)\n![image](./images/web-x.png)",
            doc.text
        );
        let doc = site.save(&doc.path, &doc.revision, text)?;
        let base = root.path().join("articles");
        let folder = base.join("archive/web/page");
        fs::create_dir(folder.join("images"))?;
        fs::write(folder.join("images/web-x.png"), IMG)?;
        fs::write(
            folder.join("snapshot.html"),
            b"<!-- INN Wayback v3 -->\n<html>ok</html>",
        )?;
        let doc = site.move_post(&doc.path, &doc.revision, "notes/page/index.md")?;
        let dest = base.join("notes/page");
        assert!(dest.join("snapshot.html").is_file() && dest.join("images/web-x.png").is_file());
        let path = if directory { "notes/page" } else { &doc.path };
        site.remove_entry(path, directory, Some(&doc.revision))?;
        assert!(!dest.join("snapshot.html").exists() && !dest.join("images").exists());
    }
    let (root, site) = site();
    let doc = site.create("user/index.md", "Other")?;
    let page = root.path().join("articles/user/snapshot.html");
    fs::write(&page, "unrelated")?;
    let doc = site.save(
        &doc.path,
        &doc.revision,
        format!("{}\n[x](./snapshot.html)", doc.text),
    )?;
    assert!(site.remove_entry("user", true, None).is_err());
    site.remove_entry(&doc.path, false, Some(&doc.revision))?;
    assert_eq!(fs::read_to_string(page)?, "unrelated");
    Ok(())
}

// B88. A revision belongs to the document; its attachments follow that revision.
#[test]
fn b88_upload_move_replace_undo_and_delete() -> anyhow::Result<()> {
    for (file, dest, folder) in [
        ("a/한 글.md", "b/사진 #1.md", "b/사진 #1.assets"),
        (
            "a/bundle/index.md",
            "b/renamed/index.md",
            "b/renamed/images",
        ),
    ] {
        let (root, site) = site();
        let base = root.path().join("articles");
        let doc = site.create(file, "Example")?;
        let link = site.attach(file, &doc.revision, IMG)?;
        let name = link.rsplit('/').next().unwrap();
        let first = format!(
            "{}![one](./{link} \"caption\"){{width=50%}}\n\n![two]({link})",
            doc.text
        );
        let doc = site.save(file, &doc.revision, first)?;
        let doc = site.move_post(file, &doc.revision, dest)?;
        assert!(!base.join(file).exists());
        let img = base.join(folder).join(name);
        assert_eq!(fs::read(&img)?, IMG);
        let link = doc
            .text
            .split("![two](")
            .nth(1)
            .unwrap()
            .trim_end_matches(')');
        assert!(site.image(dest, link)?.starts_with("data:image/png"));
        let single = doc.text.split("![two]").next().unwrap().to_owned();
        let single = site.save(dest, &doc.revision, single)?;
        assert!(img.exists());
        let replacement = site.attach(dest, &single.revision, b"GIF89a\x00\x00")?;
        let changed = single.text.replace(link, &replacement);
        let new = base
            .join(folder)
            .join(replacement.rsplit('/').next().unwrap());
        let replaced = site.save(dest, &single.revision, changed)?;
        assert!(!img.exists() && new.exists());
        let restored = site.save(dest, &replaced.revision, single.text)?;
        assert_eq!(fs::read(&img)?, IMG);
        assert!(!new.exists());
        let redone = site.save(dest, &restored.revision, replaced.text)?;
        assert!(!img.exists() && new.exists());
        site.remove_entry(dest, false, Some(&redone.revision))?;
        assert!(!base.join(dest).exists() && !base.join(folder).exists());
    }
    Ok(())
}

#[test]
fn b88_existing_svg_follows_the_post_and_can_be_restored() -> anyhow::Result<()> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let (root, site) = site();
    let doc = site.create("diagram.md", "Diagram")?;
    let dir = root.path().join("articles");
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"/>"#;
    fs::create_dir(dir.join("diagram.assets"))?;
    fs::write(dir.join("diagram.assets/icon.svg"), svg)?;
    let body = format!(
        "{}![icon](./diagram.assets/icon.svg){{align=center}}",
        doc.text
    );
    let saved = site.save(&doc.path, &doc.revision, body)?;
    let moved = site.move_post(&saved.path, &saved.revision, "art/shape.md")?;
    let link = "./shape.assets/icon.svg";
    assert!(moved.text.contains(link));
    let preview = format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg));
    assert_eq!(site.image(&moved.path, link)?, preview);
    let cleared = site.save(&moved.path, &moved.revision, doc.text)?;
    let new_file = dir.join("art/shape.assets/icon.svg");
    assert!(!new_file.exists());
    assert_eq!(site.image(&moved.path, link)?, preview);
    site.save(&moved.path, &cleared.revision, moved.text)?;
    assert_eq!(fs::read(new_file)?, svg);
    Ok(())
}

#[test]
fn b88_discard_and_conflicts_preserve_other_editors_files() -> anyhow::Result<()> {
    let (root, site) = site();
    let doc = site.create("guide.md", "Guide")?;
    let dir = root.path().join("articles");
    let pending = site.attach(&doc.path, &doc.revision, IMG)?;
    let kept = site.attach(&doc.path, &doc.revision, IMG)?;
    fs::write(dir.join("guide.assets/manual.png"), IMG)?;
    let original = format!("{}![one]({kept})", doc.text);
    fs::write(dir.join("guide.md"), &original)?;
    assert!(site
        .save(&doc.path, &doc.revision, doc.text.clone())
        .is_err());
    assert!(dir.join(&pending).exists() && dir.join(&kept).exists());
    site.discard_images(&doc.path)?;
    assert!(!dir.join(&pending).exists() && dir.join(&kept).exists());
    assert!(dir.join("guide.assets/manual.png").exists());
    let current = site.read("guide.md")?;
    let text = format!("{}![one][asset]\n\n[asset]: <./{kept}>", doc.text);
    let referenced = site.save(&doc.path, &current.revision, text)?;
    assert!(dir.join(&kept).exists());
    fs::write(
        dir.join("guide.md"),
        format!("{}\nexternal", referenced.text),
    )?;
    assert!(site
        .save(&doc.path, &referenced.revision, doc.text.clone())
        .is_err());
    assert!(dir.join(&kept).exists());
    let actual = site.read("guide.md")?;
    site.save(&doc.path, &actual.revision, doc.text)?;
    assert!(!dir.join(&kept).exists() && dir.join("guide.assets/manual.png").exists());
    Ok(())
}

#[test]
fn b88_only_dedicated_attachments_and_never_markdown_examples() -> anyhow::Result<()> {
    let (root, site) = site();
    let doc = site.create("book/index.md", "Book")?;
    let dir = root.path().join("articles/book");
    fs::create_dir(dir.join("images"))?;
    fs::write(dir.join("images/demo.png"), IMG)?;
    assert!(site.list("book")?.iter().all(|e| e.name != "images"));
    assert!(site.move_directory("book/images", "pictures").is_err());
    assert!(site.remove_entry("book/images", true, None).is_err());
    fs::write(dir.join("sibling.png"), IMG)?;
    let body = format!(
        "{}![adjacent](sibling.png)\n\n~~~md\n![](images/demo.png)\n~~~\n",
        doc.text
    );
    let saved = site.save(&doc.path, &doc.revision, body)?;
    let cleared = site.save(&doc.path, &saved.revision, doc.text)?;
    assert!(dir.join("images/demo.png").exists() && dir.join("sibling.png").exists());
    fs::write(dir.join("images/other.md"), "unrelated")?;
    assert!(site.list("book")?.iter().any(|e| e.name == "images"));
    assert!(site.move_directory("book/images", "pictures").is_err());
    assert!(site
        .remove_entry(&doc.path, false, Some(&cleared.revision))
        .is_err());
    assert!(dir.join("images/other.md").exists() && dir.join("index.md").exists());
    fs::remove_file(dir.join("images/demo.png"))?;
    site.move_directory("book/images", "pictures")?;
    assert!(root.path().join("articles/pictures/other.md").exists());
    Ok(())
}

#[test]
fn local_discovery_uses_the_configuration_instead_of_a_profile_prompt() {
    let (root, _) = site();
    let discover = |config| Workspace::discover(Store::local(root.path()).unwrap(), config);
    assert_eq!(discover(None).unwrap().info.profile, Innk);
    fs::write(root.path().join("hugo.toml"), "contentDir='articles'").unwrap();
    assert!(discover(None).is_err());
    assert_eq!(discover(Some("hugo.toml")).unwrap().info.profile, Hugo);
    assert_eq!(discover(Some("config.toml")).unwrap().info.profile, Innk);
    let plain = tempdir().unwrap();
    assert_eq!(
        Workspace::discover(Store::local(plain.path()).unwrap(), None)
            .unwrap()
            .info
            .profile,
        Markdown
    );
}

#[test]
fn registered_hugo_editor_uses_legacy_hidden_and_static_paths() {
    let root = tempdir().unwrap();
    fs::create_dir_all(root.path().join("content/unlisted/blog")).unwrap();
    let hidden = root.path().join("content/unlisted/blog/page.md");
    fs::write(&hidden, "before").unwrap();
    let mut editor =
        Workspace::configured_hugo(Store::local(root.path()).unwrap(), "unlisted", "static")
            .unwrap();
    editor.set_site_url("https://blog.example/Root");
    let post = editor.read("blog/page.md").unwrap();
    assert!(post.hidden);
    assert_eq!(
        post.page_url.as_deref(),
        Some("https://blog.example/Root/unlisted/blog/page/")
    );
    let saved = editor
        .save(&post.path, &post.revision, "after".into())
        .unwrap();
    assert!(saved.hidden);
    assert_eq!(saved.page_url, post.page_url);
    assert_eq!(fs::read_to_string(hidden).unwrap(), "after");
    assert!(!root.path().join("content/blog/page.md").exists());
    let link = editor.attach(&saved.path, &saved.revision, IMG).unwrap();
    assert!(link.starts_with("/blog/page.md/"));
    assert!(editor
        .image(&saved.path, &link)
        .unwrap()
        .starts_with("data:image/png;base64,"));
}

#[test]
fn image_preview_is_limited_to_the_posts_assets() {
    let (_root, editor) = site();
    let first = editor.create("rust/first.md", "제목").unwrap();
    let other = editor.create("rust/other.md", "두 번째").unwrap();
    let link = editor.attach(&first.path, &first.revision, IMG).unwrap();
    assert!(editor
        .image(&first.path, &link)
        .unwrap()
        .starts_with("data:image/png;base64,"));
    assert!(editor.image(&other.path, &link).is_err());
    assert!(editor
        .image(&first.path, "first.assets/%2e%2e/other.md")
        .is_err());
}

#[test]
fn markdown_stays_plain_and_is_scoped_to_the_folder() {
    let root = tempdir().unwrap();
    let editor = Workspace::open(Store::local(root.path()).unwrap(), Markdown, None).unwrap();
    let post = editor.create("a/hello.md", "제목").unwrap();
    assert_eq!(post.text, "# 제목\n\n");
    for path in [
        "../escape.md",
        "/absolute.md",
        "C:/windows.md",
        "x//y.md",
        "folder/./z.md",
        ".git/config.md",
        "x\\..\\escape.md",
        "test.md:other.md",
        "config.toml",
        "COM1.md",
    ] {
        assert!(editor.create(path, "잘못된 경로").is_err(), "{path}");
        assert!(editor.read(path).is_err(), "{path}");
    }
    assert!(editor.create("a/hello.md", "중복").is_err());
    assert_eq!(editor.list("").unwrap()[0].name, "a");
    assert_eq!(editor.list("a").unwrap()[0].path, "a/hello.md");
    assert_eq!(editor.read("a/hello.md").unwrap().text, post.text);
}

#[test]
fn hugo_keeps_existing_frontmatter_and_static_links() {
    let root = tempdir().unwrap();
    let folder = root.path();
    fs::create_dir_all(folder.join("docs/blog")).unwrap();
    fs::write(
        folder.join("hugo.toml"),
        "contentDir='docs'\nstaticDir='public-assets'",
    )
    .unwrap();
    let editor = Workspace::open(Store::local(folder).unwrap(), Hugo, None).unwrap();
    let old = "---\r\ntitle: Hi # comment\r\nbookHidden: true\r\nweight: 22\r\n---\r\n본문";
    fs::write(folder.join("docs/blog/_index.md"), old).unwrap();
    let page = editor.read("blog/_index.md").unwrap();
    let changed = old.replace("Hi", "Hello");
    editor
        .save(&page.path, &page.revision, changed.clone())
        .unwrap();
    assert_eq!(editor.read(&page.path).unwrap().text, changed);
    let post = editor.create("blog/new.md", "Hello").unwrap();
    assert!(post.text.contains("draft: true\n"));
    assert!(!post.text.contains("visibility:") && !post.text.contains("\nid:"));
    let link = editor.attach(&post.path, &post.revision, IMG).unwrap();
    assert!(link.starts_with("/blog/new.md/"));
    assert_eq!(
        fs::read(folder.join(format!("public-assets{link}"))).unwrap(),
        IMG
    );
    let saved = editor
        .save(
            &post.path,
            &post.revision,
            format!("{}![]({link})", post.text),
        )
        .unwrap();
    let moved = editor
        .move_post(&saved.path, &saved.revision, "blog/other.md")
        .unwrap();
    assert!(moved.text.contains(&link.replace("/new.md/", "/other.md/")));
    assert!(Workspace::open(Store::local(folder).unwrap(), Innk, Some("hugo.toml")).is_err());
}

#[test]
fn settings_are_read_relative_to_site_and_not_returned() {
    let (root, editor) = site();
    assert_eq!(editor.info.content_dir, "articles");
    let open = |config| Workspace::open(Store::local(root.path()).unwrap(), Innk, config);
    fs::create_dir(root.path().join("setup")).unwrap();
    let path = root.path().join("setup/demo.toml");
    fs::write(&path, "content_dir='articles'\nextra='sentinel'").unwrap();
    let nested = open(Some("setup/demo.toml")).unwrap();
    assert!(!serde_json::to_string(&nested.info)
        .unwrap()
        .contains("sentinel"));
    assert_ne!(editor.info.id, nested.info.id);
    fs::write(&path, "content_dir='../unrelated'").unwrap();
    assert!(open(Some("setup/demo.toml")).is_err());
    fs::write(
        &path,
        "content_dir='articles'\npost_password_hash='sentinel'",
    )
    .unwrap();
    assert!(!open(Some("setup/demo.toml"))
        .err()
        .unwrap()
        .to_string()
        .contains("sentinel"));
    assert!(Workspace::open(Store::local(root.path()).unwrap(), Hugo, None).is_err());
}

// B79. The local innk engine creates a new salt each time, even for a remote workspace.
#[test]
fn only_innk_generates_password_hashes_for_the_post() {
    let (root, editor) = site();
    assert!(editor.hash_post_password("").is_err());
    let password = "P@ssw0rd";
    let hash = editor.hash_post_password(password).unwrap();
    assert!(hash.starts_with("$argon2id$"));
    assert_ne!(hash, editor.hash_post_password(password).unwrap());

    let post = editor.create("locked.md", "보호 글").unwrap();
    let text = post.text.replace(
        "visibility: draft",
        &format!("visibility: private\npassword_hash: \"{hash}\""),
    );
    let saved = editor.save(&post.path, &post.revision, text).unwrap();
    assert!(saved.hidden);
    assert!(saved.text.contains(&hash));
    assert!(editor.editor_entries("").unwrap()[0].1.unwrap().protected);
    let hits = editor.search("보호 글", &[], false).unwrap();
    assert!(hits[0].is_hidden && !hits[0].is_draft);
    assert_eq!(
        hits[0].lock,
        Some(im_not_notion::workspace::PostLock::Individual)
    );
    let source = fs::read_to_string(root.path().join("articles/locked.md")).unwrap();
    assert_eq!(source, saved.text);
    assert!(!source.contains(password));

    fs::write(root.path().join("hugo.toml"), "contentDir='articles'").unwrap();
    for profile in [Markdown, Hugo] {
        let other = Workspace::open(Store::local(root.path()).unwrap(), profile, None).unwrap();
        assert!(other.hash_post_password(password).is_err());
    }
}

// B83. Tree and search agree before a document is opened, including missing visibility.
#[test]
fn b83_draft_and_lock_kind_are_independent_in_lists_and_search() {
    use im_not_notion::workspace::PostLock;
    use inn_agent::frontmatter::Publication;
    let (root, editor) = site();
    let samples = [
        (
            "a.md",
            "protected: true",
            Publication::Draft,
            Some(PostLock::Shared),
        ),
        (
            "b.md",
            "visibility: draft\nprotected: true\npassword_hash: '$argon2id$fixture'",
            Publication::Draft,
            Some(PostLock::Individual),
        ),
        ("c.md", "visibility: public", Publication::Public, None),
        (
            "d.md",
            "visibility: private\npassword_hash: '$argon2id$fixture'",
            Publication::Private,
            Some(PostLock::Individual),
        ),
    ];
    for (file, fields, _, _) in samples {
        fs::write(
            root.path().join("articles").join(file),
            format!("---\ntitle: Test\n{fields}\ntags: [alpha]\n---\nNeedle\nNeedle\n"),
        )
        .unwrap();
    }
    let rows = editor.editor_entries("").unwrap();
    let hits = editor.search("Needle", &[], false).unwrap();
    assert_eq!(hits.len(), samples.len() * 2);
    let tags = editor.search("", &["alpha".into()], false).unwrap();
    assert_eq!(tags.len(), samples.len());
    for (file, _, visibility, lock) in samples {
        let (_, state) = rows.iter().find(|(entry, _)| entry.name == file).unwrap();
        assert_eq!(state.unwrap().visibility, visibility);
        assert_eq!(state.and_then(PostLock::of), lock);
        let matched: Vec<_> = hits
            .iter()
            .chain(&tags)
            .filter(|hit| hit.file_path == file)
            .collect();
        assert_eq!(matched.len(), 3);
        for m in matched {
            assert_eq!(m.lock, lock);
            assert_eq!(m.is_draft, visibility == Publication::Draft);
            assert_eq!(m.is_hidden, visibility == Publication::Private);
        }
    }
    fs::write(root.path().join("hugo.toml"), "contentDir='articles'").unwrap();
    for profile in [Markdown, Hugo] {
        let other = Workspace::open(Store::local(root.path()).unwrap(), profile, None).unwrap();
        let results = other.search("Needle", &[], false).unwrap();
        assert_eq!(results.len(), hits.len());
        assert!(results
            .iter()
            .all(|item| !item.is_draft && item.lock.is_none() && !item.is_hidden));
    }
}

#[test]
fn innk_drafts_keep_id_and_reject_invalid_metadata() {
    let (_root, editor) = site();
    let post = editor
        .create("rust/가이드.md", "제목: \"작은 예시\" #1")
        .unwrap();
    assert!(post.text.contains("visibility: draft\n"));
    let id = post.text.lines().nth(1).unwrap();
    uuid::Uuid::parse_str(id.strip_prefix("id: ").unwrap()).unwrap();
    for invalid in [
        "draft: true",
        "protected: true",
        "password_hash: invalid",
        "series_order: 0",
        "series_order: 1",
        "unknown: field",
        "date: tomorrow",
    ] {
        let text = post.text.replace("visibility: draft", invalid);
        assert!(
            editor.save(&post.path, &post.revision, text).is_err(),
            "{invalid}"
        );
    }
    let modified = post
        .text
        .replace(id, &format!("id: {}", uuid::Uuid::new_v4()));
    assert!(editor.save(&post.path, &post.revision, modified).is_err());
    assert!(editor
        .save(&post.path, &post.revision, post.text.replace(id, ""))
        .is_err());
    let text = post.text.replace("draft", "private");
    let saved = editor.save(&post.path, &post.revision, text).unwrap();
    assert!(saved.text.contains(id));
    assert!(editor
        .create("projects/example.md", "소개")
        .unwrap()
        .text
        .contains("\nid:"));
    assert!(editor
        .move_post(&saved.path, &saved.revision, "projects/post.md")
        .is_err());
    for reserved in [
        "blog.md",
        "projects/index.md",
        "guestbook.md",
        "a/_index.md",
        "a.assets/hidden.md",
        "rust/가이드/index.md",
    ] {
        assert!(editor.create(reserved, "충돌").is_err(), "{reserved}");
    }
}

#[test]
fn changed_file_blocks_save_move_and_attachment() {
    let (root, editor) = site();
    let post = editor.create("hello.md", "하나").unwrap();
    let path = root.path().join("articles/hello.md");
    fs::write(&path, "external").unwrap();
    let error = editor
        .save(&post.path, &post.revision, "my draft".into())
        .unwrap_err();
    assert!(error.is::<Conflict>());
    assert!(editor
        .move_post(&post.path, &post.revision, "other.md")
        .is_err());
    assert!(editor.attach(&post.path, &post.revision, IMG).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "external");
    assert!(!root.path().join("articles/other.md").exists());
}

#[test]
fn old_innk_file_gets_one_id_on_save_without_normalizing_text() {
    let (root, editor) = site();
    let old = "\u{feff}---\r\ntitle: Old # comment\r\n---\r\nbefore";
    fs::write(root.path().join("articles/old.md"), old).unwrap();
    let doc = editor.read("old.md").unwrap();
    assert_eq!(doc.text, old);
    let saved = editor
        .save("old.md", &doc.revision, old.replace("before", "after"))
        .unwrap();
    assert!(saved.text.starts_with("\u{feff}---\r\nid: "));
    assert!(saved
        .text
        .ends_with("\r\ntitle: Old # comment\r\n---\r\nafter"));
    assert_eq!(
        saved.text,
        editor
            .save(&saved.path, &saved.revision, saved.text.clone())
            .unwrap()
            .text
    );
}

#[test]
fn move_images_and_post_without_overwriting_existing_assets() {
    let (root, editor) = site();
    let post = editor.create("rust/한 글.md", "hello").unwrap();
    let link = editor.attach(&post.path, &post.revision, IMG).unwrap();
    let filename = link.rsplit('/').next().unwrap();
    let text = format!("{}![test]({link}){{max-width=60%}}", post.text);
    let saved = editor.save(&post.path, &post.revision, text).unwrap();
    fs::create_dir_all(root.path().join("articles/b/exists.assets")).unwrap();
    assert!(editor
        .move_post(&post.path, &saved.revision, "b/exists.md")
        .is_err());
    assert_eq!(editor.read(&post.path).unwrap().revision, saved.revision);
    let moved = editor
        .move_post(&post.path, &saved.revision, "b/new.md")
        .unwrap();
    assert!(moved
        .text
        .contains(&format!("](new.assets/{filename}){{max-width=60%}}")));
    assert_eq!(moved.text.lines().nth(1), post.text.lines().nth(1));
    assert_eq!(
        fs::read(
            root.path()
                .join(format!("articles/b/new.assets/{filename}"))
        )
        .unwrap(),
        IMG
    );
    assert!(!root.path().join("articles/rust/한 글.assets").exists());
    assert_eq!(editor.read("b/new.md").unwrap().text, moved.text);
}

#[test]
fn moving_a_bundle_keeps_images_and_never_moves_another_article() {
    let (root, editor) = site();
    let post = editor.create("bundle/index.md", "hello").unwrap();
    let link = editor.attach(&post.path, &post.revision, IMG).unwrap();
    assert!(link.starts_with("images/"));
    let moved = editor
        .move_post(&post.path, &post.revision, "new/index.md")
        .unwrap();
    assert!(root.path().join("articles/new").join(link).is_file());
    editor.create("new/other.md", "unrelated").unwrap();
    assert!(editor
        .move_post(&moved.path, &moved.revision, "other/index.md")
        .is_err());
    assert!(editor.read("new/other.md").is_ok());
}

#[test]
fn move_only_rewrites_real_links_not_technical_examples_or_metadata() {
    let (_root, site) = site();
    let doc = site
        .create("before.md", "제목 ![](before.assets/example.png)")
        .unwrap();
    let link = site.attach(&doc.path, &doc.revision, IMG).unwrap();
    let literal = format!("`![]({link})`\n\n```markdown\n![]({link})\n```\n\n    ![]({link})");
    let links = format!("![그림](./{link}){{max-width=70%}}\n\n[링크](<{link}> \"그림\")\n\n![예][ref]\n\n[ref]: <./{link}>");
    let original = format!("\u{feff}{}{literal}\n\n{links}\n", doc.text).replace('\n', "\r\n");
    let saved = site.save(&doc.path, &doc.revision, original).unwrap();
    let moved = site
        .move_post(&doc.path, &saved.revision, "after.md")
        .unwrap();
    let expected = format!(
        "\u{feff}{}{literal}\n\n{}\n",
        doc.text,
        links.replace("before.assets/", "after.assets/")
    );
    assert_eq!(moved.text, expected.replace('\n', "\r\n"));
}

// CMS-08, B43. A Markdown URL is encoded once, the file uses the unescaped name.
#[test]
fn registered_hugo_uses_the_same_image_path_for_preview_and_upload() {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("content")).unwrap();
    for (root, expected) in [("", "static"), ("/assets/photos/", "assets/photos")] {
        let site = Workspace::configured_hugo(Store::local(dir.path()).unwrap(), "", root).unwrap();
        let path = format!("blog/한 글 #1 ({}%).md", expected.len());
        let post = site.create(&path, "한 글").unwrap();
        let jpg = b"\xff\xd8\xff\xe0";
        let url = site.attach(&path, &post.revision, jpg).unwrap();
        assert!(url.contains("%20") && url.contains("%23") && url.contains("%25"));
        assert!(!url.contains([' ', '(', ')', '#']));
        let name = url.rsplit('/').next().unwrap();
        assert!(name.ends_with(".jpg"));
        let file = dir.path().join(expected).join(&path).join(name);
        assert_eq!(fs::read(file).unwrap(), jpg);
        assert!(site
            .image(&path, &format!("{url}#center"))
            .unwrap()
            .starts_with("data:image/jpeg;base64,"));
    }
}

#[test]
fn moving_attachments_never_carries_an_unrelated_article() {
    let (root, site) = site();
    let post = site.create("entry.md", "Entry").unwrap();
    let link = site.attach(&post.path, &post.revision, IMG).unwrap();
    let folder = root.path().join("articles/entry.assets/sub");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("other.md"), "other").unwrap();
    assert!(site
        .move_post(&post.path, &post.revision, "moved.md")
        .is_err());
    assert!(site.image(&post.path, &link).is_ok());
    assert_eq!(site.read("entry.md").unwrap().revision, post.revision);
    assert!(folder.join("other.md").exists());
    assert!(!root.path().join("articles/moved.assets").exists());
}

// B46. Content search and tag filtering have one result format for local Hugo, innk and Markdown.
#[test]
fn content_search_and_tag_filter_respect_site_and_front_matter() -> anyhow::Result<()> {
    let (root, editor) = site();
    let base = root.path().join("articles");
    fs::write(root.path().join("outside.md"), "needle")?;
    fs::create_dir_all(base.join("한글/글.assets"))?;
    fs::write(base.join("한글/글.assets/sample.md"), "needle")?;
    fs::write(
        base.join("한글/글.md"),
        "\u{feff}---\r\ntags:\r\n  - Rust\r\n  - 편집\r\n---\r\nNeedle\r\n한 줄 needle",
    )?;
    fs::write(
        base.join("다른.md"),
        "---\ntitle: 예제\n---\ntags: [rust]\nneedle",
    )?;
    fs::write(base.join("other.txt"), "needle")?;
    fs::write(base.join("tmp.md"), "+++\ntags = ['문서']\n+++\n본문")?;
    fs::write(
        base.join("json.md"),
        "{\"tags\": [\"문서\", \"Rust\"]}\n내용",
    )?;
    assert!(!editor.info.remote);
    assert!(editor.search(" ", &[], false)?.is_empty());
    assert_eq!(editor.search("needle", &[], false)?.len(), 3);
    let tags = ["RUST".to_owned(), "편집".to_owned()];
    let found = editor.search("needle", &tags, true)?;
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].file_path, "한글/글.md");
    assert_eq!(found[0].line_num, 6);
    assert_eq!(found[1].line_text, "한 줄 needle");
    assert_eq!(editor.search("", &tags, false)?.len(), 2);
    assert_eq!(editor.search("", &["문서".into()], false)?.len(), 2);
    assert!(editor.search("needle", &["문서".into()], false)?.is_empty());
    for profile in [Markdown, Hugo] {
        fs::write(root.path().join("hugo.toml"), "contentDir = 'articles'")?;
        let store = Store::local(if profile == Hugo { root.path() } else { &base })?;
        let site = Workspace::open(store, profile, None)?;
        assert_eq!(site.search("needle", &tags, true)?.len(), 2);
    }
    Ok(())
}

// B47. Directory operations preserve attached images and never replace other posts.
#[test]
fn move_and_remove_directories_as_one_tree() -> anyhow::Result<()> {
    let (root, editor) = site();
    let base = root.path().join("articles");
    editor.create_directory("분류/샘플")?;
    let doc = editor.create("분류/샘플/글.md", "제목")?;
    let link = editor.attach(&doc.path, &doc.revision, IMG)?;
    editor.create("분류/샘플/묶음/index.md", "묶음")?;
    assert!(editor.move_directory("분류", "분류/하위").is_err());
    assert!(editor.move_directory("분류/샘플", "projects/a").is_err());
    assert!(editor.create_directory("../escaped").is_err());
    assert!(editor.move_directory("", "dest").is_err());
    editor.create("dup.md", "other")?;
    assert!(editor.move_directory("분류/샘플/묶음", "dup").is_err());
    assert!(editor.read(&doc.path).is_ok());
    editor.move_directory("분류/샘플", "폴더")?;
    assert_eq!(editor.read("폴더/글.md")?.text, doc.text);
    assert!(editor
        .image("폴더/글.md", &link)?
        .starts_with("data:image/png"));
    assert!(editor.read("폴더/묶음/index.md").is_ok());
    assert!(editor
        .remove_entry("폴더/글.md", false, Some("stale"))
        .is_err());
    fs::write(base.join("폴더/untouched.txt"), "unmanaged")?;
    assert!(editor.remove_entry("폴더", true, None).is_err());
    assert_eq!(editor.read("폴더/글.md")?.text, doc.text);
    fs::remove_file(base.join("폴더/untouched.txt"))?;
    editor.remove_entry("폴더/글.md", false, Some(&doc.revision))?;
    assert!(!base.join("폴더/글.assets").exists());
    editor.remove_entry("폴더", true, None)?;
    assert!(!base.join("폴더").exists());
    assert!(editor.read("dup.md").is_ok());
    Ok(())
}

// B48. The address follows the file on disk, never the title, UUID or category.
#[test]
fn innk_page_links_follow_the_current_document() {
    let (root, _) = site();
    fs::write(
        root.path().join("config.toml"),
        "content_dir='articles'\nbase_url='https://blog.example'\n",
    )
    .unwrap();
    let mut editor = Workspace::discover(Store::local(root.path()).unwrap(), None).unwrap();
    assert_eq!(
        editor.info.site_url.as_deref(),
        Some("https://blog.example/")
    );
    for (file, expected) in [
        ("index.md", "blog/index/"),
        ("Notes/index.md", "blog/Notes/"),
        ("blog/nested.md", "blog/blog/nested/"),
        ("projects/demo/index.md", "projects/demo/"),
        ("projects/Other.md", "projects/Other/"),
        ("Rust/글 #1+%.md", "blog/Rust/%EA%B8%80%20%231%2B%25/"),
    ] {
        let post = editor.create(file, "변하지 않는 제목").unwrap();
        assert!(!post.hidden);
        assert_eq!(
            post.page_url,
            Some(format!("https://blog.example/{expected}"))
        );
        assert_eq!(editor.read(file).unwrap().page_url, post.page_url);
    }
    editor.set_site_url("http://127.0.0.1:8082/");
    let post = editor.create("welcome.md", "글").unwrap();
    let moved = editor
        .move_post(&post.path, &post.revision, "docs/Hello.md")
        .unwrap();
    assert_eq!(
        moved.page_url.as_deref(),
        Some("http://127.0.0.1:8082/blog/docs/Hello/")
    );
    let saved = editor
        .save(
            &moved.path,
            &moved.revision,
            moved.text.replace("draft", "private"),
        )
        .unwrap();
    assert_eq!(saved.page_url, moved.page_url);
}

#[test]
fn hugo_page_links_use_site_path_bundles_and_saved_front_matter() {
    let (root, _) = site();
    fs::write(
        root.path().join("hugo.toml"),
        "baseURL='https://blog.example/Root'\ncontentDir='articles'",
    )
    .unwrap();
    let editor =
        Workspace::discover(Store::local(root.path()).unwrap(), Some("hugo.toml")).unwrap();
    for (file, expected) in [
        ("_index.md", ""),
        ("Blog/_index.md", "blog/"),
        ("Blog/First Post/index.md", "blog/first-post/"),
        ("Blog/ABC #1 +한글.md", "blog/abc-%231-+%ED%95%9C%EA%B8%80/"),
        ("Blog/Code & Tips.md", "blog/code--tips/"),
        ("Blog/C++.md", "blog/c++/"),
    ] {
        let doc = editor.create(file, "Hugo").unwrap();
        assert_eq!(
            doc.page_url,
            Some(format!("https://blog.example/Root/{expected}"))
        );
    }
    let mut doc = editor.read("Blog/First Post/index.md").unwrap();
    for (text, expected) in [
        ("---\nslug: Rust Basics\n---\n", "blog/rust-basics/"),
        (
            "+++\nurl = '/Article/Upper Case/'\n+++\n",
            "Article/Upper%20Case/",
        ),
        (r#"{"url":"My/Post.html","slug":"unused"}"#, "My/Post.html"),
        (
            "---\nurl: https://elsewhere.example/other\n---\n",
            "blog/first-post/",
        ),
        ("---\nurl: //elsewhere.example/\n---\n", "blog/first-post/"),
        ("---\n# no closing line\nurl: /never/", "blog/first-post/"),
    ] {
        doc = editor.save(&doc.path, &doc.revision, text.into()).unwrap();
        assert_eq!(
            doc.page_url,
            Some(format!("https://blog.example/Root/{expected}"))
        );
    }
}

#[test]
fn no_page_link_without_a_site_address() {
    let (root, mut editor) = site();
    let doc = editor.create("entry.md", "제목").unwrap();
    assert!(doc.page_url.is_none());
    for invalid in [
        "file:///tmp",
        "not a site",
        "https://name:secret@blog.example",
        "https://blog.example/?token=example",
        "https://blog.example/#x",
    ] {
        editor.set_site_url(invalid);
        assert!(editor.info.site_url.is_none());
        assert!(editor.read("entry.md").unwrap().page_url.is_none());
    }
    let plain = Workspace::open(Store::local(root.path()).unwrap(), Markdown, None).unwrap();
    assert!(plain.create("memo.md", "일지").unwrap().page_url.is_none());
}

// B53. A new header and a generated ID can belong to the same replacement.
#[test]
fn b53_edits_generated_metadata_and_deleted_parent() {
    let (root, editor) = site();
    let path = root.path().join("articles/notes");
    fs::create_dir(&path).unwrap();
    let file = path.join("entry.md");
    fs::write(&file, "before").unwrap();
    let doc = editor.read("notes/entry.md").unwrap();
    let input = "\u{feff}---\r\ntitle: 변경\r\n---\r\n🚀";
    let (doc, sent) = editor
        .save_edits(&doc.path, &doc.revision, vec![(0, 6, input.into())])
        .unwrap();
    assert_eq!(sent, inn_agent::revision(input));
    assert_ne!(sent, doc.revision);
    assert!(doc.text.starts_with("\u{feff}---\r\nid: "));
    assert!(doc.text.ends_with("🚀"));
    assert_eq!(fs::read_to_string(&file).unwrap(), doc.text);
    assert!(editor
        .save_edits(&doc.path, &doc.revision, vec![(1, 2, "x".into())])
        .is_err());
    fs::remove_file(file).unwrap();
    fs::remove_dir(&path).unwrap();
    let end = doc.text.len() as u32;
    let error = editor
        .save_edits(&doc.path, &doc.revision, vec![(end, end, "글".into())])
        .unwrap_err();
    assert!(error.is::<Conflict>());
    assert!(!path.exists());
}

// B54, CMS-21. Metadata selection is a server contract, including when two
// layouts share the same disk backend. Never leak a site config to the editor.
#[test]
fn b54_documents_expose_only_their_engines_fields_and_capabilities() -> anyhow::Result<()> {
    use im_not_notion::workspace::{
        ContentSection, ImageSyntax, PostField::*, WorkspaceCapabilities,
    };
    let (root, innk) = site();
    fs::write(root.path().join("hugo.toml"), "contentDir = 'articles'\n")?;
    let hugo = Workspace::discover(Store::local(root.path())?, Some("hugo.toml"))?;
    let plain = Workspace::open(Store::local(root.path())?, Markdown, None)?;
    let post = innk.create("note.md", "A")?;
    let project = innk.create("projects/tool.md", "B")?;
    let page = hugo.create("z.md", "C")?;
    let note = plain.create("readme.md", "D")?;
    assert_eq!(
        post.fields,
        [
            Title,
            Date,
            Visibility,
            Protected,
            Tags,
            Description,
            Category,
            Series,
            SeriesOrder,
            CoverImage,
            Pinned,
            Id
        ]
    );
    assert_eq!(
        project.fields,
        [
            Title,
            Date,
            Visibility,
            Protected,
            Tags,
            Description,
            CoverImage,
            Pinned,
            Id
        ]
    );
    assert_eq!(page.fields, [Title, Timestamp, Draft, Tags]);
    assert!(note.fields.is_empty());
    assert_eq!(note.text, "# D\n\n");
    assert!(page.text.contains("draft: true"));
    assert!(project.text.contains("id: "));
    assert!(post.text.contains("visibility: draft"));
    assert_eq!(serde_json::to_value(&post)?["fields"][8], "series_order");
    let saved = innk.save(&post.path, &post.revision, format!("{}본문", post.text))?;
    assert_eq!(saved.fields, post.fields);
    assert_eq!(innk.read(&post.path)?.fields, post.fields);
    assert_eq!(
        innk.info.capabilities,
        WorkspaceCapabilities {
            content_sections: Some(vec![
                ContentSection {
                    id: "blog".into(),
                    label: "블로그".into(),
                    folder: String::new(),
                    url: "/blog/".into(),
                    blog: true,
                    paths: vec![],
                },
                ContentSection {
                    id: "projects".into(),
                    label: "프로젝트".into(),
                    folder: "projects".into(),
                    url: "/projects/".into(),
                    blog: false,
                    paths: vec![],
                },
            ]),
            plugins: true,
            metadata_visibility: true,
            folder: Some(FolderSpec {
                filename: "_index.md".into(),
                page: false,
            }),
            visitor_stats: true,
            community: true,
            notifications: true,
            image_syntax: ImageSyntax::Attributes,
            ..Default::default()
        }
    );
    // B57. Local TOML sites expose manual actions, plain Markdown stays independent.
    assert_eq!(hugo.static_dir(), Some("static"));
    for (workspace, plugins, image_syntax) in [
        (&hugo, true, ImageSyntax::Fragment),
        (&plain, false, ImageSyntax::Markdown),
    ] {
        assert_eq!(
            workspace.info.capabilities,
            WorkspaceCapabilities {
                plugins,
                folder: plugins.then(|| FolderSpec {
                    filename: "_index.md".into(),
                    page: true,
                }),
                image_syntax,
                ..Default::default()
            }
        );
        assert!(!workspace.info.remote && !workspace.info.agent);
        assert!(workspace.toggle_hugo_hidden("z.md", false).is_err());
        assert!(workspace.hugo_sections(&[], 1).is_err());
        assert!(workspace.copy_hugo_images("z.md", &[]).is_err());
    }
    Ok(())
}

// B54. No section index is ever movable into the hidden directory.
#[test]
fn b54_registered_layout_keeps_its_index_and_normalizes_the_hidden_directory() -> anyhow::Result<()>
{
    let folder = tempdir()?;
    let root = folder.path();
    fs::create_dir_all(root.join("content/posts"))?;
    fs::write(root.join("content/posts/_index.md"), "# Section")?;
    fs::write(root.join("content/posts/post.md"), "Post")?;
    let site = Workspace::configured_hugo(Store::local(root)?, "/hidden/", "")?;
    let caps = &site.info.capabilities;
    assert_eq!(caps.hidden_dir.as_deref(), Some("hidden"));
    assert_eq!(site.folder_filename(), Some("_index.md"));
    assert!(site.uses_sections());
    assert!(!caps.plugins && !caps.server_restart && !caps.terminal && !caps.file_explorer);
    assert!(site.toggle_hugo_hidden("posts/_index.md", false).is_err());
    assert!(root.join("content/posts/_index.md").is_file());
    site.toggle_hugo_hidden("posts/post.md", false)?;
    assert!(site.read("posts/post.md")?.hidden);
    assert!(root.join("content/hidden/posts/post.md").is_file());
    Ok(())
}

// B58. New Hugo attachments are scoped to the full Markdown path on disk, as on SSH.
#[test]
fn b58_hugo_move_rewrites_only_owned_images_and_preserves_shared_files() -> anyhow::Result<()> {
    let root = tempdir()?;
    let folder = root.path();
    fs::create_dir_all(folder.join("content/blog"))?;
    fs::create_dir_all(folder.join("static/blog"))?;
    fs::write(folder.join("hugo.toml"), "baseURL='https://example.org/'")?;
    fs::write(folder.join("static/blog/shared.png"), IMG)?;
    let editor = Workspace::discover(Store::local(folder)?, None)?;
    let article = editor.create("blog/A #.md", "Test")?;
    let link = editor.attach(&article.path, &article.revision, IMG)?;
    assert!(link.starts_with("/blog/A%20%23.md/"));
    let fixed = format!("![old](/blog/shared.png#center)\r\n\r\n[ordinary]({link})\r\n\r\n`![code]({link})`\r\n\r\n~~~md\r\n![]({link})\r\n~~~\r\n");
    let change = format!("![img]({link}?v=1#center-w60 \"안녕\")\r\n\r\n<img src='{link}'>\r\n\r\n![a][file]\r\n\r\n[file]: <{link}>\r\n\r\n");
    let text = format!("{}{change}{fixed}", article.text);
    let saved = editor.save(&article.path, &article.revision, text.clone())?;
    let renamed = editor.move_post(&article.path, &saved.revision, "blog/nested/B.md")?;
    let expected = link.replace("A%20%23.md", "nested/B.md");
    assert_eq!(
        renamed.text,
        format!(
            "{}{}{fixed}",
            article.text,
            change.replace(&link, &expected)
        )
    );
    assert_eq!(
        editor.image(&renamed.path, &link)?,
        editor.image(&renamed.path, &expected)?
    );
    assert_eq!(
        editor.image(&renamed.path, "/blog/shared.png#center")?,
        editor.image(&renamed.path, &link)?
    );
    editor.move_directory("blog/nested", "notes/new")?;
    let moved = editor.read("notes/new/B.md")?;
    let moved_link = expected.replace("blog/nested", "notes/new");
    assert!(moved.text.contains(&format!("{moved_link}?v=1#center-w60")));
    assert!(moved.text.ends_with(&fixed));
    assert!(editor
        .image(&moved.path, &moved_link)?
        .starts_with("data:image/png"));
    let back = editor.move_post(&moved.path, &moved.revision, &article.path)?;
    assert_eq!(back.text, text);
    Ok(())
}

#[test]
fn b58_hugo_bundle_and_collision_rollback() -> anyhow::Result<()> {
    let root = tempdir()?;
    let folder = root.path();
    fs::create_dir_all(folder.join("content/book"))?;
    fs::create_dir_all(folder.join("static/book/index.md"))?;
    fs::create_dir_all(folder.join("static/guide/index.md"))?;
    fs::write(folder.join("hugo.toml"), "")?;
    let editor = Workspace::discover(Store::local(folder)?, None)?;
    let doc = editor.create("book/index.md", "Book")?;
    let text = format!(
        "{}![a](/book/index.md/a.png) ![b](/book/index.md/b.png)",
        doc.text
    );
    for name in ["a.png", "b.png"] {
        fs::write(folder.join("static/book/index.md").join(name), IMG)?;
    }
    let clash = folder.join("static/guide/index.md/b.png");
    fs::write(&clash, b"keep")?;
    let saved = editor.save(&doc.path, &doc.revision, text.clone())?;
    assert!(editor
        .move_post(&saved.path, &saved.revision, "guide/index.md")
        .is_err());
    assert_eq!(fs::read(&clash)?, b"keep");
    assert!(!folder.join("static/guide/index.md/a.png").exists());
    assert_eq!(editor.read(&doc.path)?.text, text);
    fs::remove_file(clash)?;
    let moved = editor.move_post(&saved.path, &saved.revision, "guide/index.md")?;
    assert_eq!(moved.text, text.replace("/book/", "/guide/"));
    assert_eq!(fs::read(folder.join("static/guide/index.md/b.png"))?, IMG);
    Ok(())
}

#[test]
fn b69_saved_visibility_drives_the_tree_and_search_without_moving_the_post() -> anyhow::Result<()> {
    use inn_agent::frontmatter::Publication;
    let (root, editor) = site();
    let first = editor.create("note.md", "Test")?;
    assert_eq!(
        editor.editor_entries("")?[0].1.map(|s| s.visibility),
        Some(Publication::Draft)
    );
    let text = first
        .text
        .replace("visibility: draft", "visibility: private # keep")
        + "needle\n";
    let hidden = editor.save(&first.path, &first.revision, text.clone())?;
    assert_eq!(hidden.text, text);
    assert!(hidden.hidden);
    assert_eq!(
        editor.editor_entries("")?[0].1.map(|s| s.visibility),
        Some(Publication::Private)
    );
    assert!(editor.search("needle", &[], false)?[0].is_hidden);
    let public = text.replace("private", "public");
    assert!(editor
        .save(&first.path, &first.revision, public.clone())
        .is_err());
    assert_eq!(
        fs::read_to_string(root.path().join("articles/note.md"))?,
        text
    );
    let visible = editor.save(&first.path, &hidden.revision, public)?;
    assert_eq!(visible.path, hidden.path);
    assert!(!visible.hidden);
    assert_eq!(
        editor.editor_entries("")?[0].1.map(|s| s.visibility),
        Some(Publication::Public)
    );
    assert!(!editor.search("needle", &[], false)?[0].is_hidden);
    Ok(())
}

#[test]
fn b74_statistics_use_only_the_open_innk_settings() -> anyhow::Result<()> {
    let (root, editor) = site();
    let config = root.path().join("config.toml");
    assert!(!editor.visit_settings()?.enabled);
    let settings = "content_dir='articles'\ndatabase='./data/blog.sqlite3'\nvisit_details_days=10\ngeoip_db='data/city.mmdb'\n[features]\nvisits=true";
    fs::write(&config, settings)?;
    let active = editor.visit_settings()?;
    assert!(active.enabled && active.geo);
    assert!(active.details && !active.map_auto);
    // B74/B75. Both collection and server IP lookup are explicit, independent switches.
    let current = settings.replace(
        "visit_details_days=10",
        "visit_details=true\nvisit_map_auto=true",
    );
    fs::write(&config, &current)?;
    let switched = editor.visit_settings()?;
    assert!(switched.details && switched.map_auto && switched.geo);
    fs::write(&config, settings.replace("=10", "=0"))?;
    assert!(!editor.visit_settings()?.details);
    fs::write(
        &config,
        current.replace(
            "visit_details=true",
            "visit_details=true\nvisit_details_days=0",
        ),
    )?;
    assert!(editor.visit_settings().is_err());
    assert_eq!(active.database.as_deref(), Some("data/blog.sqlite3"));
    let serialized = serde_json::to_string(&active)?;
    assert!(!serialized.contains("city.mmdb"));
    fs::write(&config, settings.replace("./data/", "../"))?;
    assert!(editor.visit_settings().is_err());
    fs::write(&config, settings.replace("=10", "='invalid'"))?;
    assert!(editor.visit_settings().is_err());
    let plain = Workspace::open(Store::local(root.path())?, Markdown, None)?;
    assert!(plain.visit_settings().is_err());
    fs::create_dir(root.path().join("content"))?;
    let hugo = Workspace::configured_hugo(Store::local(root.path())?, "hidden", "static")?;
    assert!(hugo.visit_settings().is_err());
    Ok(())
}

// B165, B166. A cover follows the article's attachment namespace on rename.
#[test]
fn b166_innk_metadata_survives_move() -> anyhow::Result<()> {
    let (_root, site) = site();
    let doc = site.create("projects/sample.md", "Example")?;
    assert!(!doc.text.contains("pinned:") && !doc.text.contains("cover_image:"));
    let image = site.attach(&doc.path, &doc.revision, IMG)?;
    let key = image.strip_prefix("sample.assets/").unwrap();
    let mut text = doc.text.replace(
        "visibility: draft",
        &format!("visibility: public\npinned: true\ncover_image: {key}"),
    );
    text.push_str(&format!("![Demo]({image})\n"));
    assert!(site
        .save(
            &doc.path,
            &doc.revision,
            text.replace("pinned: true", "pinned: invalid")
        )
        .is_err());
    let saved = site.save(&doc.path, &doc.revision, text)?;
    let moved = site.move_post(&saved.path, &saved.revision, "projects/new.md")?;
    assert!(moved.text.contains(&format!("cover_image: {key}")));
    assert!(moved.text.contains(&format!("new.assets/{key}")));
    assert!(moved.text.contains("pinned: true"));
    let ordinary = site.save(
        &moved.path,
        &moved.revision,
        moved.text.replace("pinned: true", "pinned: false"),
    )?;
    assert!(ordinary.text.contains("pinned: false"));
    Ok(())
}

// B94. Pre-existing assets cannot become owned by a new document.
#[test]
fn b94_project_assets() -> anyhow::Result<()> {
    let (root, site) = site();
    let dir = root.path().join("articles/projects");
    for folder in ["demo.v2.assets", "guide/images"] {
        fs::create_dir_all(dir.join(folder))?;
        fs::write(dir.join(folder).join("existing.png"), IMG)?;
    }
    for path in [
        "projects/demo.v2.md",
        "projects/guide/index.md",
        "projects/a.ASSETS/test.md",
    ] {
        assert!(site.create(path, "blocked").is_err());
    }
    let doc = site.create("projects/demo.v3.md", "Demo")?;
    let id = doc.text.lines().find(|s| s.starts_with("id: ")).unwrap();
    assert!(site
        .save(&doc.path, &doc.revision, doc.text.replace(id, ""))
        .is_err());
    let link = site.attach(&doc.path, &doc.revision, IMG)?;
    assert!(link.starts_with("demo.v3.assets/"));
    assert!(site
        .move_post(&doc.path, &doc.revision, "projects/demo.v2.md")
        .is_err());
    let moved = site.move_post(&doc.path, &doc.revision, "projects/demo.v4.md")?;
    assert!(moved.text.contains(id));
    assert!(dir.join(link.replace("v3", "v4")).is_file());
    assert_eq!(fs::read(dir.join("demo.v2.assets/existing.png"))?, IMG);
    Ok(())
}

// B187. Source roots, navigation and addresses are independent. Both types
// of archive must resolve to the correct file without a second network lookup.
#[test]
fn b187_separate_named_roots_blog_archive_and_wayback() -> anyhow::Result<()> {
    use im_not_notion::workspace::PostField;
    let (root, _) = site();
    let cfg = root.path().join("config.toml");
    let open = || Workspace::open(Store::local(root.path())?, Innk, None);
    fs::write(
        &cfg,
        r#"
content_dir="articles"
base_url="https://example.org/"
sections=[
 {id="blog",label="Notes",folder="blog",url="/blog/",paths=[
   {folder="archive/log",url="/blog/log/",alias="/blog/archive/log/"},
   {folder="archive/tool",url="/blog/archive/tool/",alias="/blog/tool/"}
 ]},
 {id="cards",label="Work",folder="portfolio/active",url="/all/work/",layout="cards"},
 {id="archive",label="Wayback",folder="archive",url="/blog/archive/",layout="blog",menu=false}
]
"#,
    )?;
    let ws = open()?;
    for (path, url, blog) in [
        ("blog/index.md", "/blog/index/", true),
        ("blog/project/p.md", "/blog/project/p/", true),
        ("blog/archive/log/log1.md", "/blog/log/log1/", true),
        (
            "blog/archive/tool/b/index.md",
            "/blog/archive/tool/b/",
            true,
        ),
        ("archive/web/log1/index.md", "/blog/archive/web/log1/", true),
        ("blog/archive/loose.md", "/blog/archive/loose/", true),
        ("portfolio/active/test.md", "/all/work/test/", false),
    ] {
        let post = ws.create(path, "Test")?;
        assert_eq!(post.page_url, Some(format!("https://example.org{url}")));
        assert_eq!(post.fields.contains(&PostField::Series), blog);
        assert!(ws.visit_candidates(url)?.contains(&path.to_string()));
    }
    // B189. The page layout, not a hardcoded section name, supplies folder fields.
    for directory in ["blog", "blog/archive", "archive", "archive/web"] {
        assert!(ws.folder(directory)?.fields.contains(&FolderField::Weight));
    }
    assert_eq!(
        ws.folder("portfolio/active")?.fields,
        [FolderField::Visibility]
    );
    assert_eq!(
        ws.visit_candidates("/blog/archive/log/log1/")?,
        ws.visit_candidates("/blog/log/log1/")?
    );
    assert_eq!(
        ws.visit_candidates("/blog/tool/b/")?,
        ws.visit_candidates("/blog/archive/tool/b/")?
    );
    for file in [
        "loose.md",
        "blog/log/log1.md",
        "archive/log/log1.md",
        "blog/index/index.md",
        "blog/archive/web/log1.md",
        "archive/loose/index.md",
        "blog/archive.md",
        "portfolio/x.md",
    ] {
        assert!(ws.create(file, "Reserved").is_err(), "{file}");
    }
    let post = ws.read("blog/project/p.md")?;
    let img = ws.attach(&post.path, &post.revision, IMG)?;
    let moved = ws.move_post(&post.path, &post.revision, "blog/archive/log/z.md")?;
    assert_eq!(
        moved.page_url.as_deref(),
        Some("https://example.org/blog/log/z/")
    );
    assert!(img.starts_with("p.assets/"));
    assert_eq!(
        fs::read(
            root.path()
                .join("articles/blog/archive/log/z.assets")
                .join(img.trim_start_matches("p.assets/"))
        )?,
        IMG
    );
    assert!(ws
        .move_post(&moved.path, &moved.revision, "archive/web/z.md")
        .is_err());
    assert!(ws.move_directory("portfolio", "renamed").is_err());
    for fields in [
        "folder='../bad'",
        "folder='test.assets'",
        "url='/guestbook/'",
        "url='//evil/'",
        "url='/a//'",
        "folder='docs',paths=[{folder='x',url='/ex/',alias='/outside/'}]",
        "menu='off'",
        "paths=[{folder='..',url='/ex/x/'}]",
    ] {
        fs::write(
            &cfg,
            format!("content_dir='articles'\nsections=[{{id='ex',label='X',{fields}}}]"),
        )?;
        assert!(open().is_err(), "{fields}");
    }
    Ok(())
}

// B156. Site-specific menu order, URLs, metadata and destructive operations
// must agree without changing the content of another opened workspace.
#[test]
fn b156_workspace_roots() -> anyhow::Result<()> {
    use im_not_notion::workspace::PostField;
    let (root, original) = site();
    let config = root.path().join("config.toml");
    let open = || Workspace::open(Store::local(root.path())?, Innk, None);
    fs::write(
        &config,
        r#"
        content_dir = "articles"
        base_url = "https://example.org"
        sections = [
            { id = "research", label = " 연구 기록 ", heading = "연구 목록", layout = "list" },
            { id = "blog", label = "기술 일지" },
            { id = "art-2", label = "작품", layout = "cards" },
        ]
    "#,
    )?;
    let workspace = open()?;
    let menu = workspace
        .info
        .capabilities
        .content_sections
        .as_ref()
        .unwrap();
    assert_eq!(
        menu.iter()
            .map(|s| (s.folder.as_str(), s.label.as_str()))
            .collect::<Vec<_>>(),
        [
            ("research", "연구 기록"),
            ("", "기술 일지"),
            ("art-2", "작품")
        ]
    );
    assert!(!root.path().join("articles/research").exists());
    assert!(!serde_json::to_string(&workspace.info)?.contains("연구 목록"));
    for (name, route) in [
        ("project/demo.md", "blog/project/demo/"),
        ("projects/demo.md", "blog/projects/demo/"),
        ("notes/research/demo.md", "blog/notes/research/demo/"),
        ("research-old/demo.md", "blog/research-old/demo/"),
        ("research/topic/index.md", "research/topic/"),
        ("art-2/work.md", "art-2/work/"),
    ] {
        let item = workspace.create(name, "메뉴 테스트")?;
        assert_eq!(item.page_url, Some(format!("https://example.org/{route}")));
        assert_eq!(
            item.fields.contains(&PostField::Category),
            route.starts_with("blog/")
        );
        assert_eq!(
            item.fields.contains(&PostField::Series),
            route.starts_with("blog/")
        );
    }
    assert!(original
        .read("research/topic/index.md")?
        .fields
        .contains(&PostField::Category));
    for reserved in [
        "research/index.md",
        "research.md",
        "art-2.md",
        "guestbook.md",
    ] {
        assert!(workspace.create(reserved, "Blocked").is_err());
    }
    let doc = workspace.create("research/photo.md", "사진")?;
    let image = workspace.attach(&doc.path, &doc.revision, IMG)?;
    for invalid in ["other.md", "art-2/photo.md"] {
        assert!(workspace
            .move_post(&doc.path, &doc.revision, invalid)
            .is_err());
    }
    let moved = workspace.move_post(&doc.path, &doc.revision, "research/inner/photo.md")?;
    assert_eq!(
        moved.page_url.as_deref(),
        Some("https://example.org/research/inner/photo/")
    );
    assert_eq!(
        fs::read(root.path().join("articles/research/inner").join(image))?,
        IMG
    );
    assert!(workspace
        .move_directory("research/inner", "art-2/inner")
        .is_err());
    assert!(workspace.move_directory("research", "changed").is_err());
    assert!(workspace.remove_entry("research", true, None).is_err());
    workspace.move_directory("research/inner", "research/new")?;
    assert_eq!(workspace.read("research/new/photo.md")?.text, doc.text);

    fs::write(
        &config,
        "content_dir='articles'\nsections=[{id='lab',label='연구'}]\n",
    )?;
    let site = open()?;
    let menu = site.info.capabilities.content_sections.as_ref().unwrap();
    assert_eq!(menu[0].id, "blog");
    assert_eq!(menu[1].folder, "lab");
    fs::write(&config, "content_dir='articles'\nsections=[]\n")?;
    assert_eq!(open()?.info.capabilities.content_sections.unwrap().len(), 1);
    Ok(())
}

#[test]
fn b156_invalid_config_does_not_silently_reclassify_content() -> anyhow::Result<()> {
    let (root, _) = site();
    for fields in [
        "{id='lab', label='X'}, {id='lab', label='Y'}",
        "{id='../x', label='X'}",
        "{id='assets', label='X'}",
        "{id='blog', label='X', layout='cards'}",
        "{id='bad', label='X', layout='blog'}",
        "{id='bad', label='X', layout='gallery'}",
        "{id='bad', label='  '}",
        "{id='bad', label='X', heading=''}",
        "{id='bad', label='X', extra='DoNotDisplayThis'}",
    ] {
        fs::write(
            root.path().join("config.toml"),
            format!("content_dir='articles'\nsections=[{fields}]\n"),
        )?;
        let error = Workspace::discover(Store::local(root.path())?, None)
            .err()
            .expect("invalid sections");
        assert!(error.to_string().contains("sections"));
        assert!(!error.to_string().contains("DoNotDisplayThis"));
    }
    Ok(())
}

// B161, B162. A folder setting must survive directory moves, and cannot become
// an editable article or make a protected subtree disappear from the editor.
// B189. Folder files are visible to the editor without becoming articles.
#[test]
fn b189_innk_source_uses_the_folder_revision_and_preserves_restrictions() -> anyhow::Result<()> {
    use FolderField::*;
    let (root, editor) = site();
    let dir = "notes/chapter";
    let path = "notes/chapter/_index.md";
    let file = root.path().join("articles").join(path);
    let article = editor.create("notes/chapter/example.md", "Example")?;
    let before = editor.folder(dir)?;
    assert_eq!(before.fields, [Title, Weight, Description, Visibility]);
    assert!(editor.read(path).is_err());
    assert!(!file.exists());
    let source = "\u{FEFF}---\r\nvisibility: private\r\nweight: 8 # initial\r\n---\r\nNotes\r\n";
    editor.save_folder(dir, &before.revision, source)?;
    let rows = editor.editor_entries(dir)?;
    assert_eq!(rows.iter().filter(|(e, _)| e.path == path).count(), 1);
    assert!(rows
        .iter()
        .any(|(e, state)| e.path == path && !e.directory && state.is_none()));
    assert_eq!(editor.list(dir)?.len(), 1);
    let raw = editor.read(path)?;
    assert_eq!(raw.text, source);
    assert!(raw.fields.is_empty() && raw.title.is_none() && raw.page_url.is_none());
    assert_eq!(raw.revision, editor.folder(dir)?.revision);
    assert!(editor.attach(path, &raw.revision, IMG).is_err());
    for invalid in [
        "not a header",
        "---\nvisibility: wrong\n---\n",
        "---\nweight: 1.5\n---\n",
    ] {
        assert!(editor
            .save(path, &raw.revision, invalid.to_owned())
            .is_err());
        assert_eq!(fs::read(&file)?, source.as_bytes());
    }
    let changed = source.replace("8 #", "-7 #");
    let (updated, submitted) = editor.save_edits(
        path,
        &raw.revision,
        inn_agent::difference(source, &changed)?,
    )?;
    assert_eq!(submitted, updated.revision);
    assert_eq!(fs::read(&file)?, changed.as_bytes());
    assert_eq!(editor.folder(dir)?.text.as_deref(), Some(changed.as_str()));
    assert!(editor
        .save_folder(dir, &raw.revision, source)
        .unwrap_err()
        .is::<Conflict>());
    assert!(editor
        .remove_entry(path, false, Some(&updated.revision))
        .is_err());
    assert!(editor
        .move_post(path, &updated.revision, "notes/other.md")
        .is_err());
    assert!(editor
        .move_post(&article.path, &article.revision, "notes/_index.md")
        .is_err());
    assert_eq!(editor.read(&article.path)?.text, article.text);
    let parent = editor.folder("notes")?;
    editor.save_folder("notes", &parent.revision, "---\nvisibility: draft\n---\n")?;
    assert!(editor
        .save(path, &updated.revision, source.into())
        .unwrap_err()
        .is::<Conflict>());
    assert_eq!(fs::read(&file)?, changed.as_bytes());
    assert_eq!(editor.folder(dir)?.inherited, "draft");
    // A broken policy can still be repaired by opening its source.
    fs::write(&file, "broken")?;
    assert!(editor.folder(dir).is_err());
    let repair = editor.read(path)?;
    editor.save(path, &repair.revision, source.into())?;
    assert_eq!(fs::read(&file)?, source.as_bytes());
    for invalid in [
        "/_index.md",
        "../_index.md",
        "notes//_index.md",
        "notes/../_index.md",
        "x.assets/_index.md",
    ] {
        assert!(editor.read(invalid).is_err(), "{invalid}");
    }
    Ok(())
}

#[test]
fn b189_hugo_local_and_registered_folder_pages_share_fields_and_keep_body() -> anyhow::Result<()> {
    use FolderField::*;
    let root = tempdir()?;
    fs::write(
        root.path().join("hugo.toml"),
        "baseURL = 'https://blog.example/'\n",
    )?;
    let content = root.path().join("content");
    fs::create_dir_all(content.join("blog/notes"))?;
    fs::create_dir_all(content.join("blog/first"))?;
    let path = "blog/notes/_index.md";
    let page = "---\ntitle: Notes\nweight: 7\ndraft: false\ncustom: [a,b]\n---\nBody\n";
    let local = Workspace::open(Store::local(root.path())?, Hugo, None)?;
    let registered = Workspace::configured_hugo(Store::local(root.path())?, "unlisted", "static")?;
    assert_eq!(local.info.capabilities.tree_mode, TreeMode::Folders);
    assert_eq!(registered.info.capabilities.tree_mode, TreeMode::Sections);
    for editor in [&local, &registered] {
        let spec = editor.info.capabilities.folder.as_ref().unwrap();
        assert!(spec.page);
        assert_eq!(spec.filename, "_index.md");
        fs::write(content.join(path), page)?;
        let doc = editor.folder("blog/notes")?;
        assert_eq!(doc.fields, [Title, Weight, Description, Draft]);
        assert_eq!(doc.text.as_deref(), Some(page));
        let raw = editor.read(path)?;
        assert_eq!(raw.title.as_deref(), Some("Notes"));
        assert!(raw.fields.is_empty());
        let text = page.replace("weight: 7", "weight: -20");
        editor.save_folder("blog/notes", &doc.revision, &text)?;
        assert!(editor
            .save(path, &raw.revision, raw.text.clone())
            .unwrap_err()
            .is::<Conflict>());
        let updated = editor.read(path)?;
        assert_eq!(updated.text, text);
        let changed = text.replace("Body", "New body");
        editor.save(path, &updated.revision, changed.clone())?;
        assert_eq!(editor.folder("blog/notes")?.text, Some(changed));
        assert!(editor
            .save_folder("blog/notes", &doc.revision, page)
            .unwrap_err()
            .is::<Conflict>());
        assert!(editor.toggle_hugo_hidden(path, false).is_err());
    }
    assert_eq!(local.editor_entries("blog")?[0].0.name, "notes");
    fs::write(
        content.join("blog/first/_index.md"),
        "+++\nweight = -50\n+++\nBody\n",
    )?;
    assert_eq!(local.editor_entries("blog")?[0].0.name, "first");
    let source = local.read(path)?;
    assert!(local
        .move_post(path, &source.revision, "blog/free.md")
        .is_err());
    assert!(local
        .remove_entry(path, false, Some(&source.revision))
        .is_err());
    let section = local.create("blog/other/_index.md", "Other")?;
    assert_eq!(local.folder("blog/other")?.text, Some(section.text));
    let first = registered.folder("blog")?;
    assert!(first.text.is_none());
    registered.save_folder("blog", &first.revision, page)?;
    assert_eq!(registered.read("blog/_index.md")?.text, page);
    assert_eq!(local.folder("blog/notes")?.inherited, "public");
    Ok(())
}

// B191. An underscore on an ancestor is distinct from one on a file.
#[test]
fn b191_underscore_folders_support_settings_move_search_and_section_roots() -> anyhow::Result<()> {
    let (root, editor) = site();
    let content = root.path().join("articles");
    editor.create_directory("_work")?;
    editor.create_directory("_work/__nested")?;
    let doc = editor.folder("_work")?;
    editor.save_folder(
        "_work",
        &doc.revision,
        "---\nvisibility: private\nweight: 3\n---\n",
    )?;
    assert_eq!(editor.folder("_work/__nested")?.inherited, "private");
    let post = editor.create("_work/__nested/read.md", "VisibleExample191")?;
    let id = post
        .text
        .lines()
        .find(|line| line.starts_with("id:"))
        .unwrap();
    fs::write(content.join("_work/_ignore.md"), "VisibleExample191")?;
    for path in ["_work/.hidden", "_work/_index.md", "_work/_pictures.assets"] {
        assert!(editor.create_directory(path).is_err(), "{path}");
    }
    for path in [
        "_work/_secret.md",
        "_work/_index.md",
        "_work/__nested/_test.md",
    ] {
        assert!(editor.create(path, "Bad").is_err(), "{path}");
    }
    assert!(editor.read("_work/_ignore.md").is_err());
    let hits = editor.search("VisibleExample191", &[], false)?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file_path, post.path);
    let entries = editor.editor_entries("_work")?;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].0.name, "__nested");
    assert_eq!(entries[1].0.name, "_index.md");
    editor.move_directory("_work", "_renamed")?;
    let path = "_renamed/__nested/read.md";
    assert_eq!(
        fs::read_to_string(content.join("_renamed/_ignore.md"))?,
        "VisibleExample191"
    );
    assert!(editor.remove_entry("_renamed", true, None).is_err());
    assert!(content.join("_renamed/_ignore.md").exists());
    assert!(editor.read(path)?.text.contains(id));
    assert_eq!(editor.folder("_renamed/__nested")?.inherited, "private");
    assert!(editor
        .visit_candidates("/blog/_renamed/__nested/read/")?
        .contains(&path.to_owned()));
    editor.move_directory("_renamed/__nested", "_renamed/normal")?;
    editor.move_directory("_renamed/normal", "_renamed/__nested")?;
    let cfg = root.path().join("config.toml");
    let open = || Workspace::open(Store::local(root.path())?, Innk, None);
    let text = r#"
content_dir="articles"
base_url="https://example.org/"
sections=[{id="blog",label="Blog",folder="_renamed",paths=[
 {folder="__nested",url="/blog/notes/"}
]}]
"#;
    fs::write(&cfg, text)?;
    let named = open()?;
    assert_eq!(
        named.read(path)?.page_url.as_deref(),
        Some("https://example.org/blog/notes/read/")
    );
    assert!(named
        .visit_candidates("/blog/notes/read/")?
        .contains(&path.to_owned()));
    for bad in [".private", "_index.md", "_backup.assets"] {
        fs::write(&cfg, text.replace("_renamed", bad))?;
        assert!(open().is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn b190_explorer_groups_only_the_configured_folder_file_after_posts() -> anyhow::Result<()> {
    let root = tempdir()?;
    fs::write(root.path().join("config.toml"), "content_dir = 'content'")?;
    fs::write(root.path().join("hugo.toml"), "contentDir = 'content'")?;
    let content = root.path().join("content");
    let dir = content.join("notes");
    fs::create_dir_all(dir.join("z-folder"))?;
    fs::create_dir_all(dir.join("a-folder"))?;
    for name in ["_index.md", "index.md", "a.md", "z.md"] {
        fs::write(dir.join(name), "---\nweight: -100\n---\nPage\n")?;
    }
    let names = |site: &Workspace| -> anyhow::Result<Vec<String>> {
        Ok(site
            .editor_entries("notes")?
            .into_iter()
            .map(|(entry, _)| entry.name)
            .collect())
    };
    for engine in [Innk, Hugo] {
        let site = Workspace::open(Store::local(root.path())?, engine, None)?;
        assert_eq!(
            names(&site)?,
            [
                "a-folder",
                "z-folder",
                "a.md",
                "index.md",
                "z.md",
                "_index.md"
            ]
        );
    }
    let plain = Workspace::open(Store::local(&content)?, Markdown, None)?;
    assert_eq!(
        names(&plain)?,
        [
            "a-folder",
            "z-folder",
            "_index.md",
            "a.md",
            "index.md",
            "z.md"
        ]
    );
    Ok(())
}

#[test]
fn b189_plain_markdown_file_named_index_is_still_an_ordinary_file() -> anyhow::Result<()> {
    let root = tempdir()?;
    let editor = Workspace::open(Store::local(root.path())?, Markdown, None)?;
    let post = editor.create("_index.md", "Text")?;
    assert!(editor.info.capabilities.folder.is_none());
    assert!(editor.folder("").is_err());
    assert_eq!(editor.editor_entries("")?[0].0.name, "_index.md");
    let moved = editor.move_post(&post.path, &post.revision, "ordinary.md")?;
    assert_eq!(moved.text, post.text);
    editor.remove_entry(&moved.path, false, Some(&moved.revision))?;
    Ok(())
}

#[test]
fn b161_folder_index_follows_directory_without_becoming_an_article() -> anyhow::Result<()> {
    let (root, editor) = site();
    let base = root.path().join("articles");
    let doc = editor.create("docs/rust/guide.md", "Guide")?;
    let policy =
        "---\ntitle: 체계\nvisibility: private\naliases: [Old/Path]\nweight: -1\n---\nNotes";
    let folder = editor.folder("docs")?;
    assert!(editor.info.capabilities.folder.is_some());
    assert!(folder.text.is_none());
    assert_eq!(folder.inherited, "public");
    assert!(!base.join("docs/_index.md").exists());
    editor.save_folder("docs", &folder.revision, policy)?;
    let leaf = editor.folder("docs/rust")?;
    assert_eq!(leaf.inherited, "private");
    editor.save_folder(
        "docs/rust",
        &leaf.revision,
        "---\nvisibility: public\n---\n",
    )?;
    assert_eq!(editor.list("docs")?.len(), 1);
    assert_eq!(editor.list("docs/rust")?.len(), 1);
    // B189. Raw editing is allowed through the same policy checks as the dialog.
    let settings = editor.read("docs/_index.md")?;
    assert_eq!(settings.text, policy);
    assert!(settings.fields.is_empty() && settings.page_url.is_none());
    assert!(editor
        .create("docs/_index.md", "Must not be a post")
        .is_err());
    assert_eq!(editor.read("docs/rust/guide.md")?.text, doc.text);
    editor.move_directory("docs", "new")?;
    assert_eq!(editor.folder("new")?.text.as_deref(), Some(policy));
    assert_eq!(editor.folder("new/rust")?.inherited, "private");
    assert_eq!(editor.read("new/rust/guide.md")?.text, doc.text);
    editor.move_directory("new/rust", "new/code")?;
    editor.remove_entry("new/code/guide.md", false, Some(&doc.revision))?;
    assert!(base.join("new/code/_index.md").is_file());
    editor.remove_entry("new", true, None)?;
    assert!(!base.join("new").exists());
    Ok(())
}

#[test]
fn b162_folder_conflicts_invalid_settings_and_inherited_visibility() -> anyhow::Result<()> {
    let (root, editor) = site();
    editor.create("a/b/note.md", "Note")?;
    let base = root.path().join("articles");
    let a = editor.folder("a")?;
    let b = editor.folder("a/b")?;
    for invalid in [
        "---\nvisibility: privat\n---",
        "---\nweight: 2147483648\n---",
        "---\nfoo: false\n---",
        "---\ntitle: ' '\n---",
        "---\naliases: [a/../b]\n---",
        "missing",
    ] {
        assert!(editor.save_folder("a", &a.revision, invalid).is_err());
        assert!(!base.join("a/_index.md").exists());
    }
    let public = "---\nvisibility: public\n---\n";
    editor.save_folder("a", &a.revision, "---\nvisibility: private\n---\n")?;
    for (path, rev) in [("a", a.revision), ("a/b", b.revision)] {
        assert!(editor
            .save_folder(path, &rev, public)
            .unwrap_err()
            .is::<Conflict>());
    }
    let b = editor.folder("a/b")?;
    editor.save_folder("a/b", &b.revision, public)?;
    let b = editor.folder("a/b")?;
    assert_eq!(b.inherited, "private");
    fs::write(base.join("_index.md"), "---\nvisibility: draft\n---\n")?;
    assert_eq!(editor.folder("a/b")?.inherited, "draft");
    assert!(editor
        .save_folder("a/b", &b.revision, public)
        .unwrap_err()
        .is::<Conflict>());
    fs::write(base.join("a/b/_index.md"), "unexpected data")?;
    assert!(editor.remove_entry("a", true, None).is_err());
    assert!(base.join("a/b/note.md").is_file());
    assert!(base.join("a/_index.md").is_file());
    // B189. The explicit root represents the workspace's own content folder.
    assert_eq!(editor.folder("")?.inherited, "public");
    assert_eq!(
        editor.read("_index.md")?.text,
        "---\nvisibility: draft\n---\n"
    );
    for path in [
        "/a",
        "../a",
        "a/..",
        "a/b/note.md",
        "_index.md",
        "missing",
        "a/file.assets",
    ] {
        assert!(editor.folder(path).is_err());
    }
    let plain = Workspace::open(Store::local(&base)?, Markdown, None)?;
    assert!(plain.folder("a").is_err());
    assert!(plain.info.capabilities.folder.is_none());
    Ok(())
}

#[test]
fn b161_bundle_folder_policy_moves_with_index() -> anyhow::Result<()> {
    let (_dir, editor) = site();
    let doc = editor.create("start/index.md", "Title")?;
    let folder = editor.folder("start")?;
    let policy = "---\nweight: 2\nvisibility: draft\n---\n";
    editor.save_folder("start", &folder.revision, policy)?;
    let moved = editor.move_post("start/index.md", &doc.revision, "other/index.md")?;
    assert_eq!(moved.text, doc.text);
    assert_eq!(editor.folder("other")?.text.as_deref(), Some(policy));
    Ok(())
}

// B168. Only the editor's innk blog folders mirror the menu. A file path is
// still the original name, including when two display labels are identical.
#[test]
fn b168_editor_folder_order_matches_innk() -> anyhow::Result<()> {
    let (root, _) = site();
    let theme = root.path().join("themes/note");
    let content = root.path().join("articles");
    fs::create_dir_all(&theme)?;
    fs::write(
        root.path().join("config.toml"),
        "content_dir='articles'\ntheme='note'\nsections=[{id='lab',label='연구'}]\n",
    )?;
    for (path, header) in [
        ("first", "weight: -2\nvisibility: private"),
        ("z", "weight: 2\ntitle: '  Alpha  '\nvisibility: draft"),
        ("x", "weight: 2\ntitle: alpha"),
        ("a", "weight: 2\ntitle: Beta"),
        ("last", "weight: 2147483647"),
        ("zero", "weight: 0\ntitle: A"),
        ("bad", "weight: invalid"),
        ("z/b", "weight: 1"),
        ("z/a", "weight: 2"),
        ("lab/z", "weight: 1"),
        ("lab/a", "weight: 2"),
    ] {
        let dir = content.join(path);
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("_index.md"),
            format!("---\n{header}\n---\nweight: -99"),
        )?;
    }
    fs::create_dir(content.join("missing"))?;
    fs::write(content.join("z.md.tmp"), "skip")?;
    fs::write(content.join("post.md"), "---\nvisibility: private\n---\n")?;
    fs::write(content.join("entry.md"), "---\nvisibility: draft\n---\n")?;
    let open = |enabled| {
        fs::write(
            theme.join("theme.toml"),
            format!("folder_navigation={enabled}"),
        )?;
        Workspace::discover(Store::local(root.path())?, None)
    };
    let names = |site: &Workspace, path: &str| -> anyhow::Result<Vec<String>> {
        Ok(site
            .editor_entries(path)?
            .into_iter()
            .map(|(entry, _)| entry.name)
            .collect())
    };
    let site = open(true)?;
    assert_eq!(
        names(&site, "")?,
        ["first", "x", "z", "a", "last", "zero", "bad", "missing", "lab", "entry.md", "post.md"]
    );
    assert_eq!(names(&site, "z")?, ["b", "a", "_index.md"]);
    assert_eq!(names(&site, "lab")?, ["a", "z"]);
    assert_eq!(site.list("z")?[0].name, "a");
    assert!(!content.join("missing/_index.md").exists());
    assert!(site.folder("bad").is_err());
    let old = site.folder("z/a")?;
    site.save_folder("z/a", &old.revision, "---\nweight: -1\n---\n")?;
    assert_eq!(names(&site, "z")?, ["a", "b", "_index.md"]);
    fs::write(content.join("z/a/_index.md"), "---\nweight: 9\n---\n")?;
    assert_eq!(names(&site, "z")?, ["b", "a", "_index.md"]);
    assert_eq!(names(&open(false)?, "z")?, ["a", "b", "_index.md"]);
    Ok(())
}

#[test]
fn b161_theme_selects_folder_or_per_article_category() -> anyhow::Result<()> {
    use im_not_notion::workspace::PostField;
    let (root, _) = site();
    let theme = root.path().join("themes/note");
    fs::create_dir_all(&theme)?;
    fs::write(
        root.path().join("config.toml"),
        "content_dir='articles'\ntheme='note'\n",
    )?;
    let original = "---\ntitle: Hello\ncategory: Old\nvisibility: public\n---\nBody";
    fs::write(root.path().join("articles/hello.md"), original)?;
    for mode in [true, false] {
        fs::write(
            theme.join("theme.toml"),
            format!("folder_navigation={mode}"),
        )?;
        let editor = Workspace::open(Store::local(root.path())?, Innk, None)?;
        let doc = editor.read("hello.md")?;
        assert_eq!(editor.info.capabilities.folder_navigation, mode);
        assert_eq!(doc.fields.contains(&PostField::Category), !mode);
        assert!(doc.fields.contains(&PostField::Series));
        assert_eq!(doc.text, original);
    }
    Ok(())
}
