//! B74. Derive report settings from the checked configuration of this open innk workspace.
use super::{store::validate, Workspace, WorkspaceProfile};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct VisitSettings {
    pub database: Option<String>,
    pub enabled: bool,
    pub details: bool,
    pub map_auto: bool,
    pub geo: bool,
}

#[derive(Deserialize)]
struct Config {
    database: Option<String>,
    management_port: Option<u16>,
    geoip_db: Option<String>,
    visit_details: Option<bool>,
    visit_details_days: Option<u16>,
    #[serde(default)]
    visit_map_auto: bool,
    #[serde(default)]
    features: Features,
}

#[derive(Default, Deserialize)]
struct Features {
    #[serde(default)]
    visits: bool,
}

impl Workspace {
    // B169. Never interpret a log value as a file name. Reverse the engine's
    // URL mapping, including bundle index.md, and verify it in both directions.
    pub fn visit_candidates(&self, page: &str) -> Result<Vec<String>> {
        let invalid = "글 주소를 확인하세요.";
        ensure!(page.len() <= 8192 && !page.contains(['?', '#']), invalid);
        let raw = page
            .strip_prefix('/')
            .and_then(|p| p.strip_suffix('/'))
            .context(invalid)?;
        ensure!(!raw.to_ascii_lowercase().contains("%2f"), invalid);
        let decoded = super::links::decode_path(raw)?;
        // B187. Decode to a section-relative slug, never to an arbitrary
        // filesystem path. Every candidate must still round-trip below.
        let sections = self
            .info
            .capabilities
            .content_sections
            .as_deref()
            .context(invalid)?;
        let url = format!("/{decoded}/");
        let mut files = vec![];
        for (path, current) in super::ContentSection::candidates(sections, &url) {
            let canonical = super::links::encode_path(&current[1..]);
            if self.check_visit_post(&path).is_ok()
                && self.engine.page_path(&path, "").as_deref() == Some(&canonical)
            {
                files.push(path);
            }
        }
        ensure!(!files.is_empty(), invalid);
        Ok(files)
    }

    pub fn check_visit_post(&self, path: &str) -> Result<()> {
        ensure!(
            self.info.capabilities.visitor_stats,
            "innk 연결을 확인하세요."
        );
        self.engine.path(path, false)
    }

    // B151/B153. Both notification rules and INN launch attribution work without a database.
    pub fn management_endpoint(&self) -> Result<(u16, String)> {
        ensure!(
            self.info.profile == WorkspaceProfile::Innk,
            "innk 연결을 확인하세요."
        );
        let name = self
            .info
            .config_file
            .as_deref()
            .context("사이트 설정이 없습니다.")?;
        validate(name)?;
        let text = self.store.read(name)?;
        let config: Config = toml::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|_| anyhow::anyhow!("innk 설정 형식을 확인하세요."))?;
        let port = config
            .management_port
            .filter(|p| *p > 0)
            .context("innk 설정에 management_port를 지정한 뒤 서버를 시작하세요.")?;
        Ok((port, name.to_owned()))
    }

    // B93. Only the active site's configuration can select the loopback port and DB.
    pub fn community_settings(&self) -> Result<(u16, String)> {
        ensure!(
            self.info.profile == WorkspaceProfile::Innk && self.info.capabilities.community,
            "innk에서만 댓글과 방명록을 관리할 수 있습니다."
        );
        let name = self
            .info
            .config_file
            .as_deref()
            .context("사이트 설정이 없습니다.")?;
        let text = self.store.read(name)?;
        let config: Config = toml::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|_| anyhow::anyhow!("innk 설정 형식을 확인하세요."))?;
        let port = config
            .management_port
            .filter(|p| *p > 0)
            .context("innk 설정에 management_port를 지정하세요.")?;
        let db = config
            .database
            .context("innk 설정에 database를 지정하세요.")?;
        let db = db.strip_prefix("./").unwrap_or(&db);
        validate(db).context("DB 경로는 사이트 안의 상대 경로여야 합니다.")?;
        Ok((port, db.to_owned()))
    }

    pub fn visit_settings(&self) -> Result<VisitSettings> {
        ensure!(
            self.info.profile == WorkspaceProfile::Innk && self.info.capabilities.visitor_stats,
            "innk에서만 방문 통계를 볼 수 있습니다."
        );
        let name = self
            .info
            .config_file
            .as_deref()
            .context("innk 설정을 확인하세요.")?;
        let text = self.store.read(name)?;
        // A TOML parser's verbose error can include settings unrelated to the report.
        let config: Config = toml::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|_| anyhow::anyhow!("방문 통계 설정 형식을 확인하세요."))?;
        ensure!(
            config.visit_details.is_none() || config.visit_details_days.is_none(),
            "visit_details_days 대신 visit_details 하나만 지정하세요."
        );
        let database = config
            .database
            .map(|path| -> Result<_> {
                let path = path.strip_prefix("./").unwrap_or(&path);
                validate(path).context("방문 통계 DB는 사이트 안의 상대 경로로 설정하세요.")?;
                Ok(path.to_owned())
            })
            .transpose()?;
        Ok(VisitSettings {
            database,
            enabled: config.features.visits,
            // B74/B75. Read old settings, but the display range belongs to the report.
            details: config
                .visit_details
                .unwrap_or(config.visit_details_days.is_some_and(|days| days > 0)),
            map_auto: config.visit_map_auto,
            geo: config.geoip_db.is_some(),
        })
    }
}
