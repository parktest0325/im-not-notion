//! CMS-03/05. A connection resolves an engine in Rust. The menu only sends a connection ID.
use super::{config_service, ssh_service::workspace_session};
use crate::local_preview::resolve_folder;
use crate::types::config::{
    cms_config::{validate_layout, ExplorerRoot, ExplorerSection, InnkConfig, SiteEngine},
    AppConfig,
};
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::{Store, Workspace, WorkspaceInfo, WorkspaceMatch, WorkspaceProfile};
use serde::Serialize;
use std::collections::HashMap;
use typeshare::typeshare;

#[typeshare]
#[derive(Serialize)]
pub struct SavedSite {
    id: String,
    name: String,
    recent: bool,
    // B89. No encrypted password is sent to the connection menu.
    #[serde(skip_serializing_if = "Option::is_none")]
    password_required: Option<bool>,
}

pub fn available_sites() -> Result<Vec<SavedSite>> {
    Ok(sites(&config_service::get_app_config()?))
}

// B45. Expose a common menu, without private paths or SSH connection details.
pub fn sites(config: &AppConfig) -> Vec<SavedSite> {
    config
        .servers
        .iter()
        .map(|s| SavedSite {
            id: s.id.clone(),
            name: s.display_name(),
            recent: s.id == config.last_opened,
            password_required: s.ssh_config.unreadable.as_ref().map(|_| true),
        })
        .collect()
}

#[typeshare]
#[derive(Serialize)]
pub struct OpenedWorkspace {
    pub site: WorkspaceInfo,
    pub root: String,
    pub shortcuts: HashMap<String, Vec<String>>,
    pub plugin_local_path: String,
    // B180. This is an explorer view and never a public section definition.
    pub explorer_sections: Vec<ExplorerSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explorer_root: Option<ExplorerRoot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explorer_folders_only: Option<bool>,
    // B186. Retain every legacy view even when SFTP enumerates just its parent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registered_paths: Vec<String>,
}

// B46. Retain the single-round-trip search for existing Hugo servers. Some
// accounts allow SFTP but no shell, so always have a transport-independent fallback.
pub fn search(
    workspace: &Workspace,
    query: &str,
    tags: &[String],
    all: bool,
) -> Result<Vec<WorkspaceMatch>> {
    if workspace.uses_sections() && !workspace.info.agent {
        if let Ok(results) = super::ssh_service::search_content(query, tags, all) {
            return Ok(results);
        }
    }
    workspace.search(query, tags, all)
}

pub fn open_innk(site: &InnkConfig, use_agent: bool) -> Result<Workspace> {
    innk_with(workspace_session()?, site, use_agent)
}

fn innk_with(session: ssh2::Session, site: &InnkConfig, use_agent: bool) -> Result<Workspace> {
    let path = site.config_path.trim();
    let config = (!path.is_empty()).then_some(path);
    let store = Store::ssh(session, site.base_path.trim(), use_agent)?;
    Workspace::open(store, WorkspaceProfile::Innk, config)
}

fn discover_folder(root: &std::path::Path, config: &str) -> Result<Workspace> {
    let path = config.trim();
    Workspace::discover(Store::local(root)?, (!path.is_empty()).then_some(path))
}

// B186. Reuse the engine's layout resolver without activating the site,
// running a helper, walking content or returning any raw TOML or credentials.
#[derive(Serialize)]
pub struct ExplorerSource {
    content_dir: String,
    content_sections: Vec<im_not_notion::workspace::ContentSection>,
}

pub fn inspect_explorer(
    root: String,
    config: String,
    token: Option<String>,
) -> Result<ExplorerSource> {
    let workspace = if let Some(token) = token {
        let site = InnkConfig {
            base_path: root,
            config_path: config,
        };
        innk_with(config_service::preview::session_for(&token)?, &site, false)?
    } else {
        discover_folder(&resolve_folder(&root)?, &config)?
    };
    Ok(ExplorerSource {
        content_dir: workspace.info.content_dir,
        content_sections: workspace
            .info
            .capabilities
            .content_sections
            .unwrap_or_default(),
    })
}

