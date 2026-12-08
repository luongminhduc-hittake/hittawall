use std::path::PathBuf;

use crate::{
    config::{CONFIG_PATH, application::ApplicationConfig, available_configs},
    error::AppError,
    ui::gui::Tab,
};

pub struct GuiState {
    pub display_scale: f32,
    pub current_tab: Tab,
}

impl GuiState {
    pub fn new() -> Self {
        Self {
            display_scale: 1.0,
            current_tab: Tab::Player,
        }
    }
}

pub struct Popups {
    pub debug: bool,
    pub omarchy: bool,
    pub errors: Vec<AppError>,
}

pub struct ConfigFiles {
    pub app_config: ApplicationConfig,
    pub current: PathBuf,
    pub available: Vec<PathBuf>,
    pub new_name: String,
}

impl ConfigFiles {
    pub fn new(app_config: ApplicationConfig, config_name: &str) -> Self {
        Self {
            app_config,
            current: CONFIG_PATH.join(config_name),
            available: available_configs(),
            new_name: String::new(),
        }
    }
}
