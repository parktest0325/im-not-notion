//! B70. Resolve the server from the locked workspace, never from a UI-supplied command.
use super::{config_service::get_app_config, ssh_service};
use crate::types::config::cms_config::SiteEngine;
use anyhow::{bail, ensure, Context, Result};
use im_not_notion::workspace::{Workspace, WorkspaceProfile};
use serde_json::json;
use std::path::PathBuf;

pub fn validate_unit(unit: &str) -> Result<()> {
    ensure!(
        unit.is_empty()
            || (unit.len() <= 199
                && unit.ends_with(".service")
                && unit
                    .bytes()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_')
                && unit
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_@.-".contains(&c))),
        "사용자 서비스 이름은 예를 들어 blog.service 형식으로 입력하세요."
    );
    Ok(())
}

fn engine(workspace: &Workspace) -> Result<&'static str> {
    Ok(match workspace.info.profile {
        WorkspaceProfile::Innk => "innk",
        WorkspaceProfile::Hugo => "hugo",
        WorkspaceProfile::Markdown => bail!("Markdown 폴더에는 서버가 없습니다."),
    })
}

// Only the matching portable preview next to this executable owns a launcher.
// Never run a script found in an arbitrary user-selected folder.
pub fn launcher(workspace: &Workspace) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let key = engine(workspace).ok()?;
    let base = std::env::current_exe().ok()?.parent()?.to_owned();
    let root = workspace.local_root()?.canonicalize().ok()?;
    let expected = base.join(key);
    let config = if key == "innk" {
        "config.toml"
    } else {
        "hugo.toml"
    };
    let script = base.join("servers.ps1");
    if root != expected.canonicalize().ok()?
        || workspace.info.config_file.as_deref() != Some(config)
        || !base.join("INN.local.json").is_file()
        || !base.join("bin").join(format!("{key}.exe")).is_file()
        || !script.is_file()
        || !std::fs::read_to_string(&script).ok()?.contains("# B70.")
    {
        return None;
    }
    Some(script)
}

pub fn control(workspace: &Workspace, restart: bool) -> Result<String> {
    let key = engine(workspace)?;
    if !workspace.info.remote {
        let script = launcher(workspace).context("INN 미리보기 실행기를 확인하세요.")?;
        let mut cmd = std::process::Command::new("powershell.exe");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let action = if restart { "Restart" } else { "Check" };
        let status = cmd
            .args(["-NoProfile", "-NonInteractive", "-File"])
            .arg(&script)
            .args(["-Action", action, "-Target", key])
            .current_dir(script.parent().unwrap())
            // Preview processes can outlive PowerShell. Do not wait on inherited pipes.
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?;
        ensure!(status.success(), "{key} 미리보기 실행 실패. 설정과 run/{key}.check.err, run/{key}.err 파일을 확인하세요.");
        return Ok(format!("running {key}"));
    }

    let config = get_app_config()?;
    ensure!(
        workspace.info.server_id.as_ref() == Some(&config.active_server),
        "서버 연결이 변경되었습니다."
    );
    let cms = config.cms_config;
    let (root, binary) = match (cms.engine, workspace.info.profile) {
        (SiteEngine::Hugo, WorkspaceProfile::Hugo) => {
            (cms.hugo_config.base_path, cms.hugo_config.hugo_cmd_path)
        }
        (SiteEngine::Innk, WorkspaceProfile::Innk) => (cms.innk_config.base_path, String::new()),
        _ => bail!("서버 종류가 바뀌었습니다. 다시 연결하세요."),
    };
    validate_unit(&cms.restart_service)?;
    let payload = json!({
        "root": root.trim(), "engine": key, "unit": cms.restart_service, "binary": binary.trim(),
        "config": workspace.info.config_file.as_deref().unwrap_or("config.toml"),
        "operation": if restart { "restart" } else { "status" }
    });
    let response = ssh_service::run_python(include_str!("server_control.py"), &payload, 60_000)?;
    ensure!(
        response.trim().starts_with("running "),
        "서버의 시작 응답을 확인하지 못했습니다."
    );
    Ok(response)
}

#[cfg(test)]
mod tests {
    #[test]
    fn b70_restart_is_scoped_to_a_single_service_name() {
        for unit in ["", "innk.service", "hugo@personal.service"] {
            assert!(super::validate_unit(unit).is_ok());
        }
        for unit in [
            "*.service",
            "/a.service",
            "--other.service",
            "a.service b.service",
            "x;abc.service",
            "a.timer",
        ] {
            assert!(super::validate_unit(unit).is_err());
        }
    }
}
