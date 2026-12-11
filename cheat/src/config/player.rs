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
    /// health, armor and money beside the box
    pub stats_text: bool,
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

/// Which esp controls the overlay actually reads for the current config.
/// One source for the GUI: `false` means "this value has no effect right now".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Availability {
    pub box_mode: bool,
    pub box_invisible_color: bool,
    pub health_bar: bool,
    pub armor_bar: bool,
    pub skeleton: bool,
    pub head_circle: bool,
    pub skeleton_color: bool,
    pub snaplines: bool,
    pub snapline_anchor: bool,
    pub snapline_color: bool,
    pub max_distance: bool,
    pub wall_gap: bool,
}

impl PlayerConfig {
    pub fn availability(&self) -> Availability {
        let behind_wall = self.visibility == VisibilityMode::BehindWall;
        let draws_box = self.draw_box != DrawMode::None;
        let draws_skeleton = self.draw_skeleton != DrawMode::None;
        let draws_snaplines = self.snaplines != SnaplineMode::None;

        Availability {
            box_mode: draws_box,
            box_invisible_color: self.draw_box == DrawMode::Color,
            health_bar: !behind_wall,
            armor_bar: !behind_wall,
            // behind-wall mode draws the skeleton too, but the head circle is
            // drawn by `fn skeleton` and only after it decides to draw: with
            // `draw_skeleton == None` both are dead, in every mode
            skeleton: true,
            head_circle: draws_skeleton,
            skeleton_color: draws_skeleton,
            snaplines: !behind_wall,
            snapline_anchor: draws_snaplines && !behind_wall,
            snapline_color: self.snaplines == SnaplineMode::Color && !behind_wall,
            max_distance: !behind_wall,
            wall_gap: behind_wall,
        }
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
            stats_text: true,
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
    fn behind_wall_leaves_the_box_the_skeleton_and_the_gap() {
        let available = PlayerConfig {
            visibility: VisibilityMode::BehindWall,
            ..Default::default()
        }
        .availability();
        assert!(!available.max_distance, "BehindWall ignores max_distance");
        assert!(
            available.wall_gap,
            "wall_gap only means anything in this mode"
        );
        assert!(!available.health_bar && !available.armor_bar);
        assert!(!available.snaplines);
        assert!(
            available.skeleton && available.head_circle && available.skeleton_color,
            "BehindWall draws the skeleton and the head circle, so those rows stay live"
        );
        assert!(available.box_mode);
    }

    #[test]
    fn behind_wall_locks_the_skeleton_colour_only_when_the_skeleton_is_off() {
        let off = PlayerConfig {
            visibility: VisibilityMode::BehindWall,
            draw_skeleton: DrawMode::None,
            ..Default::default()
        };
        assert!(
            !off.availability().skeleton_color,
            "no skeleton means no skeleton colour to pick"
        );

        let on = PlayerConfig {
            visibility: VisibilityMode::BehindWall,
            draw_skeleton: DrawMode::Color,
            ..Default::default()
        };
        assert!(
            on.availability().skeleton_color,
            "a coloured skeleton is drawn in this mode, so its colour is read"
        );
    }

    /// `fn skeleton` returns before the head circle when `Skeleton` is `None`,
    /// so the head circle is dead in every mode, not only behind a wall.
    #[test]
    fn the_head_circle_is_only_offered_while_the_skeleton_is_drawn() {
        for visibility in [
            VisibilityMode::All,
            VisibilityMode::VisibleOnly,
            VisibilityMode::InvisibleOnly,
            VisibilityMode::BehindWall,
        ] {
            let off = PlayerConfig {
                visibility: visibility.clone(),
                draw_skeleton: DrawMode::None,
                ..Default::default()
            };
            assert!(
                !off.availability().head_circle,
                "{visibility:?}: nothing draws the head circle when the skeleton is off"
            );
            assert!(
                off.availability().skeleton,
                "{visibility:?}: the skeleton row itself stays live - it is what turns the head circle back on"
            );
        }

        let on = PlayerConfig {
            draw_skeleton: DrawMode::Color,
            ..Default::default()
        };
        assert!(
            on.availability().head_circle,
            "a drawn skeleton draws the head circle, so the row is live"
        );
    }

    #[test]
    fn other_visibility_modes_keep_the_range_and_drop_the_gap() {
        for visibility in [
            VisibilityMode::All,
            VisibilityMode::VisibleOnly,
            VisibilityMode::InvisibleOnly,
        ] {
            let available = PlayerConfig {
                visibility: visibility.clone(),
                ..Default::default()
            }
            .availability();
            assert!(
                available.max_distance,
                "{visibility:?} still uses max_distance"
            );
            assert!(!available.wall_gap, "{visibility:?} does not use wall_gap");
            assert!(available.snaplines);
        }
    }

    #[test]
    fn colours_are_only_offered_where_the_overlay_reads_them() {
        let health = PlayerConfig {
            draw_box: DrawMode::Health,
            ..Default::default()
        };
        assert!(
            !health.availability().box_invisible_color,
            "Health only reads the alpha of box_visible"
        );
        assert!(health.availability().box_mode);

        let no_box = PlayerConfig {
            draw_box: DrawMode::None,
            ..Default::default()
        };
        assert!(!no_box.availability().box_mode);

        let color = PlayerConfig {
            draw_box: DrawMode::Color,
            ..Default::default()
        };
        assert!(color.availability().box_invisible_color);

        let no_skeleton = PlayerConfig {
            draw_skeleton: DrawMode::None,
            ..Default::default()
        };
        assert!(!no_skeleton.availability().skeleton_color);

        let color_snapline = PlayerConfig {
            snaplines: SnaplineMode::Color,
            ..Default::default()
        };
        assert!(color_snapline.availability().snapline_color);
        assert!(color_snapline.availability().snapline_anchor);

        for mode in [SnaplineMode::Health, SnaplineMode::Distance] {
            let config = PlayerConfig {
                snaplines: mode.clone(),
                ..Default::default()
            };
            assert!(
                !config.availability().snapline_color,
                "{mode:?} computes its own colour"
            );
        }

        let no_snapline = PlayerConfig {
            snaplines: SnaplineMode::None,
            ..Default::default()
        };
        assert!(!no_snapline.availability().snapline_anchor);
        assert!(!no_snapline.availability().snapline_color);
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