// CMS-12, B45. All site types use one ID and are remembered only after opening.
pub fn open_server(server_id: &str) -> Result<(Workspace, OpenedWorkspace)> {
    let config = config_service::get_app_config()?;
    let entry = config
        .servers
        .iter()
        .find(|s| s.id == server_id)
        .context("등록된 연결을 찾지 못했습니다.")?;
    let result = if let Some(local) = &entry.local {
        config_service::disconnect();
        let root = resolve_folder(&local.root)?;
        let mut workspace = discover_folder(&root, &local.config)?;
        // B48. A preview port belongs to this open workspace, never the selected menu row.
        if let Some(port) = local.port {
            workspace.set_site_url(&format!("http://127.0.0.1:{port}/"));
        }
        workspace.info.server_id = Some(server_id.into());
        workspace.info.capabilities.server_restart =
            super::server_service::launcher(&workspace).is_some();
        validate_layout(
            &local.explorer_sections,
            local.explorer_root.as_ref(),
            local.explorer_folders_only,
        )?;
        let opened = OpenedWorkspace {
            explorer_sections: local.explorer_sections.clone(),
            explorer_root: local.explorer_root.clone(),
            explorer_folders_only: local.explorer_folders_only,
            registered_paths: Vec::new(),
            site: workspace.info.clone(),
            root: root.to_string_lossy().into_owned(),
            shortcuts: local.shortcuts.clone(),
            plugin_local_path: if workspace.info.capabilities.plugins {
                super::plugin_service::source_path(config.plugin_local_path)?
            } else {
                String::new()
            },
        };
        (workspace, opened)
    } else {
        open_remote(server_id).inspect_err(|_| config_service::disconnect())?
    };
    config_service::remember_workspace(server_id).inspect_err(|_| config_service::disconnect())?;
    Ok(result)
}

