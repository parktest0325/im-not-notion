//! B93. Only predefined management actions cross the IPC boundary.
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::Workspace;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    List,
    Delete {
        id: u64,
    },
    Block {
        provider: String,
        subject: String,
    },
    Unblock {
        provider: String,
        subject: String,
    },
    Purge {
        provider: String,
        subject: String,
        confirm: bool,
    },
}

pub fn run(workspace: &Workspace, action: Action) -> Result<Value> {
    let (port, database) = workspace.community_settings()?;
    ensure!(
        !matches!(action, Action::Purge { confirm: false, .. }),
        "전체 삭제 확인이 필요합니다."
    );
    let output = super::site_query::query(
        workspace,
        include_str!("community.py"),
        json!({"port":port,"database":database,"action":action}),
    )?;
    let data: Value = serde_json::from_str(&output).context("댓글 관리 응답을 읽지 못했습니다.")?;
    if let Some(error) = data.get("error").and_then(Value::as_str) {
        anyhow::bail!("{}", error)
    }
    ensure!(
        data["messages"].is_array() && data["accounts"].is_array(),
        "관리 서버 응답을 확인하세요."
    );
    Ok(data)
}
