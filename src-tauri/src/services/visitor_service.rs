//! B74. Use the same fixed SQLite report locally and on the current SSH session.
use crate::types::visits::{VisitField, VisitGroup, VisitQuery, VisitReport};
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

// B170. Only conditions belong in the client file. Never persist a response,
// the current time range, pagination, or the temporary map viewport.
fn saved_conditions(mut query: VisitQuery) -> Result<serde_json::Value> {
    validate_query(&mut query)?;
    let mut data = serde_json::to_value(query)?;
    let fields = data.as_object_mut().context("통계 조건을 확인하세요.")?;
    fields.retain(|key, value| {
        !matches!(key.as_str(), "group" | "page" | "days")
            && !value.is_null()
            && !value.as_array().is_some_and(Vec::is_empty)
    });
    Ok(data)
}

fn restore_conditions(mut data: serde_json::Value) -> Option<VisitQuery> {
    let fields = data.as_object_mut()?;
    if fields.is_empty() {
        return None;
    }
    fields.insert("group".into(), json!(VisitGroup::Events));
    fields.insert("page".into(), json!(0));
    fields.insert("days".into(), json!(1));
    let mut query: VisitQuery = serde_json::from_value(data).ok()?;
    validate_query(&mut query).ok()?;
    Some(query)
}

// Reads and writes are local, including on SSH workspaces. Reusing an entry
// for a different site must not send another site's IP or article filters.
pub fn preferences(workspace: &Workspace, query: Option<VisitQuery>) -> Result<Option<VisitQuery>> {
    let info = &workspace.info;
    let id = info
        .server_id
        .as_deref()
        .context("현재 연결을 확인하세요.")?;
    let address = if let Some(root) = workspace.local_root() {
        json!(["local", root])
    } else {
        let config = super::config_service::get_app_config()?;
        ensure!(id == config.active_server, "현재 연결을 확인하세요.");
        let login = config
            .get_active_ssh_config()
            .context("SSH 연결을 확인하세요.")?;
        json!([
            "ssh",
            login.host,
            login.port,
            login.username,
            config.cms_config.innk_config.base_path
        ])
    };
    let site =
        inn_agent::revision(&json!([address, info.config_file, info.content_dir]).to_string());
    let update = query.map(saved_conditions).transpose()?;
    let saved = crate::types::config::ClientConfig::visit_filters(id, &site, update)?;
    Ok(saved.and_then(restore_conditions))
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

// B169. Resolve only the clicked article on the workspace host. An old path
// can have a new owner, so the recorded UUID takes precedence when present.
pub fn post(workspace: &Workspace, path: &str, post_id: Option<&str>) -> Result<String> {
    let candidates = workspace.visit_candidates(path)?;
    let id = post_id
        .map(uuid::Uuid::parse_str)
        .transpose()
        .context("방문 기록의 글 ID를 확인하세요.")?;
    let payload = json!({
        "content":workspace.info.content_dir,
        "resolve_post":{"paths":candidates, "id":id.map(|value| value.to_string())}
    });
    let raw = super::site_query::query(workspace, REPORT, payload)
        .context("글 위치를 확인하지 못했습니다. 사이트 연결을 확인하세요.")?;
    let result = serde_json::from_str::<Option<String>>(&raw)
        .context("글 위치 응답을 확인하세요.")?
        .context("현재 사이트에서 방문 기록과 일치하는 글을 찾을 수 없습니다.")?;
    workspace.check_visit_post(&result)?;
    Ok(result)
}

pub fn report(
    workspace: &Workspace,
    mut query: VisitQuery,
    map_country: Option<String>,
) -> Result<VisitReport> {
    validate_query(&mut query)?;
    if let Some(country) = &map_country {
        ensure!(
            !country.is_empty() && country.len() <= 8192 && !country.chars().any(char::is_control),
            "지도 국가를 확인하세요."
        );
    }
    let settings = workspace.visit_settings()?;
    // B156. Only the legacy cumulative report reconstructs paths from local Markdown.
    let routes: Vec<_> = workspace
        .info
        .capabilities
        .content_sections
        .iter()
        .flatten()
        .map(|section| {
            let paths = section
                .paths
                .iter()
                .map(|p| (&p.folder, &p.url))
                .collect::<Vec<_>>();
            (&section.folder, &section.url, paths)
        })
        .collect();
    let payload = json!({
        "content": workspace.info.content_dir, "config": settings, "query": query, "routes": routes,
        "map_country":map_country,
    });
    let raw = super::site_query::query(workspace, REPORT, payload)
        .context("Python 3, sqlite3와 통계 DB를 확인하세요.")?;
    serde_json::from_str(&raw).context("통계 응답 형식을 확인하세요.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b170_filters_restore_only_valid_conditions_at_page_one_for_24_hours() {
        let entry = json!({
            "group":"addresses", "page":7, "days":30, "source":"not_inn",
            "ip":"::ffff:192.0.2.2", "prefix":"/blog/os/",
            "exclude":[{"field":"client_name","value":"ExampleBot"}]
        });
        let saved = saved_conditions(serde_json::from_value(entry).unwrap()).unwrap();
        assert_eq!(saved.as_object().unwrap().len(), 4);
        let restored = restore_conditions(saved.clone()).unwrap();
        assert!(matches!(restored.group, VisitGroup::Events));
        assert_eq!((restored.page, restored.days), (0, 1));
        assert_eq!(restored.ip.as_deref(), Some("192.0.2.2"));
        assert_eq!(saved_conditions(restored).unwrap(), saved);
        for bad in [
            json!(null),
            json!({}),
            json!({"ip":"wrong"}),
            json!({"user_agent":"private"}),
            json!({"client_name":"x\ny"}),
            json!({"exclude":[{"field":"sql","value":"x"}]}),
        ] {
            assert!(restore_conditions(bad).is_none());
        }
        let empty = json!({"group":"events","page":0,"days":1,"exclude":[]});
        assert_eq!(
            saved_conditions(serde_json::from_value(empty).unwrap()).unwrap(),
            json!({})
        );
    }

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
