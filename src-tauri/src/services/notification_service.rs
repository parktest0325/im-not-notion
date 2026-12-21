//! B151. A fixed helper runs on the connected host. No command-line secret or URL.
use anyhow::{bail, ensure, Context, Result};
use im_not_notion::workspace::Workspace;
use serde_json::{json, Value};

pub fn run(workspace: &Workspace, action: Value) -> Result<Value> {
    let (port, config) = workspace.notification_settings()?;
    let kind = action.get("kind").and_then(Value::as_str).unwrap_or("");
    ensure!(
        matches!(kind, "list" | "save" | "delete" | "test"),
        "지원하지 않는 알림 요청입니다."
    );
    let test = kind == "test";
    let payload = json!({"port":port,"config":config,"action":action});
    ensure!(
        serde_json::to_vec(&payload)?.len() <= 64 * 1024,
        "알림 설정 크기를 줄여 주세요."
    );
    let raw = super::site_query::query(workspace, include_str!("notifications.py"), payload)
        .map_err(|_| {
            anyhow::anyhow!("알림 설정을 읽지 못했습니다. 서버 연결과 Python 3을 확인하세요.")
        })?;
    let data: Value = serde_json::from_str(&raw).context("알림 응답을 읽지 못했습니다.")?;
    if let Some(error) = data.get("error").and_then(Value::as_str) {
        bail!("{}", error)
    }
    let valid = if test {
        data["sent"] == true
    } else {
        data["revision"].is_string()
            && data["channels"].is_array()
            && data["defaults"].is_object()
            && data["samples"].is_object()
    };
    ensure!(valid, "알림 설정을 지원하는 innk인지 확인하세요.");
    Ok(data)
}
