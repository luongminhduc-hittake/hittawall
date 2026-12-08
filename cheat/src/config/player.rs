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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DrawMode, SnaplineMode};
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
}
