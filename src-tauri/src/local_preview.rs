//! B44. The portable editor adds sample sites and keeps its own client settings.
//! The regular editor does not look for a manifest in the current working directory.
use crate::types::config::{server_entry::LocalFolder, ClientConfig, ServerEntry};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
};

fn beside(exe: &Path) -> Option<PathBuf> {
    let name = exe.file_name()?.to_str()?;
    (name.eq_ignore_ascii_case("INN.local.exe") || name.eq_ignore_ascii_case("INN.local"))
        .then(|| exe.with_file_name("INN.local.json"))
}

pub fn manifest_path() -> Result<Option<PathBuf>> {
    Ok(beside(&env::current_exe()?))
}

// Pick storage by executable name even if the sample manifest is missing or malformed.
pub fn client_config_path() -> Result<Option<PathBuf>> {
    Ok(manifest_path()?.map(|p| p.with_file_name("INN.local.client.json")))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub id: String,
    pub name: String,
    pub port: u16,
    root: String,
    config: String,
    // B180. Sample sections seed the ordinary local site preferences on first use.
    #[serde(default)]
    explorer_sections: Vec<crate::types::config::cms_config::ExplorerSection>,
    #[serde(default)]
    explorer_root: Option<crate::types::config::cms_config::ExplorerRoot>,
    #[serde(default)]
    explorer_folders_only: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub sites: Vec<Site>,
}

impl Manifest {
    pub fn load(file: &Path) -> Result<Self> {
        let text = fs::read_to_string(file)
            .with_context(|| format!("로컬 테스트 설정을 읽지 못했습니다. {}", file.display()))?;
        let manifest: Self = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .context("INN.local.json 형식을 확인하세요.")?;
        ensure!(!manifest.sites.is_empty(), "등록된 테스트 서버가 없습니다.");
        let (mut ids, mut ports, mut roots) = (HashSet::new(), HashSet::new(), HashSet::new());
        for site in &manifest.sites {
            crate::types::config::cms_config::validate_layout(
                &site.explorer_sections,
                site.explorer_root.as_ref(),
                site.explorer_folders_only,
            )?;
            ensure!(
                !site.id.trim().is_empty() && !site.name.trim().is_empty() && ids.insert(&site.id),
                "테스트 서버 이름과 고유 ID를 확인하세요."
            );
            ensure!(
                site.port != 0 && ports.insert(site.port),
                "테스트 서버 포트를 확인하세요."
            );
            ensure!(
                !site.root.is_empty()
                    && !site.root.starts_with('.')
                    && !site.root.contains(['/', '\\', ':'])
                    && roots.insert(site.root.to_lowercase()),
                "서버마다 실행 폴더 아래의 서로 다른 폴더를 지정하세요."
            );
        }
        Ok(manifest)
    }

    // B44, B45. The manifest provides first-run defaults, never a second list.
    fn into_client(self) -> ClientConfig {
        let servers: Vec<_> = self
            .sites
            .into_iter()
            .map(|site| ServerEntry {
                id: site.id,
                name: site.name,
                local: Some(LocalFolder {
                    root: site.root,
                    config: site.config,
                    port: Some(site.port),
                    explorer_sections: site.explorer_sections,
                    explorer_root: site.explorer_root,
                    explorer_folders_only: site.explorer_folders_only,
                    ..LocalFolder::default()
                }),
                ..ServerEntry::default()
            })
            .collect();
        let initial = servers
            .iter()
            .find(|s| s.id == "innk")
            .or(servers.first())
            .map(|s| s.id.clone())
            .unwrap_or_default();
        ClientConfig::new(initial, servers, String::new())
    }
}

pub fn initial_client() -> Result<ClientConfig> {
    if let Some(path) = manifest_path()? {
        if path.try_exists()? {
            return Ok(Manifest::load(&path)?.into_client());
        }
    }
    Ok(ClientConfig::default())
}

// Relative roots keep the portable installation relocatable. Selected folders use absolute paths.
pub fn resolve_folder(root: &str) -> Result<PathBuf> {
    let path = Path::new(root);
    if path.is_absolute() {
        return Ok(path.to_owned());
    }
    let file = manifest_path()?.context("폴더의 절대 경로를 선택하세요.")?;
    relative_folder(file.parent().context("실행 폴더가 없습니다.")?, root)
}

