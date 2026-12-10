use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use egui::Color32;
use serde::{Deserialize, Serialize};

use crate::{
    config::{hud::HudConfig, player::PlayerConfig},
    font::Font,
    ui::color::Colors,
};

pub mod application;
pub mod files;
pub mod hud;
pub mod player;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub player: PlayerConfig,
    pub hud: HudConfig,
    pub accent_color: Color32,
    pub fps: u32,
    pub font: Font,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            player: PlayerConfig::default(),
            hud: HudConfig::default(),
            accent_color: Colors::BLUE,
            fps: 120,
            font: Font::FiraSans,
        }
    }
}

pub const DEFAULT_CONFIG_NAME: &str = "hittawall.toml";

pub static BASE_PATH: LazyLock<PathBuf> = LazyLock::new(|| {
    let path = std::env::var_os("XDG_CONFIG_HOME")
        .and_then(|p| {
            if p.is_empty() {
                None
            } else {
                Some(PathBuf::from(p))
            }
        })
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|base| base.join("hittawall"))
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
                .unwrap_or_else(|| PathBuf::from("."))
        });
    if !path.exists() {
        let _ = std::fs::create_dir_all(&path);
    }
    path
});

pub static CONFIG_PATH: LazyLock<PathBuf> = LazyLock::new(|| {
    let path = BASE_PATH.join("configs");
    if !path.exists() {
        let _ = std::fs::create_dir_all(&path);
    }
    path
});

pub fn parse_config(path: &Path) -> Config {
    let mut config: Config = files::load("config", path, |text| {
        let config = toml::from_str(text).map_err(|err| err.to_string())?;
        if let Some(file_name) = path.file_name() {
            utils::info!("loaded config {:?}", file_name);
        }
        Ok(config)
    });
    // a hand edit must not be able to stop the app from starting: 1/0 fps is
    // an infinite frame interval, which panics the clock
    config.fps = config.fps.clamp(MIN_FPS, MAX_FPS);
    config
}

/// The range the frame clock can survive. The gui offers a smaller one.
pub const MIN_FPS: u32 = 1;
pub const MAX_FPS: u32 = 1000;

pub fn write_config(config: &Config, path: &Path) {
    files::store(
        "config",
        path,
        toml::to_string(config).map_err(|err| err.to_string()),
    );
}

pub fn delete_config(path: &Path) {
    if !path.exists() {
        return;
    }

    if std::fs::remove_file(path).is_ok()
        && let Some(file_name) = path.file_name()
    {
        utils::info!("deleted config {:?}", file_name);
    }
}

pub fn available_configs() -> Vec<PathBuf> {
    configs_in(&CONFIG_PATH)
}

/// The profiles in `dir`. A folder that is gone or holds no profile gets one
/// default back: the app must always have somewhere to write, and a folder
/// deleted behind its back must not turn into an empty profile list.
pub fn configs_in(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::with_capacity(8);
    if let Ok(entries) = std::fs::read_dir::<&Path>(dir) {
        for path in entries {
            let Ok(file) = path else {
                continue;
            };
            let Ok(file_type) = file.file_type() else {
                continue;
            };
            if !file_type.is_file() {
                continue;
            }
            let file_name = file.file_name();
            let Some(file_name) = file_name.to_str() else {
                continue;
            };
            if !file_name.ends_with(".toml") {
                continue;
            }
            files.push(file.path());
        }
    } else {
        // no folder, nothing to list: make one, so the default below can land
        let _ = std::fs::create_dir_all(dir);
    }
    if files.is_empty() {
        let path = dir.join(DEFAULT_CONFIG_NAME);
        write_config(&Config::default(), &path);
        files.push(path);
    }
    files
}

#[derive(Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    InvalidCharacter,
    Exists,
}

impl NameError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Empty => "enter a name",
            Self::TooLong => "name is too long",
            Self::InvalidCharacter => "use letters, digits, spaces, - and _ only",
            Self::Exists => "a profile with that name exists",
        }
    }
}

/// Trim, validate, append `.toml`. `Err` means the disk is never touched.
pub fn normalize_name(input: &str) -> Result<String, NameError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(NameError::Empty);
    }
    // before the extension is appended: ".." must not become "...toml"
    if trimmed.contains(['/', '\\', '\0']) || trimmed == "." || trimmed == ".." {
        return Err(NameError::InvalidCharacter);
    }
    let name = if trimmed.ends_with(".toml") {
        trimmed.to_owned()
    } else {
        format!("{trimmed}.toml")
    };
    if name.len() > 64 {
        return Err(NameError::TooLong);
    }
    if Path::new(&name).file_name().and_then(|file| file.to_str()) != Some(name.as_str()) {
        return Err(NameError::InvalidCharacter);
    }
    Ok(name)
}

