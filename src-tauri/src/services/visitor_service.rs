//! B74. Use the same fixed SQLite report locally and on the current SSH session.
use super::{config_service::get_app_config, python::python, ssh_service};
use crate::types::{
    config::cms_config::SiteEngine,
    visits::{VisitQuery, VisitReport},
};
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::Workspace;
use serde_json::{json, Value};
use std::{
    io::Write,
    net::IpAddr,
    process::{Command, Stdio},
};

const REPORT: &str = include_str!("visitor_report.py");

fn local_query(payload: &Value) -> Result<String> {
    let mut command = Command::new(python()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command
        .args(["-I", "-X", "utf8", "-c", REPORT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("방문 통계를 읽으려면 Python 3이 필요합니다.")?;
    let input = child
        .stdin
        .take()
        .context("통계 요청을 전달하지 못했습니다.")?
        .write_all(&serde_json::to_vec(payload)?);
    let result = child.wait_with_output()?;
    input?;
    ensure!(
        result.status.success(),
        "통계 DB 경로와 SQLite 파일 상태를 확인하세요."
    );
    Ok(String::from_utf8(result.stdout)?)
}

pub fn report(workspace: &Workspace, mut query: VisitQuery) -> Result<VisitReport> {
    let settings = workspace.visit_settings()?;
    ensure!(
        matches!(query.days, 0 | 1 | 7 | 30),
        "조회 기간을 확인하세요."
    );
    if let Some(ip) = &mut query.ip {
        *ip = ip
            .parse::<IpAddr>()
            .context("IP 주소를 확인하세요.")?
            .to_canonical()
            .to_string();
    }
    for value in [&query.path, &query.country, &query.region, &query.city]
        .into_iter()
        .flatten()
    {
        ensure!(
            value.len() <= 8192 && !value.chars().any(char::is_control),
            "조회 조건을 확인하세요."
        );
    }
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
    let payload = json!({"root": root,"content": workspace.info.content_dir, "config": settings, "query": query});
    let raw = if workspace.info.remote {
        ssh_service::run_python_input(REPORT, &payload, 25_000)
            .context("서버의 Python 3, sqlite3와 통계 DB를 확인하세요.")?
    } else {
        local_query(&payload)?
    };
    serde_json::from_str(&raw).context("통계 응답 형식을 확인하세요.")
}
