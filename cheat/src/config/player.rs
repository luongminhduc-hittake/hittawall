use egui::Color32;
use serde::{Deserialize, Serialize};
use strum::{Display, EnumIter};

use crate::cs2::key_codes::KeyCode;

#[derive(Debug, Clone, PartialEq, EnumIter, Serialize, Deserialize, Display)]
pub enum DrawMode {
    None,
    #[serde(alias = "PlayerColor")]
    Health,
    Color,
}

#[derive(Debug, Clone, PartialEq, EnumIter, Serialize, Deserialize, Display)]
pub enum SnaplineMode {
    None,
    #[serde(alias = "PlayerColor")]
    Health,
    Distance,
    Color,
}

#[derive(Debug, Clone, PartialEq, EnumIter, Serialize, Deserialize, Display)]
pub enum SnaplineAnchor {
    Center,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, EnumIter, Serialize, Deserialize, Display)]
pub enum SnaplineTarget {
    Position,
    Head,
}

#[derive(Debug, Clone, PartialEq, EnumIter, Serialize, Deserialize, Display)]
pub enum BoxMode {
    Gap,
    Full,
}

#[derive(Debug, Clone, PartialEq, EnumIter, Serialize, Deserialize, Display)]
pub enum VisibilityMode {
    All,
    InvisibleOnly,
    VisibleOnly,
    BehindWall,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerConfig {
    pub enabled: bool,
    pub esp_hotkey: KeyCode,
    pub show_friendlies: bool,
    pub draw_box: DrawMode,
    pub box_mode: BoxMode,
    pub box_visible_color: Color32,
    pub box_invisible_color: Color32,
    pub snaplines: SnaplineMode,
    pub snapline_color: Color32,
    pub snapline_anchor: SnaplineAnchor,
    pub snapline_target: SnaplineTarget,
    pub snapline_radius_gap: f32,
    pub draw_skeleton: DrawMode,
    pub skeleton_color: Color32,
    pub head_circle: bool,
    pub health_bar: bool,
    pub armor_bar: bool,
    pub visibility: VisibilityMode,
    pub max_distance: f32,
    /// max gap in world units between the wall and the target, `0` disables the check
    pub gap_threshold: f32,
}

impl PlayerConfig {
    /// `BehindWall`: show only when fully hidden and its nearest wall is close enough.
    /// `gap` is `f32::INFINITY` when the distance could not be measured.
    pub fn behind_wall_shown(&self, visible: bool, gap: f32) -> bool {
        !visible && (self.gap_threshold <= 0.0 || gap <= self.gap_threshold)
    }
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            esp_hotkey: KeyCode::X,
            show_friendlies: false,
            draw_box: DrawMode::Color,
            box_mode: BoxMode::Gap,
            box_visible_color: Color32::CYAN,
            box_invisible_color: Color32::RED,
            snaplines: SnaplineMode::None,
            snapline_color: Color32::from_rgba_unmultiplied(128, 0, 128, 127),
            snapline_anchor: SnaplineAnchor::Center,
            snapline_target: SnaplineTarget::Position,
            snapline_radius_gap: 20.0,
            draw_skeleton: DrawMode::Health,
            skeleton_color: Color32::WHITE,
            head_circle: true,
            health_bar: true,
            armor_bar: true,
            visibility: VisibilityMode::All,
            max_distance: 0.0,
            gap_threshold: 64.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DrawMode, PlayerConfig, SnaplineMode, VisibilityMode};
    use crate::config::Config;

    #[test]
    fn legacy_player_color_variant_still_parses() {
        let legacy = r#"
[player]
draw_box = "PlayerColor"
snaplines = "PlayerColor"
"#;

        let config: Config =
            toml::from_str(legacy).expect("config cu voi variant PlayerColor phai nap duoc");

        assert_eq!(config.player.draw_box, DrawMode::Health);
        assert_eq!(config.player.snaplines, SnaplineMode::Health);
    }

    #[test]
    fn legacy_removed_chicken_field_is_ignored() {
        let legacy = "\n[player]\nchicken = true\n";
        let config: Config = toml::from_str(legacy).expect("field da xoa phai duoc bo qua");

        assert_eq!(config.player.draw_box, DrawMode::Color);
    }

    #[test]
    fn legacy_config_without_gap_threshold_uses_default() {
        let legacy = "[player]\nvisibility = \"InvisibleOnly\"\n";
        let config: Config =
            toml::from_str(legacy).expect("config cu thieu gap_threshold phai nap duoc");

        assert_eq!(config.player.gap_threshold, 64.0);
        assert_eq!(config.player.visibility, VisibilityMode::InvisibleOnly);
    }

    #[test]
    fn behind_wall_variant_parses() {
        let text = "[player]\nvisibility = \"BehindWall\"\n";
        let config: Config = toml::from_str(text).expect("variant BehindWall phai nap duoc");

        assert_eq!(config.player.visibility, VisibilityMode::BehindWall);
    }

    #[test]
    fn gap_threshold_zero_parses() {
        let text = "[player]\ngap_threshold = 0.0\n";
        let config: Config = toml::from_str(text).expect("gap_threshold = 0 phai nap duoc");

        assert_eq!(config.player.gap_threshold, 0.0);
    }

    #[test]
    fn behind_wall_shown_applies_visibility_and_gap() {
        let mut config = PlayerConfig::default();
        assert!(
            !config.behind_wall_shown(true, 10.0),
            "nhin thay -> khong hien"
        );
        assert!(
            !config.behind_wall_shown(false, f32::INFINITY),
            "khong xac dinh gap -> khong hien"
        );
        assert!(
            !config.behind_wall_shown(false, 100.0),
            "xa tuong hon nguong -> khong hien"
        );
        assert!(config.behind_wall_shown(false, 10.0), "dinh tuong -> hien");
        assert!(
            !config.behind_wall_shown(false, f32::NAN),
            "gap NaN -> fail-closed, khong hien"
        );

        config.gap_threshold = 0.0;
        assert!(
            config.behind_wall_shown(false, f32::INFINITY),
            "0 = tat nguong, dieu kien 3 bi bo qua"
        );
    }

    #[test]
    fn config_round_trips_behind_wall() {
        let text = "[player]\nvisibility = \"BehindWall\"\ngap_threshold = 32.0\n";
        let config: Config = toml::from_str(text).expect("phai nap duoc");
        let written = toml::to_string(&config).expect("phai ghi duoc");

        assert!(written.contains("BehindWall"), "phai ghi ra ten variant");
        assert!(written.contains("32.0"), "phai ghi ra gap_threshold");

        let back: Config = toml::from_str(&written).expect("phai doc lai duoc");
        assert_eq!(back.player.visibility, VisibilityMode::BehindWall);
        assert_eq!(back.player.gap_threshold, 32.0);
    }
}
