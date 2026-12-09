use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use serde::{Deserialize, Serialize};

use crate::config::{BASE_PATH, DEFAULT_CONFIG_NAME, files};

pub static APP_CONFIG_PATH: LazyLock<PathBuf> = LazyLock::new(|| BASE_PATH.join("hittawall.toml"));

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationConfig {
    pub config_name: String,
    pub overlay_enabled: bool,
}

impl Default for ApplicationConfig {
    fn default() -> Self {
        Self {
            config_name: DEFAULT_CONFIG_NAME.to_owned(),
            overlay_enabled: true,
        }
    }
}

pub fn read_app_config() -> ApplicationConfig {
    files::load("application settings", APP_CONFIG_PATH.as_path(), |text| {
        toml::from_str(text).map_err(|err| err.to_string())
    })
}

pub fn write_app_config(config: &ApplicationConfig) {
    write_app_config_to(APP_CONFIG_PATH.as_path(), config);
}

/// Same write, anywhere. The state carries its own path so a test can press the
/// overlay switch without touching the user's own settings file.
pub fn write_app_config_to(path: &Path, config: &ApplicationConfig) {
    files::store(
        "application settings",
        path,
        toml::to_string(config).map_err(|err| err.to_string()),
    );
}
