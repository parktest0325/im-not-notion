//! B44. The portable INN.local executable can only open the neighboring test sites.
//! The regular editor does not look for a manifest in the current working directory.
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::{Store, Workspace};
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

pub fn require_regular_app() -> Result<()> {
    ensure!(
        manifest_path()?.is_none(),
        "로컬 테스트에서는 등록한 테스트 폴더만 열 수 있습니다."
    );
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub id: String,
    pub name: String,
    pub port: u16,
    root: String,
    config: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub sites: Vec<Site>,
    #[serde(skip)]
    base: PathBuf,
}

impl Manifest {
    pub fn load(file: &Path) -> Result<Self> {
        let text = fs::read_to_string(file)
            .with_context(|| format!("로컬 테스트 설정을 읽지 못했습니다. {}", file.display()))?;
        let mut manifest: Self = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .context("INN.local.json 형식을 확인하세요.")?;
        manifest.base = file
            .parent()
            .context("테스트 실행 폴더가 없습니다.")?
            .canonicalize()?;
        ensure!(!manifest.sites.is_empty(), "등록된 테스트 서버가 없습니다.");
        let (mut ids, mut ports, mut roots) = (HashSet::new(), HashSet::new(), HashSet::new());
        for site in &manifest.sites {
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

    pub fn open(&self, id: &str) -> Result<(Workspace, String)> {
        let site = self
            .sites
            .iter()
            .find(|site| site.id == id)
            .context("등록된 테스트 서버를 찾지 못했습니다.")?;
        let root = self.base.join(&site.root);
        let canonical = root
            .canonicalize()
            .with_context(|| format!("테스트 폴더를 확인하세요. {}", site.root))?;
        ensure!(
            canonical.parent() == Some(self.base.as_path()) && canonical == root,
            "로컬 테스트 폴더에 있는 실제 사이트를 지정하세요."
        );
        let mut workspace = Workspace::discover(Store::local(&canonical)?, Some(&site.config))?;
        workspace.info.server_id = Some(site.id.clone());
        Ok((workspace, site.root.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use im_not_notion::workspace::WorkspaceProfile;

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
        let manifest = Manifest::load(&file)?;
        let (hugo, _) = manifest.open("a")?;
        let (innk, _) = manifest.open("b")?;
        assert_eq!(hugo.info.profile, WorkspaceProfile::Hugo);
        assert_eq!(innk.info.profile, WorkspaceProfile::Innk);
        assert!(!hugo.info.hugo_tools && !innk.info.hugo_tools);
        assert_ne!(hugo.info.id, innk.info.id);
        assert!(manifest.open("unknown").is_err());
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
        assert!(Manifest::load(&file)?.open("a").is_err());
        Ok(())
    }
}
