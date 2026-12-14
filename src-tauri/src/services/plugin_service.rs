use crate::services::ssh_service::{
    execute_ssh_command_checked, get_channel_session, get_server_home_path, get_sftp_session,
};
use crate::utils::shell::quote;
use anyhow::{anyhow, bail, ensure, Context, Result};
use im_not_notion::workspace::Workspace;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{prelude::*, BufReader};
use std::path::Path;
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;
use tauri::Emitter;
mod local;
mod scheduler;
mod site;
use crate::services::file_service::{mkdir_recursive, rmrf_file};
use crate::types::plugin::*;
pub(crate) use local::source_path;
pub use scheduler::{cron_available, CronScheduler};
use site::parse_manifest;
pub(crate) use site::PluginSite;

fn resolve_plugin_dir(site: &PluginSite) -> Result<String> {
    let home = get_server_home_path()?;
    ensure!(
        home.starts_with('/') && !home.contains(['\n', '\r']),
        "플러그인 홈을 확인하세요."
    );
    Ok(format!(
        "{}/{}",
        home.trim_end_matches('/'),
        site.directory()
    ))
}

// B55. Only the installed manifest may authorize an action.
fn installed(site: &PluginSite, name: &str, enabled: bool) -> Result<PluginManifest> {
    validate_plugin_name(name)?;
    if let Some(local) = &site.local {
        return local.installed(site, name, enabled);
    }
    let dir = format!("\"$HOME/{}/{}\"", site.directory(), name);
    let guard = if enabled {
        format!("test ! -e {dir}/.disabled && ")
    } else {
        String::new()
    };
    let mut channel = get_channel_session()?;
    let raw = execute_ssh_command_checked(&mut channel, &format!("{guard}cat {dir}/plugin.json"))
        .context("설치된 플러그인의 활성 상태와 설정을 확인하세요.")?;
    let manifest = parse_manifest(name, &raw)?;
    site.require(&manifest)?;
    Ok(manifest)
}

/// 플러그인 이름 검증: 셸 명령/로컬·원격 경로에 그대로 삽입되므로
/// 알파벳/숫자로 시작하는 [A-Za-z0-9_-]만 허용 (`..`, 따옴표, 공백 차단)
fn validate_plugin_name(name: &str) -> Result<()> {
    let mut chars = name.chars();
    let valid = name.len() <= 128
        && matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        bail!("Invalid plugin name: {:?}", name);
    }
    Ok(())
}

/// entry 검증: 상대경로 파일명만 허용 (`..`·절대경로·셸 특수문자 차단)
fn validate_plugin_entry(entry: &str) -> Result<()> {
    let valid = !entry.is_empty()
        && !entry.starts_with('/')
        && entry.split('/').all(|c| {
            !c.is_empty()
                && c != ".."
                && c != "."
                && c.chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_')
        });
    if !valid {
        bail!("Invalid plugin entry: {:?}", entry);
    }
    Ok(())
}

// B53. Hook lookup and shortcut discovery only need enabled manifests.
// Hashing every file in every plugin is useful only for a local sync comparison.
fn plugin_listing(dir: &str, compare: bool) -> String {
    let digest = if compare {
        "hash=$(cd \"$dir\" && find . -type f ! -path '*/.*' ! -path '*/__pycache__/*' | while IFS= read -r f; do printf '%s  %s\\n' \"$(tr -d '\\r' < \"$f\" | sha256sum | head -c 64)\" \"$f\"; done | sort | sha256sum | awk '{print $1}')"
    } else {
        "hash=''"
    };
    format!(
        "for d in \"$HOME/{0}\"/*/plugin.json; do \
            [ -f \"$d\" ] || continue; \
            dir=$(dirname \"$d\"); \
            name=$(basename \"$dir\"); \
            disabled=\"false\"; \
            [ -f \"$dir/.disabled\" ] && disabled=\"true\"; \
            {digest}; \
            echo \"---ENTRY---\"; \
            echo \"$name\"; \
            echo \"$disabled\"; \
            echo \"$hash\"; \
            cat \"$d\"; \
        done",
        dir
    )
}

fn discover_server_plugins(
    site: &PluginSite,
    compare: bool,
) -> Result<Vec<(PluginManifest, bool, String)>> {
    list_remote(site, compare, get_channel_session()?)
}

