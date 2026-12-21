//! B151. A fixed helper runs on the connected host. No command-line secret or URL.
use anyhow::{ensure, Result};
use im_not_notion::workspace::Workspace;
use serde_json::Value;

pub fn run(workspace: &Workspace, action: Value) -> Result<Value> {
    ensure!(
        workspace.info.capabilities.notifications,
        "innk에서만 알림을 설정할 수 있습니다."
    );
    let kind = action.get("kind").and_then(Value::as_str).unwrap_or("");
    ensure!(
        matches!(kind, "list" | "save" | "delete" | "test"),
        "지원하지 않는 알림 요청입니다."
    );
    let test = kind == "test";
    let data = super::site_query::owner(workspace, action)?;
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
