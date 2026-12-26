//! CMS-12, B45. A connection describes where to open content. The site chooses the engine.
use super::SshConfig;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use typeshare::typeshare;

#[typeshare]
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct LocalFolder {
    pub root: String,
    #[serde(default)]
    pub config: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default)]
    pub shortcuts: HashMap<String, Vec<String>>,
    // B180. Local folders do not require a site-side settings file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explorer_sections: Vec<super::cms_config::ExplorerSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explorer_root: Option<super::cms_config::ExplorerRoot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explorer_folders_only: Option<bool>,
}

// Existing entries without a local folder retain their SSH settings.
#[typeshare]
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
#[serde(default)]
pub struct ServerEntry {
    pub id: String,
    pub name: String,
    pub ssh_config: SshConfig,
    // B63. Relative to the SFTP home. None keeps the original account-wide settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_site_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<LocalFolder>,
}

impl ServerEntry {
    pub fn display_name(&self) -> String {
        if !self.name.trim().is_empty() {
            return self.name.trim().to_owned();
        }
        match &self.local {
            Some(folder) => std::path::Path::new(&folder.root)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&folder.root)
                .to_owned(),
            None => self.ssh_config.host.clone(),
        }
    }
}
