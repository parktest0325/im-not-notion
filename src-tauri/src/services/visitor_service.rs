//! B74. Use the same fixed SQLite report locally and on the current SSH session.
use crate::types::visits::{VisitQuery, VisitReport};
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::Workspace;
use serde_json::json;
use std::net::IpAddr;
const REPORT: &str = include_str!("visitor_report.py");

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
    for value in [
        &query.path,
        &query.country,
        &query.region,
        &query.city,
        &query.referrer,
    ]
    .into_iter()
    .flatten()
    {
        ensure!(
            value.len() <= 8192 && !value.chars().any(char::is_control),
            "조회 조건을 확인하세요."
        );
    }
    let payload =
        json!({"content": workspace.info.content_dir, "config": settings, "query": query});
    let raw = super::site_query::query(workspace, REPORT, payload)
        .context("Python 3, sqlite3와 통계 DB를 확인하세요.")?;
    serde_json::from_str(&raw).context("통계 응답 형식을 확인하세요.")
}
