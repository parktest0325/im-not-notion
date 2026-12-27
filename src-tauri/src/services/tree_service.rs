//! B54, CMS-21. The tree speaks one relative-path protocol. The registered
//! section adapter alone translates to the leading slashes used by Hugo hooks.
use super::file_service::{self, FileSystemNode, NodeType};
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::{PostLock, Workspace};

pub trait ContentTree {
    fn list(&self, directory: &str) -> Result<Vec<FileSystemNode>>;
    fn create(&self, path: &str, directory: bool, title: Option<&str>) -> Result<String>;
    fn move_entry(
        &self,
        path: &str,
        destination: &str,
        directory: bool,
        revision: Option<&str>,
    ) -> Result<()>;
    fn remove(&self, path: &str, directory: bool, revision: Option<&str>) -> Result<()>;
}

// Borrow the workspace only for the duration of the locked command.
pub fn with_tree<T>(
    workspace: &Workspace,
    task: impl FnOnce(&dyn ContentTree) -> Result<T>,
) -> Result<T> {
    if workspace.uses_sections() {
        let index = workspace
            .folder_filename()
            .context("섹션의 폴더 파일 설정이 없습니다.")?;
        task(&Sections { workspace, index })
    } else {
        task(&Folders { workspace })
    }
}

struct Folders<'a> {
    workspace: &'a Workspace,
}

impl ContentTree for Folders<'_> {
    fn list(&self, directory: &str) -> Result<Vec<FileSystemNode>> {
        Ok(self
            .workspace
            .editor_entries(directory)?
            .into_iter()
            .map(|(entry, state)| FileSystemNode {
                name: entry.name,
                type_: if entry.directory {
                    NodeType::Directory
                } else {
                    NodeType::File
                },
                is_hidden: state
                    .is_some_and(|s| s.visibility == inn_agent::frontmatter::Publication::Private),
                is_draft: state
                    .is_some_and(|s| s.visibility == inn_agent::frontmatter::Publication::Draft),
                lock: state.and_then(PostLock::of),
                children: Default::default(),
            })
            .collect())
    }

    fn create(&self, path: &str, directory: bool, title: Option<&str>) -> Result<String> {
        if directory {
            self.workspace.create_directory(path)?;
        } else {
            // B193. Both omitted and empty titles use the new document's name.
            self.workspace.create(path, title.unwrap_or_default())?;
        }
        Ok(path.into())
    }

    fn move_entry(
        &self,
        path: &str,
        destination: &str,
        directory: bool,
        revision: Option<&str>,
    ) -> Result<()> {
        if directory {
            self.workspace.move_directory(path, destination)
        } else {
            self.workspace.move_post(
                path,
                revision.context("글 버전이 없습니다.")?,
                destination,
            )?;
            Ok(())
        }
    }

    fn remove(&self, path: &str, directory: bool, revision: Option<&str>) -> Result<()> {
        self.workspace.remove_entry(path, directory, revision)
    }
}

struct Sections<'a> {
    workspace: &'a Workspace,
    index: &'a str,
}

fn section_path(path: &str) -> Result<String> {
    inn_agent::validate(path)?;
    Ok(format!("/{path}"))
}

