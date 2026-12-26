//! B57. Per-site installations on the editor PC. Never run code from a blog checkout.
use super::{
    check_folder, compute_local_hash, discover_local_plugins, exchange, replace_folder,
    PluginManifest, PluginResult, PluginSite,
};
use crate::services::python::python;
use crate::types::config::cms_config::SiteEngine;
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

// A portable archive may include a catalog. It is only a source for explicit installs.
pub(crate) fn source_path(saved: String) -> Result<String> {
    if saved.is_empty() {
        if let Some(path) = crate::local_preview::manifest_path()? {
            let catalog = path.with_file_name("plugins");
            if catalog.is_dir() {
                return Ok(catalog.to_string_lossy().into_owned());
            }
        }
    }
    Ok(saved)
}

// B183. A remote manifest alone never permits local code execution. Require a
// matching folder on the PC, a user-selected manual action and an opt-in on both ends.
pub(super) fn prepare(
    site: &PluginSite,
    remote: &PluginManifest,
    mut input: Value,
) -> Result<PluginResult> {
    use crate::services::config_service::get_app_config;
    use crate::types::{config::ClientConfig, plugin::Trigger};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    let config = get_app_config()?;
    let ssh = config
        .get_active_ssh_config()
        .context("SSH 연결을 확인하세요.")?;
    let source = source_path(config.plugin_local_path)?;
    ensure!(!source.is_empty(), "PC의 플러그인 원본 폴더를 선택하세요.");
    let folder = Path::new(&source).join(&remote.name);
    let manifest = check_folder(site, &remote.name, &folder)?;
    let action = input["action_id"]
        .as_str()
        .context("수동 작업을 선택하세요.")?;
    ensure!(manifest.local_manual && manifest.triggers.iter().any(|trigger|
        matches!(trigger, Trigger::Manual {id: Some(id), prepare_on_pc: true, ..} if id == action)),
        "이 PC의 원본이 해당 수집 작업을 지원하지 않습니다.");
    let fingerprint = compute_local_hash(&folder)?;
    ensure!(
        super::discover_server_plugins(site, true)?
            .iter()
            .any(|(item, enabled, hash)| *enabled
                && item.name == manifest.name
                && *hash == fingerprint),
        "PC와 서버 플러그인이 다릅니다. 원본 폴더를 읽고 설치본을 확인하세요."
    );
    let id = format!(
        "pc-{:x}",
        Sha256::digest(serde_json::to_vec(&(
            &config.active_server,
            ssh.host,
            ssh.port,
            ssh.username,
            &site.context.site_id,
        ))?)
    );
    let data = LocalPlugins::new(
        &ClientConfig::get_config_path()?,
        &folder.canonicalize()?,
        site.context.engine,
        &id,
    )?;
    input["phase"] = json!("prepare");
    input["context"] = json!({"engine":site.context.engine,"site_id":id});
    data.run_at(&folder, &manifest, input)
}

pub(super) struct LocalPlugins {
    folder: PathBuf,
}

impl LocalPlugins {
    pub fn new(client: &Path, site: &Path, engine: SiteEngine, id: &str) -> Result<Self> {
        let base = client
            .parent()
            .context("INN 설정 폴더를 확인하세요.")?
            .canonicalize()?;
        let engine = match engine {
            SiteEngine::Hugo => "hugo",
            SiteEngine::Innk => "innk",
        };
        let storage = base.join("INN.plugins");
        let folder = storage.join(format!("{engine}-{id}"));
        ensure!(
            !storage.starts_with(site) && !site.starts_with(&storage),
            "플러그인 설치 폴더와 블로그 폴더를 분리하세요."
        );
        for path in [
            &storage,
            &folder,
            &folder.join("installed"),
            &folder.join("data"),
        ] {
            if path.try_exists()? {
                ensure!(
                    path.is_dir() && path.canonicalize()? == *path,
                    "플러그인 저장 폴더를 확인하세요."
                );
            }
        }
        Ok(Self { folder })
    }

    pub fn installs(&self) -> PathBuf {
        self.folder.join("installed")
    }

    fn data(&self) -> PathBuf {
        self.folder.join("data")
    }

    pub fn list(
        &self,
        site: &PluginSite,
        compare: bool,
    ) -> Result<Vec<(PluginManifest, bool, String)>> {
        let dir = self.installs();
        let mut entries = Vec::new();
        for manifest in
            discover_local_plugins(site, dir.to_str().context("설치 폴더를 확인하세요.")?)?
        {
            let path = dir.join(&manifest.name);
            let enabled = !path.join(".disabled").try_exists()?;
            let hash = if compare {
                compute_local_hash(&path).unwrap_or_default()
            } else {
                String::new()
            };
            entries.push((manifest, enabled, hash));
        }
        Ok(entries)
    }

    pub fn installed(
        &self,
        site: &PluginSite,
        name: &str,
        enabled: bool,
    ) -> Result<PluginManifest> {
        let path = self.installs().join(name);
        ensure!(
            !enabled || !path.join(".disabled").try_exists()?,
            "비활성화된 플러그인입니다."
        );
        ensure!(path.canonicalize()? == path, "설치된 폴더를 확인하세요.");
        check_folder(site, name, &path)
    }