// B68. Shortcut discovery must use the settings session, even while another blog is open.
pub fn settings_plugins() -> Result<Vec<PluginInfo>> {
    let (session, cms) = super::config_service::preview::connection()?;
    let site = PluginSite::from_settings(cms)?;
    Ok(list_remote(&site, false, session.channel_session()?)?
        .into_iter()
        .map(|(mut manifest, enabled, _)| {
            site.visible_fields(&mut manifest);
            PluginInfo {
                manifest,
                enabled,
                local: false,
                installed: true,
                synced: true,
            }
        })
        .collect())
}

fn list_remote(
    site: &PluginSite,
    compare: bool,
    mut channel: ssh2::Channel,
) -> Result<Vec<(PluginManifest, bool, String)>> {
    let cmd = plugin_listing(&site.directory(), compare);
    let output = execute_ssh_command_checked(&mut channel, &cmd)?;

    let mut plugins = Vec::new();
    for chunk in output.split("---ENTRY---") {
        let trimmed = chunk.trim();
        if trimmed.is_empty() {
            continue;
        }

        let mut lines = trimmed.splitn(4, '\n');
        let name = lines.next().unwrap_or("").trim();
        let disabled_str = lines.next().unwrap_or("false").trim();
        let hash_str = lines.next().unwrap_or("").trim().to_string();
        let json_str = lines.next().unwrap_or("").trim();

        if json_str.is_empty() {
            continue;
        }
        if let Ok(manifest) = parse_manifest(name, json_str) {
            if !site.supports(&manifest) {
                continue;
            }
            let enabled = disabled_str != "true";
            plugins.push((manifest, enabled, hash_str));
        }
    }
    Ok(plugins)
}

/// 로컬 플러그인 디렉토리에서 manifest 목록 읽기
fn discover_local_plugins(site: &PluginSite, local_path: &str) -> Result<Vec<PluginManifest>> {
    if local_path.is_empty() {
        return Ok(Vec::new());
    }
    let local = Path::new(local_path);
    if !local.is_dir() {
        return Ok(Vec::new());
    }

    let mut plugins = Vec::new();
    for entry in std::fs::read_dir(local)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }

        let json_path = entry.path().join("plugin.json");
        if !json_path.exists() {
            continue;
        }

        if let Ok(data) = std::fs::read_to_string(&json_path) {
            if let Ok(manifest) = parse_manifest(&name, &data) {
                if site.supports(&manifest) {
                    plugins.push(manifest);
                }
            }
        }
    }
    Ok(plugins)
}

/// 로컬 플러그인 디렉토리의 해시 계산 (pure Rust, \r 정규화)
/// 서버 해시와 동일한 로직: 각 파일의 sha256(\r 제거) + 상대경로 → 정렬 → 전체 sha256
fn compute_local_hash(plugin_dir: &Path) -> String {
    let mut entries: Vec<(String, String)> = Vec::new(); // (hash, relative_path)

    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, String)>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "__pycache__" {
                continue;
            } // skip hidden
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                walk(&path, base, out);
            } else if path.is_file() {
                let Ok(raw) = std::fs::read(&path) else {
                    continue;
                };
                // Strip \r to normalize CRLF→LF (matches server tr -d '\r')
                let normalized: Vec<u8> = raw.into_iter().filter(|&b| b != b'\r').collect();
                let hash = format!("{:x}", Sha256::digest(&normalized));
                // Relative path with forward slashes (matches server `find .`)
                let rel = path
                    .strip_prefix(base)
                    .map(|p| format!("./{}", p.to_string_lossy().replace('\\', "/")))
                    .unwrap_or_default();
                out.push((hash, rel));
            }
        }
    }

    walk(plugin_dir, plugin_dir, &mut entries);
    if entries.is_empty() {
        return String::new();
    }

    // Format like sha256sum output: "hash  filename\n", sort, then hash the whole thing
    let mut lines: Vec<String> = entries
        .into_iter()
        .map(|(h, p)| format!("{}  {}", h, p))
        .collect();
    lines.sort();
    let combined = lines.join("\n") + "\n";
    format!("{:x}", Sha256::digest(combined.as_bytes()))
}

