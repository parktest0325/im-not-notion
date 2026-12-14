//! B74. Derive report settings from the checked configuration of this open innk workspace.
use super::{store::validate, Workspace, WorkspaceProfile};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct VisitSettings {
    pub database: Option<String>,
    pub enabled: bool,
    pub days: u16,
    pub geo: bool,
}

#[derive(Deserialize)]
struct Config {
    database: Option<String>,
    geoip_db: Option<String>,
    #[serde(default)]
    visit_details_days: u16,
    #[serde(default)]
    features: Features,
}

#[derive(Default, Deserialize)]
struct Features {
    #[serde(default)]
    visits: bool,
}

impl Workspace {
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
            days: config.visit_details_days,
            geo: config.geoip_db.is_some(),
        })
    }
}