    pub fn install(&self, site: &PluginSite, name: &str, data: &[u8]) -> Result<()> {
        let dir = self.installs();
        fs::create_dir_all(&dir)?;
        if dir.join(name).try_exists()? {
            self.installed(site, name, false)?;
        }
        replace_folder(site, name, &dir, data)
    }

    pub fn enable(&self, name: &str, enabled: bool) -> Result<()> {
        let path = self.installs().join(name).join(".disabled");
        if enabled {
            if path.try_exists()? {
                fs::remove_file(path)?;
            }
        } else if !path.try_exists()? {
            fs::File::create_new(path)?;
        }
        Ok(())
    }

    pub fn uninstall(&self, name: &str) -> Result<()> {
        // Backups are deliberately stored separately and survive removal.
        fs::remove_dir_all(self.installs().join(name))?;
        Ok(())
    }

    pub fn run(&self, manifest: &PluginManifest, input: Value) -> Result<PluginResult> {
        ensure!(
            input["trigger"] == "manual",
            "로컬에서는 직접 실행만 가능합니다."
        );
        self.run_at(&self.installs().join(&manifest.name), manifest, input)
    }

    // B183. Execute only the PC source explicitly selected for this site.
    fn run_at(&self, dir: &Path, manifest: &PluginManifest, input: Value) -> Result<PluginResult> {
        let data = self.data().join(&manifest.name);
        fs::create_dir_all(&data)?;
        ensure!(
            data.canonicalize()? == data,
            "플러그인 데이터 폴더를 확인하세요."
        );
        let lock = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(data.join(".lock"))?;
        lock.try_lock().context("이미 실행 중인 작업입니다.")?;
        let mut command = Command::new(python()?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        if let Some(bin) = self.folder.parent().and_then(Path::parent) {
            command.env("INN_PLUGIN_BIN", bin.join("bin"));
        }
        let mut child = command
            .current_dir(dir)
            .env("INN_PLUGIN_DATA", &data)
            .args(["-E", "-B", "-u", "-X", "utf8"])
            .arg(format!("./{}", manifest.entry))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("플러그인을 시작하지 못했습니다. Python 3 설치와 경로를 확인하세요.")?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let name = manifest.name.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(exchange(&name, input, stdin, stdout));
        });
        let response = rx.recv_timeout(Duration::from_secs(600));
        if !matches!(&response, Ok(Ok(_))) {
            let _ = child.kill();
        }
        // A result is the final line. Do not hold the workspace lock for a hung process.
        for _ in 0..100 {
            if let Some(status) = child.try_wait()? {
                let result = response.context("플러그인 실행 시간이 초과되었습니다.")??;
                ensure!(
                    status.success() || !result.success,
                    "플러그인 종료 상태를 확인하세요. {status}"
                );
                return Ok(result);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        child.wait()?;
        bail!("플러그인이 정상 종료되지 않았습니다.")
    }

    fn copy_result(&self, source: &Path, dest: &Path) -> Result<()> {
        let file = source.canonicalize()?;
        let relative = file
            .strip_prefix(self.data())
            .context("현재 사이트의 결과 파일을 선택하세요.")?;
        ensure!(
            relative.components().count() == 2
                && file.is_file()
                && source.file_name() == file.file_name()
                && file.file_name() == dest.file_name()
                && !file
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with('.'),
            "다운로드 파일을 확인하세요."
        );
        let mut output =
            tempfile::NamedTempFile::new_in(dest.parent().context("저장 폴더를 선택하세요.")?)?;
        io::copy(&mut fs::File::open(file)?, &mut output)?;
        output
            .persist_noclobber(dest)
            .context("같은 이름의 파일이 있거나 저장할 수 없습니다.")?;
        Ok(())
    }
}

impl PluginSite {
    pub(crate) fn download(&self, items: Vec<(String, String)>) -> Vec<Result<(), String>> {
        match &self.local {
            Some(local) => items
                .into_iter()
                .map(|(from, to)| {
                    local
                        .copy_result(Path::new(&from), Path::new(&to))
                        .map_err(|e| e.to_string())
                })
                .collect(),
            None => crate::services::file_service::download_remote_batch(items),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::plugin_service::{
        after_event, disable_plugin, enable_plugin, execute_plugin, install_plugin, installed,
        list_all_plugins, pull_plugin, uninstall_plugin, CronScheduler, HookEvent, Trigger,
    };
    use im_not_notion::workspace::{Store, Workspace, WorkspaceProfile};
    use serde_json::json;

    fn opened(root: &Path, client: &Path, name: &str) -> Result<(Workspace, PluginSite)> {
        fs::create_dir_all(root.join("notes"))?;
        let config = if name == "hugo.toml" {
            "contentDir='notes'\nstaticDir='web'\n"
        } else {
            "content_dir='notes'\n"
        };
        fs::write(root.join(name), config)?;
        let w = Workspace::discover(Store::local(root)?, Some(name))?;
        let site = PluginSite::from_local(&w, client)?;
        Ok((w, site))
    }

    #[test]
    fn b57_site_uses_the_open_root_and_only_explicit_manual_plugins() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let client = tmp.path().join("client.json");
        let root = tmp.path().join("내 블로그");
        let (w, hugo) = opened(&root, &client, "hugo.toml")?;
        let (_, again) = opened(&root, &client, "hugo.toml")?;
        let (_, innk) = opened(&root, &client, "preview.toml")?;
        let (_, another) = opened(&root, &client, "other.toml")?;
        assert_eq!(hugo.context.site_id, again.context.site_id);
        assert_ne!(hugo.context.site_id, innk.context.site_id);
        assert_ne!(innk.context.site_id, another.context.site_id);
        assert_eq!(hugo.context.image_path, "web");
        assert_eq!(hugo.context.content_dir, "notes");
        assert_eq!(hugo.context.config_path.as_deref(), Some("hugo.toml"));
        assert_eq!(Path::new(&hugo.context.base_path), root.canonicalize()?);
        assert!(PluginSite::from_local(&w, &root.join("client.json")).is_err());
        let plain = Workspace::open(Store::local(&root)?, WorkspaceProfile::Markdown, None)?;
        assert!(PluginSite::from_local(&plain, &client).is_err());
        assert!(!hugo.cron && !innk.cron);
        assert!(CronScheduler(&innk).list().is_err());
        assert!(!tmp.path().join("INN.plugins").exists());

        let folder = tmp.path().join("catalog");
        let src = folder.join("demo");
        fs::create_dir_all(&src)?;
        fs::write(src.join("main.py"), "# installed")?;
        let raw = json!({"name":"demo", "entry":"main.py", "description":"demo", "version":"1",
        "engines":["innk","hugo"], "triggers":[
            {"type":"manual","content":{"label":"Run","input":[
                {"name":"git","label":"Git","type":"boolean","engines":["hugo"]}]}},
            {"type":"hook","content":{"event":"AfterFileSave"}},
            {"type":"cron","content":{"id":"weekly","label":"Weekly","schedule":"0 1 * * 1"}}
        ]});
        let path = folder.to_str().unwrap();
        fs::write(src.join("plugin.json"), raw.to_string())?;
        assert!(list_all_plugins(&hugo, path, true)?.is_empty());
        assert!(install_plugin(&hugo, path, "demo").is_err());
        let mut spec = raw;
        spec["local_manual"] = json!(true);
        fs::write(src.join("plugin.json"), spec.to_string())?;
        install_plugin(&innk, path, "demo")?;
        let items = list_all_plugins(&innk, path, true)?;
        assert!(items[0].synced && items[0].enabled && items[0].installed);
        assert!(
            matches!(items[0].manifest.triggers.as_slice(), [Trigger::Manual { input, .. }, Trigger::Cron { .. }] if input.is_empty())
        );
        assert!(CronScheduler(&innk).toggle("demo", "weekly", true).is_err());
        assert!(!list_all_plugins(&hugo, path, true)?[0].installed);
        assert!(!after_event(&w, HookEvent::AfterFileSave, json!({})));
        install_plugin(&hugo, path, "demo")?;
        disable_plugin(&hugo, "demo")?;
        fs::write(src.join("main.py"), "# updated")?;
        assert!(!list_all_plugins(&hugo, path, true)?[0].synced);
        install_plugin(&hugo, path, "demo")?;
        assert!(execute_plugin(&hugo, "demo", "{}").is_err());
        assert!(installed(&innk, "demo", true).is_ok());
        enable_plugin(&hugo, "demo")?;
        pull_plugin(&innk, path, "demo")?;
        assert_eq!(fs::read_to_string(src.join("main.py"))?, "# installed");
        uninstall_plugin(&innk, "demo")?;
        assert!(installed(&innk, "demo", true).is_err());
        assert!(installed(&hugo, "demo", true).is_ok());
        assert!(!root.join("INN.plugins").exists());
        Ok(())
    }

    #[test]
    fn b57_download_keeps_site_boundaries_and_existing_copies() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let client = tmp.path().join("client.json");
        let (_, first) = opened(&tmp.path().join("one"), &client, "hugo.toml")?;
        let (_, second) = opened(&tmp.path().join("two"), &client, "hugo.toml")?;
        let local = first.local.as_ref().unwrap();
        let source = local.data().join("example/report.txt");
        let copy = tmp.path().join("report.txt");
        fs::create_dir_all(source.parent().unwrap())?;
        fs::write(&source, "one")?;
        assert!(second.local.unwrap().copy_result(&source, &copy).is_err());
        assert!(local.copy_result(&source, &client).is_err());
        local.copy_result(&source, &copy)?;
        fs::write(&source, "two")?;
        assert!(local.copy_result(&source, &copy).is_err());
        assert_eq!(fs::read_to_string(copy)?, "one");
        Ok(())
    }
}