/// 로컬 + 서버 플러그인 병합 리스트
pub fn list_all_plugins(
    site: &PluginSite,
    local_path: &str,
    compare: bool,
) -> Result<Vec<PluginInfo>> {
    let compare = compare && !local_path.is_empty();
    let server_plugins = match &site.local {
        Some(local) => local.list(site, compare)?,
        None => discover_server_plugins(site, compare)?,
    };
    let local_plugins = discover_local_plugins(site, local_path)?;

    // 서버 플러그인을 name → (manifest, enabled, hash) 맵으로
    let mut server_map: HashMap<String, (PluginManifest, bool, String)> = HashMap::new();
    for (manifest, enabled, hash) in server_plugins {
        server_map.insert(manifest.name.clone(), (manifest, enabled, hash));
    }

    let mut result: Vec<PluginInfo> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let has_local_path = !local_path.is_empty();

    // 로컬 플러그인 우선 순회
    for local_manifest in &local_plugins {
        seen.insert(local_manifest.name.clone());
        if let Some((remote, enabled, server_hash)) = server_map.get(&local_manifest.name) {
            let local_hash = if compare {
                compute_local_hash(&Path::new(local_path).join(&local_manifest.name))
            } else {
                String::new()
            };
            let synced =
                !local_hash.is_empty() && !server_hash.is_empty() && local_hash == *server_hash;
            result.push(PluginInfo {
                manifest: remote.clone(),
                local: true,
                installed: true,
                enabled: *enabled,
                synced,
            });
        } else {
            result.push(PluginInfo {
                manifest: local_manifest.clone(),
                local: true,
                installed: false,
                enabled: false,
                synced: false,
            });
        }
    }

    // 서버에만 있는 플러그인
    for (name, (manifest, enabled, _)) in &server_map {
        if !seen.contains(name) {
            result.push(PluginInfo {
                manifest: manifest.clone(),
                local: false,
                installed: true,
                enabled: *enabled,
                synced: !has_local_path, // localPath 미설정이면 비교 불가 → true 취급
            });
        }
    }

    for item in &mut result {
        site.visible_fields(&mut item.manifest);
    }
    Ok(result)
}

// ============================================================
// Install / Uninstall
// ============================================================

// B55. Fully validate a replacement before moving aside the installed copy.
fn check_folder(site: &PluginSite, name: &str, dir: &Path) -> Result<PluginManifest> {
    ensure!(
        dir.symlink_metadata()?.is_dir(),
        "플러그인 폴더를 확인하세요."
    );
    let manifest = parse_manifest(name, &std::fs::read_to_string(dir.join("plugin.json"))?)?;
    site.require(&manifest)?;
    let entry = dir.join(&manifest.entry);
    ensure!(
        entry.symlink_metadata()?.is_file()
            && entry.canonicalize()?.starts_with(dir.canonicalize()?),
        "플러그인 실행 파일을 확인하세요."
    );
    Ok(manifest)
}