fn open_remote(server_id: &str) -> Result<(Workspace, OpenedWorkspace)> {
    let active = config_service::connect_saved_server(server_id)?;
    let site = active.cms_config;
    site.validate_explorer()?;
    let (mut workspace, root, registered_paths) = match site.engine {
        SiteEngine::Innk => (
            open_innk(&site.innk_config, site.use_agent)?,
            site.innk_config.base_path,
            Vec::new(),
        ),
        SiteEngine::Hugo => {
            ensure!(
                !site.hugo_config.base_path.is_empty(),
                "연결 관리에서 이 연결을 수정하고 사이트 탭에 블로그 서버와 폴더를 등록하세요."
            );
            let hugo = site.hugo_config;
            let store = Store::ssh(workspace_session()?, &hugo.base_path, site.use_agent)?;
            let mut workspace =
                Workspace::configured_hugo(store, &hugo.hidden_path, &hugo.image_path)?;
            workspace.set_site_url(&hugo.url);
            (workspace, hugo.base_path, hugo.content_paths)
        }
    };
    workspace.info.server_id = Some(server_id.into());
    // B55. Probe once per connection. A missing shell or cron cannot break SFTP editing.
    workspace.info.capabilities.cron =
        workspace.info.capabilities.plugins && super::plugin_service::cron_available();
    let opened = OpenedWorkspace {
        explorer_sections: site.explorer_sections,
        explorer_root: site.explorer_root,
        explorer_folders_only: site.explorer_folders_only,
        registered_paths,
        site: workspace.info.clone(),
        root,
        shortcuts: active.shortcuts,
        plugin_local_path: if workspace.info.capabilities.plugins {
            super::plugin_service::source_path(active.plugin_local_path)?
        } else {
            String::new()
        },
    };
    Ok((workspace, opened))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::config::{ServerEntry, SshConfig};

    #[test]
    fn menu_receives_only_names_ids_and_last_selection() {
        let config = AppConfig {
            active_server: "a".into(),
            last_opened: "a".into(),
            servers: vec![
                ServerEntry {
                    id: "a".into(),
                    name: "작업실".into(),
                    local: None,
                    remote_site_dir: None,
                    ssh_config: SshConfig {
                        host: "test.local".into(),
                        ..Default::default()
                    },
                },
                ServerEntry {
                    id: "b".into(),
                    ssh_config: SshConfig {
                        host: "second.local".into(),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(sites(&config)).unwrap(),
            serde_json::json!([
                {"id":"a", "name":"작업실","recent":true},
                {"id":"b", "name":"second.local","recent":false},
            ])
        );
    }

    fn server(id: &str, port: u16) -> ServerEntry {
        ServerEntry {
            id: id.into(),
            name: format!("QA {id}"),
            local: None,
            remote_site_dir: None,
            ssh_config: SshConfig {
                host: "127.0.0.1".into(),
                port: port.to_string(),
                username: "editor".into(),
                password: "test-only".into(),
                ..Default::default()
            },
        }
    }

    // CMS-05, CMS-12, B44, B45. Run twice in each executable mode using the same settings.
    #[test]
    #[ignore = "python tests/loopback_sftp.py"]
    fn register_first_server_from_an_empty_home() -> Result<()> {
        use crate::types::config::{server_entry::LocalFolder, ClientConfig};
        use std::{env, path::PathBuf};
        let client = ClientConfig::get_config_path()?;
        let home =
            PathBuf::from(env::var_os("WORKSPACE_TEST_HOME").context("missing test folder")?);
        ensure!(client.parent().unwrap().canonicalize()? == home.canonicalize()?);
        let portable = crate::local_preview::manifest_path()?.is_some();
        assert_eq!(
            client.file_name().unwrap(),
            if portable {
                "INN.local.client.json"
            } else {
                ".inn_config.json"
            }
        );
        let initial = available_sites()?;
        let recent = || -> Result<Option<String>> {
            Ok(available_sites()?
                .into_iter()
                .find(|e| e.recent)
                .map(|e| e.id))
        };
        if env::var_os("WORKSPACE_TEST_RESTART").is_some() {
            assert_eq!(initial.len(), if portable { 4 } else { 2 });
            assert_eq!(recent()?.as_deref(), Some("ssh"));
            let (remote, _) = open_server("ssh")?;
            assert_eq!(remote.read("same.md")?.text, "SSH");
            drop(remote);
            let (markdown, info) = open_server("notes")?;
            assert_eq!(info.site.profile, WorkspaceProfile::Markdown);
            assert_eq!(info.shortcuts["save"], ["Ctrl+S"]);
            assert_eq!(markdown.read("same.md")?.text, "Markdown");
            assert_eq!(ClientConfig::load_from_file()?.active_server, "notes");
            assert!(config_service::get_app_config()?
                .get_active_ssh_config()
                .is_none());
            assert!(config_service::connect_saved_server("notes").is_err());
            drop(markdown);
            config_service::save_servers(Vec::new())?;
            assert!(ClientConfig::load_from_file()?.servers.is_empty());
            assert!(available_sites()?.is_empty());
            return Ok(());
        }

        ensure!(!client.exists(), "empty client file expected");
        assert_eq!(initial.len(), if portable { 2 } else { 0 });
        if portable {
            assert_eq!(recent()?.as_deref(), Some("innk"));
            let (local, _) = open_server("innk")?;
            assert_eq!(local.read("same.md")?.text, "Local");
            assert!(local.info.site_url.is_some());
        }
        let mut entries = config_service::get_app_config()?.servers;
        let mut local = LocalFolder {
            root: home.join("notes").to_string_lossy().into_owned(),
            ..LocalFolder::default()
        };
        local.shortcuts.insert("save".into(), vec!["Ctrl+S".into()]);
        entries.push(ServerEntry {
            id: "notes".into(),
            local: Some(local),
            ..ServerEntry::default()
        });
        config_service::save_servers(entries.clone())?;
        let (notes, _) = open_server("notes")?;
        assert_eq!(notes.read("same.md")?.text, "Markdown");
        drop(notes);
        entries.push(server("ssh", env::var("WORKSPACE_TEST_PORT")?.parse()?));
        config_service::save_servers(entries.clone())?;
        assert!(open_server("ssh").is_err()); // No site binding on the new server.
        assert_eq!(recent()?.as_deref(), Some("notes"));
        let active = config_service::connect_saved_server("ssh")?;
        assert!(active.site_source.is_none());
        let mut site = active.to_server_config();
        site.cms_config.engine = SiteEngine::Innk;
        site.cms_config.innk_config.base_path = "/site".into();
        config_service::save_site("ssh", site)?;
        config_service::disconnect();
        entries.last_mut().unwrap().name = "Renamed SSH".into();
        config_service::save_servers(entries)?;
        assert_eq!(ClientConfig::load_from_file()?.active_server, "notes");
        let (remote, _) = open_server("ssh")?;
        assert_eq!(remote.read("same.md")?.text, "SSH");
        let saved = available_sites()?;
        let selected = saved.iter().find(|s| s.recent).unwrap();
        assert_eq!(selected.id, "ssh");
        assert_eq!(selected.name, "Renamed SSH");
        assert_eq!(remote.info.site_url, None);
        assert_eq!(ClientConfig::load_from_file()?.active_server, "ssh");
        drop(remote);
        config_service::disconnect();
        Ok(())
    }

    #[test]
    #[ignore = "python tests/loopback_sftp.py"]
    fn saved_sites_follow_the_server_and_do_not_mix_settings() -> Result<()> {
        use crate::types::config::ClientConfig;
        use std::{env, fs};
        let file = ClientConfig::get_config_path()?;
        ensure!(!file.exists(), "test requires an empty temporary home");
        let innk = server("innk", env::var("WORKSPACE_TEST_PORT")?.parse()?);
        let hugo = server("hugo", env::var("WORKSPACE_HUGO_PORT")?.parse()?);
        let config = config_service::save_servers(vec![hugo, innk])?;
        assert_eq!(config.active_server, "hugo");
        assert!(open_server("missing").is_err());
        let (legacy, info) = open_server("hugo")?;
        // B54. The UI receives resolved capabilities, not the server configuration.
        let caps = &info.site.capabilities;
        assert_eq!(legacy.folder_filename(), Some("_index.md"));
        assert!(legacy.uses_sections());
        assert!(
            caps.plugins
                && caps.server_restart
                && caps.sync_images
                && caps.terminal
                && caps.file_explorer
        );
        use im_not_notion::workspace::ImageSyntax;
        assert_eq!(caps.image_syntax, ImageSyntax::Fragment);
        assert!(caps.hidden_dir.is_none());
        assert!(serde_json::to_value(&info)?.get("hugo").is_none());
        assert_eq!(config_service::get_hugo_config()?.content_paths, ["blog"]);
        assert_eq!(legacy.read("blog/same.md")?.text, "Hugo");
        // B46. The fixture exposes SFTP but explicitly denies shell requests.
        let matches = search(&legacy, "Hugo", &[], false)?;
        assert!(matches
            .iter()
            .any(|m| m.file_path == "blog/same.md" && !m.is_hidden));

        // CMS-08, B43. Legacy sites may omit both image_path and hidden_path.
        use crate::services::{file_service::sync_pasted_refs, tree_service::with_tree};
        with_tree(&legacy, |tree| {
            let list = tree.list("")?;
            assert_eq!(list[0].name, "blog");
            assert!(list[0].children.contains_key("same.md"));
            assert!(tree.list("blog").is_err());
            Ok(())
        })?;
        // B189. SFTP-only Hugo can save the same page from either view.
        let section = legacy.folder("blog")?;
        let page = "---\ntitle: Blog\nweight: 7\n---\nExisting body";
        legacy.save_folder("blog", &section.revision, page)?;
        let section = legacy.folder("blog")?;
        let changed = page.replace("weight: 7", "weight: 3");
        legacy.save_folder("blog", &section.revision, &changed)?;
        let raw = legacy.read("blog/_index.md")?;
        assert_eq!(raw.text, changed);
        assert!(raw.fields.is_empty());
        for (dir, weight) in [("blog/a-section", "11"), ("blog/z-section", "-2")] {
            legacy.create(&format!("{dir}/_index.md"), "Section")?;
            let current = legacy.folder(dir)?;
            legacy.save_folder(
                dir,
                &current.revision,
                &page.replace("weight: 7", &format!("weight: {weight}")),
            )?;
        }
        with_tree(&legacy, |tree| {
            let list = tree.list("")?;
            assert!(list[0].children.contains_key("_index.md"));
            let children = &list[0].children;
            // B190. A folder file belongs last even when its weight is lower.
            let names = children.keys().map(String::as_str).collect::<Vec<_>>();
            assert_eq!(&names[..2], ["z-section", "a-section"]);
            assert_eq!(names.last(), Some(&"_index.md"));
            assert!(names[2..names.len() - 1].contains(&"same.md"));
            assert!(tree.remove("blog/_index.md", false, None).is_err());
            assert!(tree
                .move_entry("blog/_index.md", "blog/other.md", false, None)
                .is_err());
            assert!(tree
                .move_entry("blog/same.md", "blog/_index.md", false, None)
                .is_err());
            Ok(())
        })?;
        let post = legacy.create("blog/old name.md", "Hugo images")?;
        let url = legacy.attach(&post.path, &post.revision, b"\x89PNG\r\n\x1a\n")?;
        let sample = format!("![pic]({url}#center)");
        let text = format!("{}{}", post.text, sample);
        legacy.save(&post.path, &post.revision, text)?;
        let copied = sync_pasted_refs(&legacy, "/blog/second.md", &sample)?;
        assert!(copied.starts_with("![pic](/blog/second.md/"));
        with_tree(&legacy, |tree| {
            tree.move_entry("blog/old name.md", "blog/new #1.md", false, None)
        })?;
        let moved = legacy.read("blog/new #1.md")?;
        let new_url = url.replace("old%20name", "new%20%231");
        assert!(moved.text.contains(&format!("({new_url}#center)")));
        assert!(legacy
            .image(&moved.path, &new_url)?
            .starts_with("data:image/png;"));
        // The test server refuses the second rewrite. The first and both paths must recover.
        assert!(with_tree(&legacy, |tree| {
            tree.move_entry("blog/group", "blog/retry", true, None)
        })
        .is_err());
        for file in ["a", "blocked"] {
            let restored = legacy.read(&format!("blog/group/{file}.md"))?;
            assert!(restored.text.contains("/blog/group/"));
        }
        drop(legacy);
        config_service::disconnect();

        let (workspace, info) = open_server("innk")?;
        assert_eq!(info.site.profile, WorkspaceProfile::Innk);
        let caps = &info.site.capabilities;
        assert!(caps.terminal && caps.file_explorer);
        assert_eq!(caps.image_syntax, ImageSyntax::Attributes);
        assert!(caps.plugins && !caps.cron && caps.server_restart && !caps.sync_images);
        assert!(caps.folder.is_some() && !workspace.uses_sections() && caps.hidden_dir.is_none());
        assert_eq!(workspace.read("blog/same.md")?.text, "innk");
        with_tree(&workspace, |tree| {
            assert!(tree.list("blog")?.iter().any(|item| item.name == "same.md"));
            tree.create("blog/demo.md", false, Some("B54"))?;
            let doc = workspace.read("blog/demo.md")?;
            tree.move_entry(&doc.path, "blog/test.md", false, Some(&doc.revision))?;
            tree.remove("blog/test.md", false, Some(&doc.revision))?;
            assert!(workspace.read("blog/test.md").is_err());
            Ok(())
        })?;
        assert!(config_service::get_hugo_config().is_err());
        assert!(crate::services::setup_service::validate_hugo_project("/site").is_err());
        let site = crate::services::plugin_service::PluginSite::opened(&workspace)?;
        assert_eq!(site.context.content_dir, "content");
        let opened = serde_json::to_string(&info)?;
        for term in [
            "ssh_config",
            "test-only",
            "site_source",
            "hugo_config",
            "extension",
        ] {
            assert!(!opened.contains(term));
        }
        assert_eq!(ClientConfig::load_from_file()?.active_server, "innk");
        drop(workspace);
        let mut site = config_service::get_app_config()?.to_server_config();
        site.shortcuts.insert("save".into(), vec!["Ctrl+S".into()]);
        assert!(config_service::save_site("hugo", site.clone()).is_err());
        let saved = config_service::save_site("innk", site.clone())?;
        assert!(!serde_json::to_string(&saved)?.contains("site_source"));
        config_service::disconnect();
        let (workspace, info) = open_server("innk")?;
        assert_eq!(info.shortcuts["save"], ["Ctrl+S"]);
        drop(workspace);
        config_service::disconnect();
        let (workspace, info) = open_server("hugo")?;
        assert!(info.shortcuts.is_empty());
        assert_eq!(workspace.read("blog/same.md")?.text, "Hugo");
        drop(workspace);
        config_service::disconnect();
        assert!(!fs::read_to_string(file)?.contains("test-only"));
        Ok(())
    }
}
