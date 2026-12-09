#![allow(unused)]
use std::sync::LazyLock;

use egui::Color32;
use serde::{Deserialize, Serialize};

/// Put `color` into the ui style. Every path that swaps the loaded config calls
/// this, so the accent on screen always belongs to the config in memory.
pub fn apply_accent(ctx: &egui::Context, color: Color32) {
    ctx.global_style_mut(|style| style.visuals.selection.bg_fill = color);
}

pub struct Colors;

impl Colors {
    pub const BACKDROP: Color32 = Color32::from_rgb(24, 24, 28);
    pub const BASE: Color32 = Color32::from_rgb(30, 30, 35);
    pub const HIGHLIGHT: Color32 = Color32::from_rgb(50, 50, 60);
    pub const SUBTEXT: Color32 = Color32::from_rgb(140, 140, 140);
    pub const TEXT: Color32 = Color32::from_rgb(255, 255, 255);
    pub const RED: Color32 = Color32::from_rgb(240, 100, 100);
    pub const ORANGE: Color32 = Color32::from_rgb(240, 140, 90);
    pub const YELLOW: Color32 = Color32::from_rgb(240, 200, 120);
    pub const GREEN: Color32 = Color32::from_rgb(160, 240, 130);
    pub const TEAL: Color32 = Color32::from_rgb(80, 200, 200);
    pub const BLUE: Color32 = Color32::from_rgb(100, 150, 240);
    pub const PURPLE: Color32 = Color32::from_rgb(180, 120, 240);

    pub const ACCENT_COLORS: [(&str, Color32); 7] = [
        ("Red", Self::RED),
        ("Orange", Self::ORANGE),
        ("Yellow", Self::YELLOW),
        ("Green", Self::GREEN),
        ("Teal", Self::TEAL),
        ("Blue", Self::BLUE),
        ("Purple", Self::PURPLE),
    ];
}

/// A whole esp colour scheme, one click per set. RGBA, unmultiplied.
#[derive(Clone, Copy)]
pub struct Preset {
    pub name: &'static str,
    pub box_visible: Color32,
    pub box_invisible: Color32,
    pub skeleton: Color32,
    pub snapline: Color32,
}

pub static PRESETS: LazyLock<[Preset; 3]> = LazyLock::new(|| {
    [
        Preset {
            name: "Default",
            box_visible: Color32::CYAN,
            box_invisible: Color32::RED,
            skeleton: Color32::WHITE,
            snapline: Color32::from_rgba_unmultiplied(128, 0, 128, 127),
        },
        Preset {
            name: "Muted",
            box_visible: Color32::from_rgba_unmultiplied(198, 214, 230, 190),
            box_invisible: Color32::from_rgba_unmultiplied(226, 178, 178, 150),
            skeleton: Color32::from_rgba_unmultiplied(222, 226, 232, 170),
            snapline: Color32::from_rgba_unmultiplied(170, 182, 196, 110),
        },
        Preset {
            name: "Amber",
            box_visible: Color32::from_rgba_unmultiplied(238, 190, 110, 210),
            box_invisible: Color32::from_rgba_unmultiplied(196, 120, 64, 150),
            skeleton: Color32::from_rgba_unmultiplied(232, 206, 164, 190),
            snapline: Color32::from_rgba_unmultiplied(214, 168, 96, 120),
        },
    ]
});

#[cfg(test)]
mod tests {
    use super::PRESETS;
    use crate::config::player::PlayerConfig;

    #[test]
    fn the_default_preset_matches_the_default_config() {
        let default = PlayerConfig::default();
        let preset = PRESETS[0];
        assert_eq!(preset.name, "Default");
        assert_eq!(preset.box_visible, default.box_visible_color);
        assert_eq!(preset.box_invisible, default.box_invisible_color);
        assert_eq!(preset.skeleton, default.skeleton_color);
        assert_eq!(preset.snapline, default.snapline_color);
    }

    #[test]
    fn presets_are_visually_distinct_and_never_invisible() {
        assert_eq!(PRESETS.len(), 3);
        for (index, first) in PRESETS.iter().enumerate() {
            for second in &PRESETS[index + 1..] {
                assert!(
                    first.box_visible != second.box_visible
                        || first.box_invisible != second.box_invisible
                        || first.skeleton != second.skeleton,
                    "{} and {} look the same",
                    first.name,
                    second.name
                );
            }
        }
        for preset in PRESETS.iter() {
            for color in [
                preset.box_visible,
                preset.box_invisible,
                preset.skeleton,
                preset.snapline,
            ] {
                assert!(
                    color.a() > 0,
                    "{} has a fully transparent colour",
                    preset.name
                );
            }
        }
    }
}
