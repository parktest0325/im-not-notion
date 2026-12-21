//! B74. Use the same fixed SQLite report locally and on the current SSH session.
use crate::types::visits::{VisitField, VisitQuery, VisitReport};
use anyhow::{ensure, Context, Result};
use im_not_notion::workspace::Workspace;
use serde_json::json;
use std::net::IpAddr;
const REPORT: &str = include_str!("visitor_report.py");

// B153. Only an opaque ID can be returned. Never launch a URL supplied by a server.
pub fn prepare_visit(workspace: &Workspace, path: String) -> Result<String> {
    ensure!(
        workspace.info.capabilities.visitor_stats,
        "innk 연결을 확인하세요."
    );
    ensure!(
        path.starts_with('/') && path.len() <= 4096,
        "글 주소를 확인하세요."
    );
    let report = super::site_query::owner(workspace, json!({"kind":"open_page", "path":path}))?;
    let ticket = report["ticket"].as_str().context("열기 표식이 없습니다.")?;
    let id = uuid::Uuid::parse_str(ticket).context("열기 표식을 확인하세요.")?;
    Ok(id.to_string())
}

fn filter_ip(value: &str) -> Result<String> {
    Ok(value
        .parse::<IpAddr>()
        .context("IP 주소를 확인하세요.")?
        .to_canonical()
        .to_string())
}

// B160. Apply the same validation to included and excluded values before SSH.
fn validate_query(query: &mut VisitQuery) -> Result<()> {
    ensure!(
        matches!(query.days, 0 | 1 | 7 | 30),
        "조회 기간을 확인하세요."
    );
    if let Some(ip) = &mut query.ip {
        *ip = filter_ip(ip)?;
    }
    let excluded = query.exclude.as_deref_mut().unwrap_or_default();
    // Bound the number of SQLite parameters and statement depth in a single report.
    ensure!(
        excluded.len() <= 128,
        "제외 조건은 128개까지 지정할 수 있습니다."
    );
    for item in &mut *excluded {
        if item.field == VisitField::Ip {
            item.value = filter_ip(&item.value)?;
        }
        ensure!(
            item.field == VisitField::Country || (item.region.is_none() && item.city.is_none()),
            "지역 제외 조건을 확인하세요."
        );
    }
    for value in [
        &query.activity,
        &query.scope,
        &query.source,
        &query.client,
        &query.client_name,
        &query.prefix,
        &query.search,
        &query.path,
        &query.country,
        &query.region,
        &query.city,
        &query.referrer,
    ]
    .into_iter()
    .flatten()
    .chain(excluded.iter().flat_map(|entry| {
        [
            Some(&entry.value),
            entry.region.as_ref(),
            entry.city.as_ref(),
        ]
        .into_iter()
        .flatten()
    })) {
        ensure!(
            value.len() <= 8192 && !value.chars().any(char::is_control),
            "조회 조건을 확인하세요."
        );
    }
    Ok(())
}

pub fn report(workspace: &Workspace, mut query: VisitQuery) -> Result<VisitReport> {
    validate_query(&mut query)?;
    let settings = workspace.visit_settings()?;
    // B156. Only the legacy cumulative report reconstructs paths from local Markdown.
    let roots: Vec<_> = workspace
        .info
        .capabilities
        .content_sections
        .iter()
        .flatten()
        .map(|section| &section.folder)
        .filter(|root| !root.is_empty())
        .collect();
    let payload = json!({
        "content": workspace.info.content_dir, "config": settings, "query": query, "roots": roots,
    });
    let raw = super::site_query::query(workspace, REPORT, payload)
        .context("Python 3, sqlite3와 통계 DB를 확인하세요.")?;
    serde_json::from_str(&raw).context("통계 응답 형식을 확인하세요.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b160_validates_exclusions_before_sending_them_to_the_workspace() {
        let query = |exclude| {
            serde_json::from_value::<VisitQuery>(
                json!({"group":"events","days":1,"page":0,"exclude":exclude}),
            )
        };
        let ip = json!({"field":"ip","value":"::ffff:192.0.2.1"});
        let mut valid =
            query(json!([ip, {"field":"client_name","value":"Facebook 미리보기"}])).unwrap();
        validate_query(&mut valid).unwrap();
        assert_eq!(valid.exclude.unwrap()[0].value, "192.0.2.1");
        assert!(query(json!([{"field":"sql","value":"anything"}])).is_err());
        for values in [
            json!([{"field":"ip","value":"192.0.2.0/24"}]),
            json!([{"field":"client_name","value":"a\nb"}]),
            json!([{"field":"path","value":"p".repeat(8193)}]),
            json!([{"field":"source","value":"internal","city":"city"}]),
            json!([{"field":"country","value":"Japan","city":"bad\ncity"}]),
            json!(vec![ip; 129]),
        ] {
            assert!(validate_query(&mut query(values).unwrap()).is_err());
        }
    }
}
