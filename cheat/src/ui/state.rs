use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::{
    config::{CONFIG_PATH, application::ApplicationConfig, available_configs},
    error::AppError,
    ui::gui::Tab,
};

pub struct GuiState {
    pub display_scale: f32,
    pub current_tab: Tab,
    /// changes exist that are not on disk yet
    pub dirty: bool,
    pub last_save: Option<Instant>,
}

impl GuiState {
    pub fn new() -> Self {
        Self {
            display_scale: 1.0,
            current_tab: Tab::Player,
            dirty: false,
            last_save: None,
        }
    }
}

/// How often a burst of changes is allowed to touch the disk.
pub const SAVE_THROTTLE: Duration = Duration::from_millis(250);

pub fn should_flush(
    dirty: bool,
    last_save: Option<Instant>,
    now: Instant,
    throttle: Duration,
) -> bool {
    dirty && last_save.is_none_or(|last_save| now.duration_since(last_save) >= throttle)
}

pub struct Popups {
    pub debug: bool,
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::should_flush;

    const THROTTLE: Duration = Duration::from_millis(250);

    #[test]
    fn clean_state_never_flushes() {
        assert!(!should_flush(false, None, Instant::now(), THROTTLE));
    }

    #[test]
    fn first_change_is_written_immediately() {
        assert!(should_flush(true, None, Instant::now(), THROTTLE));
    }

    #[test]
    fn changes_inside_the_throttle_window_wait() {
        let now = Instant::now();
        assert!(!should_flush(
            true,
            Some(now - Duration::from_millis(100)),
            now,
            THROTTLE
        ));
    }

    #[test]
    fn changes_after_the_throttle_window_are_written() {
        let now = Instant::now();
        assert!(should_flush(
            true,
            Some(now - Duration::from_millis(400)),
            now,
            THROTTLE
        ));
    }
}
