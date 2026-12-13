//! CMS-02, CMS-03, CMS-06, CMS-07, CMS-08, B43.
use im_not_notion::workspace::{Conflict, Store, Workspace, WorkspaceProfile::*};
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
    let editor =
        Workspace::configured_hugo(Store::local(root.path()).unwrap(), "unlisted", "static")
            .unwrap();
    let post = editor.read("blog/page.md").unwrap();
    let saved = editor
        .save(&post.path, &post.revision, "after".into())
        .unwrap();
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
    assert!(link.starts_with("/blog/"));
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
    assert!(moved.text.contains(&link));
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
    assert!(!editor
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
