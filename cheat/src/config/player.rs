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
    /// max thickness in world units of **one** wall layer; `0` disables the thickness check
    #[serde(alias = "gap_threshold")]
    pub wall_thickness: f32,
}

impl PlayerConfig {
    /// `BehindWall`: shown when fully hidden **and** behind exactly one wall layer.
    /// `layers == 0` means visible or not measurable.
    pub fn behind_wall_shown(&self, layers: u8) -> bool {
        layers >= 1 && (self.wall_thickness <= 0.0 || layers == 1)
    }

    /// `BehindWall` ignores the range limit: one wall layer is the only condition.
    pub fn effective_max_distance(&self) -> f32 {
        if self.visibility == VisibilityMode::BehindWall {
            0.0
        } else {
            self.max_distance
        }
    }

    /// `BehindWall` does not read `skeleton[*].visibility`, so skip the 96 rays/player/frame.
    pub fn needs_bone_visibility(&self) -> bool {
        self.visibility != VisibilityMode::BehindWall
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
            wall_thickness: 128.0,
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
    fn behind_wall_variant_parses() {
        let text = "[player]\nvisibility = \"BehindWall\"\n";
        let config: Config = toml::from_str(text).expect("variant BehindWall phai nap duoc");

        assert_eq!(config.player.visibility, VisibilityMode::BehindWall);
    }

    #[test]
    fn needs_bone_visibility_skips_behind_wall() {
        let behind_wall = PlayerConfig {
            visibility: VisibilityMode::BehindWall,
            ..Default::default()
        };
        assert!(
            !behind_wall.needs_bone_visibility(),
            "BehindWall khong doc skeleton[*].visibility"
        );

        for mode in [
            VisibilityMode::All,
            VisibilityMode::VisibleOnly,
            VisibilityMode::InvisibleOnly,
        ] {
            let config = PlayerConfig {
                visibility: mode,
                ..Default::default()
            };
            assert!(
                config.needs_bone_visibility(),
                "{:?} van can visibility tung bone",
                config.visibility
            );
        }
    }

    #[test]
    fn default_wall_thickness_is_128() {
        assert_eq!(Config::default().player.wall_thickness, 128.0);

        // config cũ thiếu hẳn field thì lấy default, không bị 0
        let legacy = "[player]\nvisibility = \"InvisibleOnly\"\n";
        let config: Config = toml::from_str(legacy).expect("config cu phai nap duoc");

        assert_eq!(config.player.wall_thickness, 128.0);
        assert_eq!(config.player.visibility, VisibilityMode::InvisibleOnly);
    }

    #[test]
    fn wall_thickness_alias_reads_gap_threshold() {
        // config thật của Cậu Chủ đang có key cũ; đổi tên không được làm mất số
        let legacy = "[player]\ngap_threshold = 256.0\n";
        let config: Config = toml::from_str(legacy).expect("config cu phai nap duoc");

        assert_eq!(config.player.wall_thickness, 256.0);
    }

    #[test]
    fn wall_thickness_round_trips() {
        let text = "[player]\nvisibility = \"BehindWall\"\nwall_thickness = 12.0\n";
        let config: Config = toml::from_str(text).expect("phai nap duoc");
        let written = toml::to_string(&config).expect("phai ghi duoc");

        assert!(written.contains("BehindWall"), "phai ghi ra ten variant");
        assert!(
            written.contains("wall_thickness"),
            "phai ghi ra ten field moi"
        );
        assert_eq!(
            written.matches("thickness").count(),
            1,
            "chi duoc co dung mot field do day trong file ghi ra"
        );

        let back: Config = toml::from_str(&written).expect("phai doc lai duoc");
        assert_eq!(back.player.visibility, VisibilityMode::BehindWall);
        assert_eq!(back.player.wall_thickness, 12.0);
    }

    #[test]
    fn behind_wall_shown_applies_layers_and_thickness() {
        let config = PlayerConfig {
            wall_thickness: 128.0,
            ..Default::default()
        };
        assert!(
            !config.behind_wall_shown(0),
            "0 lop = dang lo -> khong hien"
        );
        assert!(config.behind_wall_shown(1), "dung mot lop tuong -> hien");
        assert!(!config.behind_wall_shown(2), "hai lop tuong -> khong hien");

        let config = PlayerConfig {
            wall_thickness: 0.0,
            ..Default::default()
        };
        assert!(
            config.behind_wall_shown(1),
            "0 = tat kiem tra do day, van phai bi che"
        );
        assert!(
            config.behind_wall_shown(2),
            "0 = tat kiem tra do day, may lop cung hien"
        );
        assert!(
            !config.behind_wall_shown(0),
            "tat do day khong bien nguoi dang lo thanh bi che"
        );
    }

    #[test]
    fn effective_max_distance_drops_range_in_behind_wall() {
        let config = |visibility, max_distance| PlayerConfig {
            visibility,
            max_distance,
            ..Default::default()
        };

        assert_eq!(
            config(VisibilityMode::BehindWall, 1100.0).effective_max_distance(),
            0.0,
            "BehindWall bo gioi han tam"
        );
        assert_eq!(
            config(VisibilityMode::BehindWall, 0.0).effective_max_distance(),
            0.0
        );
        assert_eq!(
            config(VisibilityMode::All, 1100.0).effective_max_distance(),
            1100.0,
            "cac mode cu giu nguyen gioi han tam"
        );
        assert_eq!(
            config(VisibilityMode::All, 0.0).effective_max_distance(),
            0.0,
            "0 = khong gioi han"
        );
    }
}
