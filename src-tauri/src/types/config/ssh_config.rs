use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};
use typeshare::typeshare;

use crate::utils;

#[typeshare]
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
#[serde(default)]
pub struct SshConfig {
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
    // B89. Only the backend retains a password encrypted on another device.
    #[serde(skip)]
    #[typeshare(skip)]
    pub(crate) unreadable: Option<String>,
}

impl SshConfig {
    pub fn decrypt_password(&mut self) {
        if !self.password.is_empty() {
            match utils::crypto::decrypt_string(&self.password) {
                Ok(plain) => self.password = plain,
                Err(_) => self.unreadable = Some(std::mem::take(&mut self.password)),
            }
        }
    }

    pub fn prepare_for_save(&self) -> Result<Self> {
        let mut config = self.clone();

        if let Some(original) = config.unreadable.take() {
            if config.password.is_empty() {
                config.password = original;
                return Ok(config);
            }
        }
        if !config.password.is_empty() {
            config.password = utils::crypto::encrypt_string(&config.password)
                .context("Failed to encrypt SSH password")?;
        }
        Ok(config)
    }
}