pub fn check_available(existing: &[PathBuf], name: &str) -> Result<(), NameError> {
    if existing
        .iter()
        .any(|path| path.file_name().and_then(|file| file.to_str()) == Some(name))
    {
        return Err(NameError::Exists);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, path::PathBuf};

    use super::{
        Config, DEFAULT_CONFIG_NAME, NameError, check_available, configs_in, normalize_name,
    };

    /// A whole profile, committed on purpose: every field name `Config` writes to
    /// disk appears here at least once.
    ///
    /// `Config` is `#[serde(default)]`, so renaming or removing a field does not
    /// make an existing profile fail to parse -- the old value is dropped
    /// silently and that part of the user's profile resets to defaults, with no
    /// error, no backup and no log line. The two tests below turn that silent
    /// reset into a red test. Do not delete the fixture or regenerate it to get
    /// green: change it in the same commit as an intentional schema change, and
    /// accept (or migrate) the reset that old profiles get.
    const FROZEN_PROFILE: &str = include_str!("fixtures/default_config.toml");

    #[test]
    fn the_frozen_profile_survives_a_serialize_round_trip_unchanged() {
        let config: Config = toml::from_str(FROZEN_PROFILE).expect("the frozen profile must parse");

        assert_eq!(
            toml::to_string(&config).expect("a config must serialize"),
            FROZEN_PROFILE,
            "the frozen profile no longer round-trips: a field was renamed, removed or reordered"
        );
    }

    #[test]
    fn the_frozen_profile_has_exactly_the_fields_a_default_config_writes() {
        let frozen: toml::Value =
            toml::from_str(FROZEN_PROFILE).expect("the frozen profile must parse");
        let default = toml::to_string(&Config::default()).expect("a config must serialize");
        let default: toml::Value =
            toml::from_str(&default).expect("a serialized config must parse back");

        let frozen = field_paths(&frozen, "");
        let default = field_paths(&default, "");
        assert_eq!(
            frozen, default,
            "the frozen profile and `Config` disagree: a field was added, renamed or removed \
             without updating `fixtures/default_config.toml`"
        );
    }

    /// Every leaf of `value` as a dotted path, e.g. `player.snapline_radius_gap`,
    /// so a rename inside a nested table is caught as well as a top level one.
    fn field_paths(value: &toml::Value, prefix: &str) -> BTreeSet<String> {
        let mut paths = BTreeSet::new();
        let Some(table) = value.as_table() else {
            paths.insert(prefix.to_owned());
            return paths;
        };
        for (key, child) in table {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            paths.extend(field_paths(child, &path));
        }
        paths
    }

    #[test]
    fn normalize_appends_the_toml_extension() {
        assert_eq!(normalize_name(" mains ").unwrap(), "mains.toml");
        assert_eq!(normalize_name("mains.toml").unwrap(), "mains.toml");
    }

    #[test]
    fn normalize_rejects_names_that_could_escape_the_config_folder() {
        assert_eq!(normalize_name("   "), Err(NameError::Empty));
        for bad in ["../evil", "a/b", "a\\b", "..", "."] {
            assert_eq!(
                normalize_name(bad),
                Err(NameError::InvalidCharacter),
                "{bad}"
            );
        }
        assert_eq!(normalize_name(&"x".repeat(65)), Err(NameError::TooLong));
    }

    #[test]
    fn check_available_reports_existing_profiles() {
        let existing = vec![PathBuf::from("/cfg/mains.toml")];
        assert_eq!(
            check_available(&existing, "mains.toml"),
            Err(NameError::Exists)
        );
        assert_eq!(check_available(&existing, "other.toml"), Ok(()));
        assert!(!NameError::Exists.message().is_empty());
    }

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("hittawall-configs-{}-{name}", std::process::id()))
    }

    #[test]
    fn a_deleted_config_folder_gets_a_default_profile_back() {
        let dir = scratch_dir("missing");
        let _ = std::fs::remove_dir_all(&dir);

        let files = configs_in(&dir);

        assert_eq!(files, vec![dir.join(DEFAULT_CONFIG_NAME)]);
        assert!(
            dir.join(DEFAULT_CONFIG_NAME).try_exists().expect("fs"),
            "the folder and a default profile must exist again"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_config_folder_gets_one_default_profile() {
        let dir = scratch_dir("empty");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");

        assert_eq!(configs_in(&dir), vec![dir.join(DEFAULT_CONFIG_NAME)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_config_folder_lists_only_toml_files() {
        let dir = scratch_dir("mixed");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch folder");
        std::fs::write(dir.join("a.toml"), "").expect("scratch profile");
        std::fs::write(dir.join("b.toml"), "").expect("scratch profile");
        std::fs::write(dir.join("notes.txt"), "").expect("scratch file");

        let mut files = configs_in(&dir);
        files.sort();

        assert_eq!(files, vec![dir.join("a.toml"), dir.join("b.toml")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hand_edited_zero_fps_is_clamped_on_load() {
        let dir = std::env::temp_dir().join(format!("hittawall-fps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let path = dir.join("zero.toml");
        std::fs::write(&path, "fps = 0\n").expect("scratch profile");

        let config = super::parse_config(&path);

        assert!(
            config.fps >= 1,
            "fps = 0 in a profile would panic the frame clock: got {}",
            config.fps
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_silly_fps_is_clamped_on_load() {
        let dir = std::env::temp_dir().join(format!("hittawall-fps-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let path = dir.join("big.toml");
        std::fs::write(&path, "fps = 100000\n").expect("scratch profile");

        let config = super::parse_config(&path);

        assert!(
            (1..=1000).contains(&config.fps),
            "the frame clock must stay sane: got {}",
            config.fps
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
