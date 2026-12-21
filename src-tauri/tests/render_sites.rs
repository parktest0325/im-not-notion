//! B43, B48, CMS-06..08. The innk integration runner creates independent, temporary sites.
//! Compile the normal public workspace API here. No alternate writer or test-only CMS command.
use anyhow::{ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use im_not_notion::workspace::{Store, Workspace, WorkspaceProfile};
use std::path::PathBuf;

const PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";

#[test]
#[ignore = "Run python tools/check_workspace.py from the innk repository"]
fn render_sites() -> Result<()> {
    let root = PathBuf::from(std::env::var("INN_EDITOR_FIXTURES")?);
    let png = STANDARD.decode(PNG)?;
    let hugo = Workspace::discover(Store::local(&root.join("hugo"))?, None)?;
    let innk = Workspace::discover(Store::local(&root.join("innk"))?, None)?;
    assert_eq!(hugo.info.profile, WorkspaceProfile::Hugo);
    assert_eq!(innk.info.profile, WorkspaceProfile::Innk);
    assert!(innk.info.shared_password);
    ensure!(
        innk.list("")?.is_empty() && hugo.list("")?.is_empty(),
        "fixtures must be empty"
    );

    let page = hugo.create("blog/start.md", "Hugo title")?;
    let link = hugo.attach(&page.path, &page.revision, &png)?;
    let text = page.text.replace(
        "draft: true",
        "draft: false\nshowList: true\nshowMenu: true\nweight: 7",
    );
    let saved = hugo.save(
        &page.path,
        &page.revision,
        // B58, B59, B60. A moved post keeps the layout, escaped title and literal Unicode.
        format!(
            "{text}HUGO-BODY 🚀 └─\n\n![image]({link}#right-size75-w480px \"Guide & diagram\")"
        ),
    )?;
    let moved = hugo.move_post(&saved.path, &saved.revision, "blog/guide.md")?;
    assert_eq!(hugo.read(&moved.path)?.text, moved.text);
    // B48. These are the paths checked on the rendered sites by tools/check_workspace.py.
    assert_eq!(
        moved.page_url.as_deref(),
        Some("http://localhost/blog/guide/")
    );
    hugo.create("blog/draft.md", "HUGO-DRAFT")?;

    let page = innk.create("intro/한 글.md", "Innk title")?;
    let link = innk.attach(&page.path, &page.revision, &png)?;
    let text = page.text.replace(
        "visibility: draft",
        "visibility: \"public\"\ntags: [\"rust\", \"서버\"]\nseries: \"Rust\"\nseries_order: 1",
    );
    let saved = innk.save(
        &page.path,
        &page.revision,
        format!("{text}INNK-BODY 🚀 └─\n\n![image]({link} \"Guide & diagram\"){{width=480px max-width=60% align=right}}"),
    )?;
    let moved = innk.move_post(&saved.path, &saved.revision, "notes/guide.md")?;
    assert_eq!(innk.read(&moved.path)?.text, moved.text);
    assert_eq!(
        moved.page_url.as_deref(),
        Some("http://127.0.0.1/blog/notes/guide/")
    );
    assert_eq!(moved.text.lines().nth(1), page.text.lines().nth(1));
    // B161–B163. Save the same folder metadata as INN's folder dialog.
    let notes = innk.folder("notes")?;
    innk.save_folder(
        "notes",
        &notes.revision,
        "---\ntitle: Folder notes\nweight: 3\nvisibility: public\n---\n",
    )?;
    let hidden = innk.create("concealed/child/note.md", "Unlisted by parent")?;
    innk.save(
        &hidden.path,
        &hidden.revision,
        hidden
            .text
            .replace("visibility: draft", "visibility: public")
            + "FOLDER-PRIVATE-BODY",
    )?;
    innk.save_folder(
        "concealed",
        &innk.folder("concealed")?.revision,
        "---\ntitle: Private subtree\nvisibility: private\n---\n",
    )?;
    innk.create("draft.md", "INNK-DRAFT")?;
    // Exercise both kinds of protection with the public test fixture's password.
    let config: toml::Table =
        toml::from_str(&std::fs::read_to_string(root.join("innk/config.toml"))?)?;
    let individual = format!("private\npassword_hash: {}", config["post_password_hash"]);
    for (path, title, state, marker) in [
        (
            "protected/index.md",
            "Innk protected",
            "public\nprotected: true",
            "HIDDEN-BODY",
        ),
        ("unlisted.md", "Unlisted title", "private", "UNLISTED-BODY"),
        (
            "combined.md",
            "Unlisted protected",
            individual.as_str(),
            "COMBINED-BODY",
        ),
        ("projects/one.md", "Innk project", "public", "PROJECT-BODY"),
        // B156. The server's workspace test also verifies this URL over HTTP.
        (
            "research/sample/index.md",
            "Innk research",
            "public",
            "RESEARCH-BODY",
        ),
    ] {
        let page = innk.create(path, title)?;
        let link = innk.attach(path, &page.revision, &png)?;
        let text = page
            .text
            .replace("visibility: draft", &format!("visibility: {state}"));
        let saved = innk.save(
            path,
            &page.revision,
            format!("{text}{marker}\n\n![image]({link})"),
        )?;
        let route = match path {
            "protected/index.md" => "blog/protected/",
            "unlisted.md" => "blog/unlisted/",
            "combined.md" => "blog/combined/",
            "projects/one.md" => "projects/one/",
            "research/sample/index.md" => "research/sample/",
            _ => unreachable!(),
        };
        assert_eq!(saved.page_url, Some(format!("http://127.0.0.1/{route}")));
    }
    Ok(())
}
