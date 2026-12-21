//! B74, B93. Resolve all site paths and execute a fixed helper on the workspace host.
use super::{config_service::get_app_config, python::python, ssh_service};
use crate::types::config::cms_config::SiteEngine;
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::Workspace;
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn local_query(script: &'static str, payload: &Value) -> Result<String> {
    let mut command = Command::new(python()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .args(["-I", "-X", "utf8", "-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("이 기능을 사용하려면 Python 3이 필요합니다.")?;
    let input = child
        .stdin
        .take()
        .context("요청을 전달하지 못했습니다.")?
        .write_all(&serde_json::to_vec(payload)?);
    let result = child.wait_with_output()?;
    input?;
    ensure!(result.status.success(), "로컬 사이트와 설정을 확인하세요.");
    Ok(String::from_utf8(result.stdout)?)
}

pub(super) fn query(
    workspace: &Workspace,
    script: &'static str,
    mut payload: Value,
) -> Result<String> {
    let root = if workspace.info.remote {
        let config = get_app_config()?;
        ensure!(
            workspace.info.server_id.as_ref() == Some(&config.active_server)
                && config.cms_config.engine == SiteEngine::Innk,
            "서버 연결이 변경되었습니다."
        );
        let base = config.cms_config.innk_config.base_path;
        ensure!(
            base.starts_with('/') && !base.trim_matches('/').is_empty(),
            "사이트 폴더를 확인하세요."
        );
        base
    } else {
        workspace
            .local_root()
            .and_then(|p| p.to_str())
            .context("사이트 경로를 확인하세요.")?
            .to_owned()
    };
    payload["root"] = Value::String(root);
    if workspace.info.remote {
        ssh_service::run_python_input(script, &payload, 25_000)
    } else {
        local_query(script, &payload)
    }
}
