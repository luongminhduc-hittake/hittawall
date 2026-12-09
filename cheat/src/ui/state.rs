use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::{
    config::{
        CONFIG_PATH,
        application::{APP_CONFIG_PATH, ApplicationConfig},
        available_configs,
    },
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
            current_tab: Tab::Esp,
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

impl Popups {
    /// Close the popup that is on top: errors first, the debug warning second.
    /// Returns `false` when there was nothing to close, so the caller can tell
    /// "escape did nothing" from "escape closed something". It never closes
    /// the app: the window button owns that.
    pub fn dismiss_top(&mut self) -> bool {
        if !self.errors.is_empty() {
            self.errors.remove(0);
            return true;
        }
        if self.debug {
            self.debug = false;
            return true;
        }
        false
    }
}

/// A decision that throws work away, so it asks first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirm {
    Delete(PathBuf),
    Reset,
}

pub struct ConfigFiles {
    pub app_config: ApplicationConfig,
    /// where `app_config` is written; carried here so a test never writes the
    /// user's own settings file
    pub app_path: PathBuf,
    pub current: PathBuf,
    pub available: Vec<PathBuf>,
    pub new_name: String,
    pub rename_to: Option<String>,
    pub confirm: Option<Confirm>,
}

impl ConfigFiles {
    pub fn new(app_config: ApplicationConfig, config_name: &str) -> Self {
        Self {
            app_config,
            app_path: APP_CONFIG_PATH.clone(),
            current: CONFIG_PATH.join(config_name),
            available: available_configs(),
            new_name: String::new(),
            rename_to: None,
            confirm: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::should_flush;

    const THROTTLE: Duration = Duration::from_millis(250);

    #[test]
    fn escape_closes_the_top_popup_only() {
        use crate::error::AppError;

        let mut popups = super::Popups {
            debug: true,
            errors: vec![AppError::new(
                "first".to_owned(),
                "first".to_owned(),
                "first".to_owned(),
            )],
        };

        assert!(popups.dismiss_top(), "the error on top goes first");
        assert!(popups.errors.is_empty());
        assert!(popups.debug, "the debug warning is still there");

        assert!(popups.dismiss_top(), "then the debug warning");
        assert!(!popups.debug);

        assert!(!popups.dismiss_top(), "nothing left to close");
    }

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