impl ContentTree for Sections<'_> {
    fn list(&self, directory: &str) -> Result<Vec<FileSystemNode>> {
        ensure!(directory.is_empty(), "섹션 트리는 최상위에서 조회하세요.");
        file_service::build_file_tree(self.workspace, self.index)
    }

    fn create(&self, path: &str, directory: bool, _title: Option<&str>) -> Result<String> {
        let mut path = section_path(path)?;
        if directory {
            path.push('/');
            path.push_str(self.index);
        }
        let created = file_service::create_content(&path, directory.then_some(self.index))?;
        self.workspace.update_hugo_cache(&created, None);
        Ok(created.trim_start_matches('/').to_owned())
    }

    fn move_entry(
        &self,
        path: &str,
        destination: &str,
        _directory: bool,
        _revision: Option<&str>,
    ) -> Result<()> {
        self.workspace.check_independent_path(path)?;
        self.workspace.check_independent_path(destination)?;
        let src = section_path(path)?;
        let dst = section_path(destination)?;
        file_service::move_content(self.workspace, &src, &dst)?;
        self.workspace.update_hugo_cache(&src, Some(&dst));
        Ok(())
    }

    fn remove(&self, path: &str, _directory: bool, _revision: Option<&str>) -> Result<()> {
        self.workspace.check_independent_path(path)?;
        let path = section_path(path)?;
        file_service::remove_content(&path)?;
        self.workspace.update_hugo_cache(&path, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use im_not_notion::workspace::{Conflict, Store, WorkspaceProfile};
    use std::fs;

    // B54. Exercise exactly the same command adapter on all local layouts.
    #[test]
    fn b54_folder_actions_preserve_revision_and_attachment_rules() -> Result<()> {
        for engine in [
            WorkspaceProfile::Markdown,
            WorkspaceProfile::Innk,
            WorkspaceProfile::Hugo,
        ] {
            let dir = tempfile::tempdir()?;
            fs::create_dir(dir.path().join("content"))?;
            fs::write(dir.path().join("config.toml"), "content_dir='content'")?;
            fs::write(dir.path().join("hugo.toml"), "contentDir='content'")?;
            let workspace = Workspace::open(Store::local(dir.path())?, engine, None)?;
            with_tree(&workspace, |tree| {
                // B193. Test the real adapter, including an omitted IPC field.
                for title in [None, Some("  ")] {
                    let path = if title.is_none() {
                        "첫 글.v2.md"
                    } else {
                        "two.md"
                    };
                    tree.create(path, false, title)?;
                    assert_eq!(
                        workspace.read(path)?.title.as_deref(),
                        path.strip_suffix(".md")
                    );
                }
                assert_eq!(tree.create("folder", true, None)?, "folder");
                assert_eq!(
                    tree.create("folder/a.md", false, Some("Test"))?,
                    "folder/a.md"
                );
                let list = tree.list("folder")?;
                // B194. A folder file follows the article in the explorer only on supporting engines.
                let mut names = vec!["a.md"];
                names.extend(workspace.folder_filename());
                assert_eq!(
                    list.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
                    names
                );
                assert_eq!(list[0].type_, NodeType::File);
                assert!(list[0].children.is_empty() && !list[0].is_hidden);
                let doc = workspace.read("folder/a.md")?;
                assert_eq!(doc.title.as_deref(), Some("Test"));
                let link = workspace.attach(&doc.path, &doc.revision, b"\x89PNG\r\n\x1a\n")?;
                let saved =
                    workspace.save(&doc.path, &doc.revision, format!("{}![]({link})", doc.text))?;
                assert!(tree.move_entry(&doc.path, "b.md", false, None).is_err());
                let stale = tree
                    .move_entry(&doc.path, "b.md", false, Some(&doc.revision))
                    .unwrap_err();
                assert!(stale.is::<Conflict>());
                tree.move_entry("folder", "moved", true, None)?;
                // B58. Only the Hugo source contains its parent directory in attachment URLs.
                let after_folder = workspace.read("moved/a.md")?;
                assert_eq!(
                    saved.revision != after_folder.revision,
                    engine == WorkspaceProfile::Hugo
                );
                tree.move_entry("moved/a.md", "b.md", false, Some(&after_folder.revision))?;
                let moved = workspace.read("b.md")?;
                assert_eq!(moved.fields, doc.fields);
                let link = link
                    .replace("a.assets/", "b.assets/")
                    .replace("/folder/a.md/", "/b.md/");
                assert!(moved.text.contains(&link));
                assert!(workspace
                    .image("b.md", &link)?
                    .starts_with("data:image/png;"));
                assert!(tree
                    .remove("b.md", false, Some(&doc.revision))
                    .unwrap_err()
                    .is::<Conflict>());
                tree.remove("b.md", false, Some(&moved.revision))?;
                tree.remove("moved", true, None)?;
                assert!(workspace.read("b.md").is_err());
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn b54_section_hook_paths_are_relative_at_the_workspace_boundary() {
        assert_eq!(section_path("blog/note.md").unwrap(), "/blog/note.md");
        for path in ["", "/", "/blog/note.md", "blog/../x.md", "blog//x.md"] {
            assert!(section_path(path).is_err());
        }
    }
}