fn exists(sftp: &ssh2::Sftp, path: &str) -> Result<bool> {
    match sftp.lstat(Path::new(path)) {
        Ok(meta) => {
            ensure!(
                meta.is_dir() || meta.is_file(),
                "플러그인 경로를 확인하세요."
            );
            Ok(true)
        }
        Err(e) if e.code() == ssh2::ErrorCode::SFTP(2) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub fn install_plugin(site: &PluginSite, local_path: &str, plugin_name: &str) -> Result<()> {
    validate_plugin_name(plugin_name)?;
    ensure!(!local_path.is_empty(), "플러그인 폴더를 지정하세요.");
    let local = Path::new(local_path).join(plugin_name);
    let manifest = check_folder(site, plugin_name, &local)?;
    let tar_data = create_tar_gz(&local)?;
    if let Some(target) = &site.local {
        return target.install(site, plugin_name, &tar_data);
    }
    let mut sftp = get_sftp_session()?;
    let root = resolve_plugin_dir(site)?;
    let dest = format!("{root}/{plugin_name}");
    let temp = format!("{root}/.stage-{}", uuid::Uuid::new_v4());
    let stage = format!("{temp}/new");
    let old = format!("{temp}/previous");
    let archive = format!("{temp}/install.tar.gz");
    mkdir_recursive(&sftp, Path::new(&root))?;
    sftp.mkdir(Path::new(&temp), 0o700)?;
    let result = (|| -> Result<()> {
        let replacing = exists(&sftp, &dest)?;
        if replacing {
            let previous = installed(site, plugin_name, false)?;
            CronScheduler(site).check_replacement(&previous, &manifest)?;
        }
        sftp.create(Path::new(&archive))?.write_all(&tar_data)?;
        sftp.mkdir(Path::new(&stage), 0o700)?;
        let mut channel = get_channel_session()?;
        execute_ssh_command_checked(&mut channel, &format!(
            "tar -xzf {} -C {} && find {} -type f \\( -name '*.py' -o -name '*.sh' -o -name '*.json' \\) -exec sed -i 's/\\r$//' {{}} + && chmod +x {}",
            quote(&archive),quote(&stage),quote(&stage),quote(&format!("{stage}/{}",manifest.entry))
        ))?;
        if replacing {
            // Keep the remote .disabled marker and private settings on that host.
            let mut copy = get_channel_session()?;
            let script = include_str!("plugin_service/preserve.sh").replace("\r\n", "\n");
            execute_ssh_command_checked(
                &mut copy,
                &format!(
                    "sh -c {} sh {} {}",
                    quote(&script),
                    quote(&dest),
                    quote(&stage)
                ),
            )
            .context("서버의 숨김 파일을 보존하지 못했습니다. 기존 설치를 유지합니다.")?;
            sftp.rename(
                Path::new(&dest),
                Path::new(&old),
                Some(ssh2::RenameFlags::empty()),
            )?;
        }
        if let Err(error) = sftp.rename(
            Path::new(&stage),
            Path::new(&dest),
            Some(ssh2::RenameFlags::empty()),
        ) {
            if replacing {
                sftp.rename(
                    Path::new(&old),
                    Path::new(&dest),
                    Some(ssh2::RenameFlags::empty()),
                )
                .with_context(|| format!("이전 플러그인은 {old}에 있습니다."))?;
            }
            return Err(error.into());
        }
        Ok(())
    })();
    // Never clean up a backup if the server rejected a rollback.
    if result.is_ok() || matches!(exists(&sftp, &old), Ok(false)) {
        rmrf_file(&mut sftp, Path::new(&temp))?;
    }
    result
}

/// 서버에서 플러그인 삭제
pub fn uninstall_plugin(site: &PluginSite, plugin_name: &str) -> Result<()> {
    let manifest = installed(site, plugin_name, false)?;
    if let Some(local) = &site.local {
        return local.uninstall(plugin_name);
    }
    CronScheduler(site).remove_all(&manifest)?;
    let mut sftp = get_sftp_session()?;
    let remote_dir = format!("{}/{}", resolve_plugin_dir(site)?, plugin_name);
    rmrf_file(&mut sftp, Path::new(&remote_dir))?;

    Ok(())
}

// ============================================================
// Enable / Disable
// ============================================================

/// 플러그인 활성화 (.disabled 마커 제거)
pub fn enable_plugin(site: &PluginSite, plugin_name: &str) -> Result<()> {
    let manifest = installed(site, plugin_name, false)?;
    if let Some(local) = &site.local {
        return local.enable(plugin_name, true);
    }
    let sftp = get_sftp_session()?;
    let marker = format!("{}/{}/.disabled", resolve_plugin_dir(site)?, plugin_name);
    if exists(&sftp, &marker)? {
        // Retry a previously failed cleanup before allowing a stale job to start again.
        CronScheduler(site).remove_all(&manifest)?;
    }
    // 파일이 있으면 삭제, 없으면 무시
    match sftp.unlink(Path::new(&marker)) {
        Ok(()) => {}
        Err(e) if e.code() == ssh2::ErrorCode::SFTP(2) => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

/// 플러그인 비활성화 (.disabled 마커 생성)
pub fn disable_plugin(site: &PluginSite, plugin_name: &str) -> Result<()> {
    let manifest = installed(site, plugin_name, false)?;
    if let Some(local) = &site.local {
        return local.enable(plugin_name, false);
    }
    let sftp = get_sftp_session()?;
    let marker = format!("{}/{}/.disabled", resolve_plugin_dir(site)?, plugin_name);
    let mut file = sftp.create(Path::new(&marker))?;
    file.write_all(b"")?;

    // cron도 함께 해제
    CronScheduler(site).remove_all(&manifest)?;
    Ok(())
}

// ============================================================
// 실행 (NDJSON 양방향 프로토콜)
// ============================================================
//
// Host → Plugin (stdin, NDJSON):
//   {"type":"input", "trigger":..., ...input_fields..., "context":{...}}
//   {"type":"prompt_response", "id":"p1", "value":...}
//
// Plugin → Host (stdout, NDJSON):
//   {"type":"progress", "phase":"...", "current":N, "total":M, "message":"..."}
//   {"type":"prompt", "id":"p1", "kind":"confirm|select|input", "title":"...", ...}
//   {"type":"result", "success":bool, "message":"...", "error":"...", "actions":[...]}

/// 펜딩 프롬프트 응답을 라우팅하는 전역 레지스트리.
fn pending_prompts() -> &'static Mutex<HashMap<String, mpsc::Sender<Value>>> {
    static PENDING: OnceLock<Mutex<HashMap<String, mpsc::Sender<Value>>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 프론트엔드에서 사용자 응답이 도착했을 때 호출. 진행 중인 execute_plugin이 깨어남.
pub fn respond_to_prompt(id: &str, value: Value) -> Result<()> {
    let tx = pending_prompts().lock().unwrap().remove(id);
    match tx {
        Some(tx) => tx
            .send(value)
            .map_err(|_| anyhow!("prompt receiver dropped")),
        None => bail!("no pending prompt with id {}", id),
    }
}

fn emit_to_frontend<S: serde::Serialize>(event: &str, payload: &S) {
    if let Some(app) = crate::app_handle() {
        let _ = app.emit(event, payload);
    }
}

fn handle_progress(plugin: &str, msg: &Value) {
    let progress = PluginProgress {
        plugin: plugin.to_string(),
        phase: msg.get("phase").and_then(|v| v.as_str()).map(String::from),
        current: msg.get("current").and_then(|v| v.as_f64()),
        total: msg.get("total").and_then(|v| v.as_f64()),
        message: msg
            .get("message")
            .and_then(|v| v.as_str())
            .map(String::from),
    };
    emit_to_frontend("plugin:progress", &progress);
}

fn parse_prompt(plugin: &str, msg: &Value) -> Result<PluginPrompt> {
    let id = msg
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("prompt missing id"))?
        .to_string();
    let kind_str = msg
        .get("kind")
        .and_then(|v| v.as_str())
        .unwrap_or("confirm");
    let kind = match kind_str {
        "confirm" => PromptKind::Confirm,
        "select" => PromptKind::Select,
        "input" => PromptKind::Input,
        other => bail!("unknown prompt kind: {}", other),
    };
    let items: Vec<PromptItem> = msg
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| {
                    let value = x.get("value").and_then(|v| v.as_str())?.to_string();
                    let label = x
                        .get("label")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&value)
                        .to_string();
                    let description = x
                        .get("description")
                        .and_then(|v| v.as_str())
                        .map(String::from);
                    Some(PromptItem {
                        value,
                        label,
                        description,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(PluginPrompt {
        plugin: plugin.to_string(),
        id,
        kind,
        title: msg
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        message: msg
            .get("message")
            .and_then(|v| v.as_str())
            .map(String::from),
        items,
        multiple: msg
            .get("multiple")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        default_value: msg
            .get("default")
            .and_then(|v| v.as_str())
            .map(String::from),
    })
}

fn handle_prompt(plugin: &str, msg: &Value, writer: &mut impl Write) -> Result<()> {
    let prompt = parse_prompt(plugin, msg)?;
    let id = prompt.id.clone();

    // 응답 수신용 채널 등록 후 이벤트 전송
    let (tx, rx) = mpsc::channel();
    pending_prompts().lock().unwrap().insert(id.clone(), tx);
    emit_to_frontend("plugin:prompt", &prompt);

    // 응답 대기 (10분 타임아웃)
    let response = match rx.recv_timeout(Duration::from_secs(600)) {
        Ok(v) => v,
        Err(_) => {
            pending_prompts().lock().unwrap().remove(&id);
            bail!("plugin '{}' prompt '{}' timed out", plugin, id);
        }
    };

    // 응답을 plugin stdin에 NDJSON 한 줄로 전송
    let line = serde_json::to_string(&json!({
        "type": "prompt_response",
        "id": id,
        "value": response,
    }))? + "\n";
    writer.write_all(line.as_bytes())?;
    writer.flush()?;
    Ok(())
}

/// NDJSON 세션 — initial_input 송신 → 메시지 루프 → result 반환
fn run_ndjson_session(
    site: &PluginSite,
    manifest: &PluginManifest,
    initial_input: Value,
) -> Result<PluginResult> {
    let plugin_name = &manifest.name;
    if let Some(local) = &site.local {
        return local.run(manifest, initial_input);
    }
    let dir = site.directory();
    let locks = format!(".inn_plugins/jobs.d/{}", site.context.site_id);
    let mut channel = get_channel_session()?;
    let program = if manifest.entry.ends_with(".py") {
        format!("python3 -B -u ./{}", manifest.entry)
    } else {
        format!("./{}", manifest.entry)
    };
    // Cron and UI actions share one OS lock. On a host without flock the workspace
    // lock still serializes INN, and cron registration is unavailable.
    let cmd = format!(
        "cd \"$HOME/{dir}/{plugin_name}\" && test ! -e .disabled || exit 1; \
        if command -v flock >/dev/null; then \
            mkdir -p \"$HOME/{locks}\" || exit 1; \
            exec 9>\"$HOME/{locks}/{plugin_name}.lock\"; \
            flock -n 9 || {{ echo '{{\"success\":false,\"error\":\"이미 실행 중인 작업입니다.\"}}'; exit 1; }}; \
        fi; exec {program}"
    );
    channel.exec(&cmd)?;
    exchange(plugin_name, initial_input, channel.clone(), channel)
}

// B57. SSH channels and the local interpreter speak exactly the same NDJSON protocol.
fn exchange(
    plugin_name: &str,
    initial_input: Value,
    mut writer: impl Write,
    stdout: impl Read,
) -> Result<PluginResult> {
    let manual = initial_input["trigger"] == "manual";
    // 첫 입력 송신 (NDJSON 한 줄)
    let input_line = serde_json::to_string(&initial_input)? + "\n";
    writer.write_all(input_line.as_bytes())?;
    writer.flush()?;

    // 메시지 루프
    let mut reader = BufReader::new(stdout);
    let mut buf = String::new();
    loop {
        buf.clear();
        let n = reader.read_line(&mut buf)?;
        if n == 0 {
            break;
        }
        let trimmed = buf.trim();
        if trimmed.is_empty() {
            continue;
        }

        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => continue, // stderr 노이즈/디버그 라인 무시
        };

        match msg.get("type").and_then(|v| v.as_str()) {
            Some("progress") => handle_progress(plugin_name, &msg),
            Some("prompt") if manual => handle_prompt(plugin_name, &msg, &mut writer)?,
            Some("prompt") => bail!("자동 작업에서는 입력을 요청할 수 없습니다."),
            Some("result") => {
                let mut clean = msg.clone();
                if let Value::Object(ref mut o) = clean {
                    o.remove("type");
                }
                return serde_json::from_value::<PluginResult>(clean)
                    .context("Failed to parse plugin result");
            }
            Some(other) => {
                eprintln!(
                    "plugin '{}' sent unknown message type '{}'",
                    plugin_name, other
                );
            }
            None => {
                // type 필드 누락: success/error 있으면 result로 관용 처리 (마이그레이션 보호망)
                if msg.get("success").is_some() {
                    return serde_json::from_value::<PluginResult>(msg)
                        .context("Failed to parse plugin result (legacy)");
                }
            }
        }
    }
    bail!("plugin '{}' exited without emitting result", plugin_name)
}

// B55. A webview may supply manual input fields, never a different trigger or context.
pub fn execute_plugin(site: &PluginSite, name: &str, input_json: &str) -> Result<PluginResult> {
    let manifest = installed(site, name, true)?;
    ensure!(
        manifest
            .triggers
            .iter()
            .any(|t| matches!(t, Trigger::Manual { .. })),
        "수동 실행을 지원하지 않습니다."
    );
    let mut input: Value = serde_json::from_str(input_json)?;
    ensure!(input.is_object(), "플러그인 입력을 확인하세요.");
    input["type"] = json!("input");
    input["trigger"] = json!("manual");
    input["context"] = json!(site.context);
    run_ndjson_session(site, &manifest, input)
}

// Called only after a successful mutation. A failed hook must not roll back a saved post.
// The return value indicates whether a plugin could have changed its contents.
pub fn after_event(workspace: &Workspace, event: HookEvent, data: Value) -> bool {
    if !workspace.info.remote || !workspace.info.capabilities.plugins {
        return false;
    }
    match run_hooks(workspace, event, data) {
        Ok(results) => {
            let ran = !results.is_empty();
            if ran {
                crate::emit_hook_actions(results);
            }
            ran
        }
        Err(error) => {
            eprintln!("Plugin hook lookup failed: {error}");
            false
        }
    }
}

fn run_hooks(workspace: &Workspace, event: HookEvent, data: Value) -> Result<Vec<PluginResult>> {
    let site = PluginSite::opened(workspace)?;
    let mut matched = Vec::new();
    for (manifest, enabled, _) in discover_server_plugins(&site, false)? {
        if !enabled {
            continue;
        }
        if let Some(priority) = manifest
            .triggers
            .iter()
            .filter_map(|trigger| match trigger {
                Trigger::Hook {
                    event: hook,
                    priority,
                } if hook == &event => Some(priority.unwrap_or(50)),
                _ => None,
            })
            .min()
        {
            matched.push((priority, manifest.name));
        }
    }
    matched.sort();
    let mut results = Vec::new();
    for (_, name) in matched {
        let execute = || -> Result<PluginResult> {
            let manifest = installed(&site, &name, true)?;
            ensure!(
                manifest
                    .triggers
                    .iter()
                    .any(|t| matches!(t, Trigger::Hook {event: hook, ..} if *hook == event)),
                "등록된 훅이 변경되었습니다."
            );
            let input = json!({"type":"input", "trigger":"hook", "event":event, "data":data, "context":site.context});
            run_ndjson_session(&site, &manifest, input)
        };
        // The edit is already committed. Report a failed hook separately and still run later hooks.
        let mut result = execute().unwrap_or_else(|error| PluginResult {
            success: false,
            message: None,
            error: Some(error.to_string()),
            actions: Vec::new(),
        });
        if !result.success && result.actions.is_empty() {
            let reason = result
                .error
                .as_deref()
                .or(result.message.as_deref())
                .unwrap_or("실행 실패");
            result.actions.push(PluginAction::Toast {
                message: format!("{name} 훅 실패 · {reason}"),
                toast_type: "warning".into(),
            });
        }
        results.push(result);
    }
    Ok(results)
}

// ============================================================
// Pull (서버 → 로컬)
// ============================================================

/// 서버에서 플러그인 전체를 로컬로 다운로드 (서버에서 tar → 단일 다운로드 → 로컬 해제)
pub fn pull_plugin(site: &PluginSite, local_path: &str, plugin_name: &str) -> Result<()> {
    installed(site, plugin_name, false)?;
    ensure!(!local_path.is_empty(), "플러그인 폴더를 지정하세요.");
    if let Some(local) = &site.local {
        let data = create_tar_gz(&local.installs().join(plugin_name))?;
        return replace_folder(site, plugin_name, Path::new(local_path), &data);
    }
    let sftp = get_sftp_session()?;
    let remote_base = resolve_plugin_dir(site)?;
    let remote_dir = format!("{}/{}", remote_base, plugin_name);
    let remote_tar = format!("{remote_base}/.pull-{}.tar.gz", uuid::Uuid::new_v4());
    let mut channel = get_channel_session()?;
    let mut data = Vec::new();
    let result = (|| -> Result<()> {
        execute_ssh_command_checked(
            &mut channel,
            &format!(
                "umask 077 && tar -czf {} -C {} --exclude='*/.*' --exclude='*/__pycache__' .",
                quote(&remote_tar),
                quote(&remote_dir)
            ),
        )?;
        sftp.open(Path::new(&remote_tar))?.read_to_end(&mut data)?;
        Ok(())
    })();
    let _ = sftp.unlink(Path::new(&remote_tar));
    result?;
    replace_folder(site, plugin_name, Path::new(local_path), &data)
}

// B57. Local installs and both pull paths share validation, sync and rollback.
fn replace_folder(site: &PluginSite, plugin_name: &str, parent: &Path, data: &[u8]) -> Result<()> {
    let temp = tempfile::tempdir_in(parent)?;
    let stage = temp.path().join("new");
    extract_tar_gz(data, &stage)?;
    check_folder(site, plugin_name, &stage)?;
    let old = temp.path().join("previous");
    let dest = parent.join(plugin_name);
    if dest.try_exists()? {
        ensure!(
            dest.symlink_metadata()?.is_dir(),
            "로컬 플러그인 폴더를 확인하세요."
        );
        preserve_local(&dest, &stage)
            .context("PC의 숨김 파일을 보존하지 못했습니다. 기존 폴더를 유지합니다.")?;
        std::fs::rename(&dest, &old)?;
    }
    if let Err(error) = std::fs::rename(&stage, &dest) {
        if old.exists() && std::fs::rename(&old, &dest).is_err() {
            let _ = temp.keep();
            bail!("이전 플러그인은 {}에 있습니다.", old.display());
        }
        return Err(error.into());
    }
    Ok(())
}

// ============================================================
// SFTP 업로드/다운로드 헬퍼
// ============================================================

// B55. Excluded data belongs to the specific checkout, e.g. nested .git folders.
// Copy before swapping to keep the original untouched if any file is locked.
fn hidden_path(path: &Path) -> bool {
    path.components().any(|part| {
        matches!(part,
            std::path::Component::Normal(name) if name.to_string_lossy().starts_with('.')
        )
    })
}

fn preserve_local(previous: &Path, stage: &Path) -> Result<()> {
    for item in walkdir::WalkDir::new(previous)
        .into_iter()
        .filter_entry(|entry| entry.file_name() != "__pycache__")
    {
        let entry = item?;
        let relative = entry.path().strip_prefix(previous)?;
        ensure!(
            !entry.path_is_symlink(),
            "연결된 파일을 덮어쓸 수 없습니다."
        );
        if !hidden_path(relative) {
            continue;
        }
        let dest = stage.join(relative);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&dest)?;
        } else {
            ensure!(entry.file_type().is_file(), "일반 파일을 확인하세요.");
            std::fs::create_dir_all(dest.parent().context("상위 폴더를 확인하세요.")?)?;
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

/// 로컬 디렉토리를 tar.gz 바이트로 압축
fn create_tar_gz(dir: &Path) -> Result<Vec<u8>> {
    let buf = Vec::new();
    let enc = flate2::write::GzEncoder::new(buf, flate2::Compression::fast());
    let mut tar = tar::Builder::new(enc);

    // 디렉토리 내부 파일만 추가 (.으로 시작하는 것 제외)
    for entry in walkdir::WalkDir::new(dir).into_iter().filter_entry(|e| {
        !e.file_name().to_string_lossy().starts_with('.') && e.file_name() != "__pycache__"
    }) {
        let entry = entry?;
        let rel_path = entry.path().strip_prefix(dir)?;
        if rel_path.as_os_str().is_empty() {
            continue;
        }
        if entry.file_type().is_file() {
            tar.append_path_with_name(entry.path(), rel_path)?;
        } else if entry.file_type().is_dir() {
            tar.append_dir(rel_path, entry.path())?;
        }
    }

    let enc = tar.into_inner()?;
    Ok(enc.finish()?)
}

/// tar.gz 바이트를 로컬 디렉토리에 해제
fn extract_tar_gz(data: &[u8], dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    let dec = flate2::read::GzDecoder::new(data);
    let mut archive = tar::Archive::new(dec);
    for entry in archive.entries()? {
        let mut file = entry?;
        let kind = file.header().entry_type();
        ensure!(
            kind.is_file() || kind.is_dir(),
            "링크나 특수 파일을 가져올 수 없습니다."
        );
        let path = file.path()?;
        if hidden_path(&path) || path.iter().any(|part| part == "__pycache__") {
            continue;
        }
        ensure!(file.unpack_in(dst)?, "잘못된 압축 파일 경로입니다.");
    }
    Ok(())
}

#[test]
fn b53_hook_listing_does_not_hash_plugin_contents() {
    assert!(!plugin_listing(".inn_plugins", false).contains("sha256sum"));
    assert!(plugin_listing(".inn_plugins", false).contains("plugin.json"));
    assert!(plugin_listing(".inn_plugins", true).contains("sha256sum"));
}

#[test]
fn b55_sync_preserves_excluded_files_only_on_their_own_host() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let original = temp.path().join("local");
    let stage = temp.path().join("stage");
    std::fs::create_dir_all(original.join("sub/.meta"))?;
    std::fs::write(original.join(".local"), "local")?;
    std::fs::write(original.join("sub/.meta/keep"), "keep")?;
    std::fs::write(original.join("main.py"), "managed")?;
    extract_tar_gz(&create_tar_gz(&original)?, &stage)?;
    assert!(!stage.join(".local").exists());
    assert!(!stage.join("sub/.meta").exists());
    std::fs::write(stage.join("main.py"), "new")?;
    preserve_local(&original, &stage)?;
    assert_eq!(std::fs::read_to_string(stage.join(".local"))?, "local");
    assert_eq!(
        std::fs::read_to_string(stage.join("sub/.meta/keep"))?,
        "keep"
    );
    assert_eq!(std::fs::read_to_string(stage.join("main.py"))?, "new");
    assert_eq!(
        std::fs::read_to_string(original.join("main.py"))?,
        "managed"
    );
    Ok(())
}