fn relative_folder(base: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':']),
        "실행 파일 옆 폴더 이름이나 절대 경로를 입력하세요."
    );
    let base = base.canonicalize()?;
    let path = base.join(name);
    let resolved = path
        .canonicalize()
        .with_context(|| format!("폴더를 확인하세요. {name}"))?;
    ensure!(
        resolved.parent() == Some(base.as_path()) && resolved == path,
        "실행 폴더에 있는 실제 사이트를 지정하세요."
    );
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use im_not_notion::workspace::{Store, Workspace, WorkspaceProfile};

    const SITES: &str = r#"{"sites":[
        {"id":"a","name":"첫 번째","port":1313,"root":"hugo","config":"hugo.toml"},
        {"id":"b","name":"두 번째","port":8082,"root":"innk","config":"config.toml"}
    ]}"#;

    #[test]
    fn portable_mode_never_depends_on_the_working_directory_or_config_existence() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let manifest = root.join("INN.local.json");
        assert_eq!(beside(&root.join("inn.LOCAL.exe")), Some(manifest.clone()));
        assert!(Manifest::load(&manifest).is_err());
        fs::write(&manifest, SITES).unwrap();
        assert!(beside(&root.join("im_not_notion.exe")).is_none());
        assert!(beside(&root.join("INN.exe")).is_none());
    }

    #[test]
    fn local_test_sites_discover_distinct_engines_and_preserve_the_manifest() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let file = dir.join("INN.local.json");
        fs::write(&file, SITES)?;
        for name in ["hugo", "innk"] {
            fs::create_dir_all(dir.join(name).join("content"))?;
        }
        fs::write(dir.join("hugo/hugo.toml"), "title='Hugo'")?;
        fs::write(dir.join("innk/config.toml"), "content_dir='content'")?;
        let client = Manifest::load(&file)?.into_client();
        let open = |index: usize| -> Result<Workspace> {
            let local = client.servers[index].local.as_ref().unwrap();
            Workspace::discover(
                Store::local(&relative_folder(dir, &local.root)?)?,
                Some(&local.config),
            )
        };
        let hugo = open(0)?;
        let innk = open(1)?;
        assert_eq!(hugo.info.profile, WorkspaceProfile::Hugo);
        assert_eq!(innk.info.profile, WorkspaceProfile::Innk);
        assert!(!hugo.uses_sections() && !innk.uses_sections());
        assert_ne!(hugo.info.id, innk.info.id);
        assert!(relative_folder(dir, "missing").is_err());
        let post = "blog/test.md";
        assert!(hugo.create(post, "Hugo")?.text.contains("draft: true"));
        assert!(innk
            .create(post, "innk")?
            .text
            .contains("visibility: draft"));
        assert!(hugo.read(post)?.text.contains("Hugo"));
        assert_eq!(fs::read_to_string(file)?, SITES);
        Ok(())
    }

    #[test]
    fn b180_sample_sections_seed_only_the_local_settings() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("INN.local.json");
        let sample = SITES.replace(
            r#""config":"hugo.toml""#,
            // B186. A customized root, including its order, is also a local preference.
            r#""config":"hugo.toml","explorer_root":{"label":"문서","position":1},"explorer_sections":[{"folder":"archive","label":"아카이브"}]"#,
        );
        fs::write(&file, &sample)?;
        let client = Manifest::load(&file)?.into_client();
        assert_eq!(
            client.servers[0].local.as_ref().unwrap().explorer_sections[0].label,
            "아카이브"
        );
        let root = client.servers[0]
            .local
            .as_ref()
            .unwrap()
            .explorer_root
            .as_ref()
            .unwrap();
        assert_eq!(root.label, "문서");
        assert_eq!(root.position, 1);
        assert!(client.servers[1]
            .local
            .as_ref()
            .unwrap()
            .explorer_sections
            .is_empty());
        fs::write(&file, sample.replace("archive", "../escape"))?;
        assert!(Manifest::load(&file).is_err());
        Ok(())
    }

    #[test]
    fn invalid_test_binding_cannot_open_other_folders() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("INN.local.json");
        for data in [
            String::from("{}"),
            SITES.replace("1313", "8082"),
            SITES.replace("\"b\"", "\"a\""),
            SITES.replace("\"hugo\"", "\"..\""),
            SITES.replace("\"innk\"", "\"x/y\""),
            SITES.replace("\"innk\"", "\"HUGO\""),
        ] {
            fs::write(&file, data)?;
            assert!(Manifest::load(&file).is_err());
        }
        fs::create_dir(temp.path().join("hugo"))?;
        fs::write(&file, SITES.replace("hugo.toml", "../wrong.toml"))?;
        let client = Manifest::load(&file)?.into_client();
        let folder = client.servers[0].local.as_ref().unwrap();
        let root = relative_folder(temp.path(), &folder.root)?;
        assert!(Workspace::discover(Store::local(&root)?, Some(&folder.config)).is_err());
        assert!(relative_folder(temp.path(), "../other").is_err());
        Ok(())
    }
}
