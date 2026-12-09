use egui::{DragValue, Ui};

use crate::{
    config::player::DrawMode,
    ui::{
        app::AppState,
        gui::helpers::{
            card, checkbox, color_row, combo_box, combo_widget, keybind, row_or_locked, scroll,
            section, section_hint,
        },
    },
};

const BEHIND_WALL_ONLY: &str = "not used in behind-wall mode";
const ONLY_BEHIND_WALL: &str = "only used in behind-wall mode";
const ONLY_COLOR_BOX: &str = "only used when Box is Color";
const SOME_BOX: &str = "only used when Box is not None";
const ONLY_COLOR_SNAPLINES: &str = "only used when Snaplines is Color";
const SOME_SNAPLINES: &str = "only used when Snaplines is set";
const SOME_SKELETON: &str = "only used when Skeleton is not None";

impl AppState {
    /// The header row. Deliberately outside the scroll area: on/off, hotkey and
    /// friendlies stay reachable however long the tab gets.
    pub fn esp_header(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            if checkbox(ui, "Enabled", &mut self.config.player.enabled) {
                self.send_config_game();
            }
            if keybind(
                ui,
                "esp_hotkey",
                "Hotkey",
                &mut self.config.player.esp_hotkey,
            ) {
                self.send_config_game();
            }
            if checkbox(
                ui,
                "Show friendlies",
                &mut self.config.player.show_friendlies,
            ) {
                self.send_config_game();
            }
        });
    }

    pub fn esp_tab(&mut self, ui: &mut Ui) {
        self.esp_header(ui);
        scroll(ui, "esp", |ui| {
            let live = self.config.player.availability();

            section(ui, "box", |ui| {
                if combo_box(ui, "draw_box", "Box", &mut self.config.player.draw_box) {
                    self.send_config_game();
                }

                let mut changed = false;
                row_or_locked(ui, live.box_mode, "Box mode", SOME_BOX, |ui| {
                    combo_widget(
                        ui,
                        "box_mode",
                        &mut self.config.player.box_mode,
                        &mut changed,
                    )
                });
                if changed {
                    self.send_config_game();
                }

                if row_or_locked(ui, live.health_bar, "Health bar", BEHIND_WALL_ONLY, |ui| {
                    ui.checkbox(&mut self.config.player.health_bar, "")
                })
                .changed()
                {
                    self.send_config_game();
                }
                if row_or_locked(ui, live.armor_bar, "Armor bar", BEHIND_WALL_ONLY, |ui| {
                    ui.checkbox(&mut self.config.player.armor_bar, "")
                })
                .changed()
                {
                    self.send_config_game();
                }

                if color_row(
                    ui,
                    "Box (visible)",
                    &mut self.config.player.box_visible_color,
                    (!live.box_invisible_color).then_some("only its alpha is used here"),
                ) {
                    self.send_config_game();
                }
                if row_or_locked(
                    ui,
                    live.box_invisible_color,
                    "Box (invisible)",
                    ONLY_COLOR_BOX,
                    |ui| ui.color_edit_button_srgba(&mut self.config.player.box_invisible_color),
                )
                .changed()
                {
                    self.send_config_game();
                }
            });

            section(ui, "skeleton", |ui| {
                let mut changed = false;
                row_or_locked(ui, live.skeleton, "Skeleton", BEHIND_WALL_ONLY, |ui| {
                    combo_widget(
                        ui,
                        "draw_skeleton",
                        &mut self.config.player.draw_skeleton,
                        &mut changed,
                    )
                });
                if changed {
                    self.send_config_game();
                }

                if row_or_locked(
                    ui,
                    live.head_circle,
                    "Head circle",
                    BEHIND_WALL_ONLY,
                    |ui| ui.checkbox(&mut self.config.player.head_circle, ""),
                )
                .changed()
                {
                    self.send_config_game();
                }

                if row_or_locked(
                    ui,
                    live.skeleton_color,
                    "Skeleton colour",
                    SOME_SKELETON,
                    |ui| ui.color_edit_button_srgba(&mut self.config.player.skeleton_color),
                )
                .changed()
                {
                    self.send_config_game();
                }
                // same rule as the box colour: health mode computes the colour and
                // keeps only this alpha
                if live.skeleton_color && self.config.player.draw_skeleton == DrawMode::Health {
                    section_hint(ui, "only its alpha is used here");
                }
            });

            section(ui, "snaplines", |ui| {
                let mut changed = false;
                row_or_locked(ui, live.snaplines, "Snaplines", BEHIND_WALL_ONLY, |ui| {
                    combo_widget(
                        ui,
                        "snaplines",
                        &mut self.config.player.snaplines,
                        &mut changed,
                    )
                });
                if changed {
                    self.send_config_game();
                }

                let mut changed = false;
                row_or_locked(ui, live.snapline_anchor, "Anchor", SOME_SNAPLINES, |ui| {
                    combo_widget(
                        ui,
                        "snapline_anchor",
                        &mut self.config.player.snapline_anchor,
                        &mut changed,
                    )
                });
                if changed {
                    self.send_config_game();
                }

                let mut changed = false;
                row_or_locked(ui, live.snaplines, "Target", SOME_SNAPLINES, |ui| {
                    combo_widget(
                        ui,
                        "snapline_target",
                        &mut self.config.player.snapline_target,
                        &mut changed,
                    )
                });
                if changed {
                    self.send_config_game();
                }

                if row_or_locked(ui, live.snaplines, "Radius gap", SOME_SNAPLINES, |ui| {
                    ui.add(
                        DragValue::new(&mut self.config.player.snapline_radius_gap)
                            .range(0.0..=100.0)
                            .speed(0.02)
                            .max_decimals(1),
                    )
                })
                .changed()
                {
                    self.send_config_game();
                }

                if row_or_locked(
                    ui,
                    live.snapline_color,
                    "Snapline colour",
                    ONLY_COLOR_SNAPLINES,
                    |ui| ui.color_edit_button_srgba(&mut self.config.player.snapline_color),
                )
                .changed()
                {
                    self.send_config_game();
                }
            });

            section(ui, "filter", |ui| {
                if combo_box(
                    ui,
                    "visibility",
                    "Visibility",
                    &mut self.config.player.visibility,
                ) {
                    self.send_config_game();
                }

                if row_or_locked(
                    ui,
                    live.max_distance,
                    "Max distance",
                    BEHIND_WALL_ONLY,
                    |ui| {
                        ui.add(
                            DragValue::new(&mut self.config.player.max_distance)
                                .range(0.0..=8000.0)
                                .speed(10.0)
                                .suffix(" u"),
                        )
                    },
                )
                .changed()
                {
                    self.send_config_game();
                }

                if row_or_locked(ui, live.wall_gap, "Wall gap (u)", ONLY_BEHIND_WALL, |ui| {
                    ui.add(
                        DragValue::new(&mut self.config.player.wall_thickness)
                            .range(0.0..=512.0)
                            .speed(1.0)
                            .suffix(" u"),
                    )
                })
                .changed()
                {
                    self.send_config_game();
                }
                if live.wall_gap {
                    section_hint(ui, "behind-wall mode: only boxes are drawn, 0 = off");
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        config::player::VisibilityMode,
        ui::{
            gui::esp::BEHIND_WALL_ONLY,
            test_support::{Harness, painted_texts},
        },
    };

    /// Every control spec §4 puts in this tab. A dropped row must fail here.
    const CONTROL_LABELS: [&str; 20] = [
        "Enabled",
        "Hotkey",
        "Show friendlies",
        "Box",
        "Box mode",
        "Health bar",
        "Armor bar",
        "Box (visible)",
        "Box (invisible)",
        "Skeleton",
        "Head circle",
        "Skeleton colour",
        "Snaplines",
        "Anchor",
        "Target",
        "Radius gap",
        "Snapline colour",
        "Visibility",
        "Max distance",
        "Wall gap (u)",
    ];

    fn esp_texts(visibility: VisibilityMode) -> Vec<String> {
        let mut harness = Harness::new("esp");
        harness.state.config.player.visibility = visibility;
        let output = harness.frame(vec![], |state, ui| state.esp_tab(ui));
        painted_texts(&output)
    }

    fn esp_texts_with_skeleton(mode: crate::config::player::DrawMode) -> Vec<String> {
        let mut harness = Harness::new("esp-skeleton");
        harness.state.config.player.draw_skeleton = mode;
        let output = harness.frame(vec![], |state, ui| state.esp_tab(ui));
        painted_texts(&output)
    }

    /// The sidebar already says which tab this is; a heading that repeats it
    /// spends a line of a 450pt window saying nothing.
    #[test]
    fn the_first_card_does_not_repeat_the_tab_name() {
        let texts = esp_texts(VisibilityMode::All);
        assert!(
            !texts.iter().any(|text| text == "ESP"),
            "the tab name must not be repeated as a card title; painted: {texts:?}"
        );
    }

    /// In behind-wall mode most rows are dead: the reason has to be on screen,
    /// not only on hover.
    #[test]
    fn a_locked_row_says_why_without_a_hover() {
        let texts = esp_texts(VisibilityMode::BehindWall);
        assert!(
            texts.iter().any(|text| text == BEHIND_WALL_ONLY),
            "the locked rows must print their reason; painted: {texts:?}"
        );
    }

    #[test]
    fn every_control_of_spec_4_is_on_the_tab() {
        let texts = esp_texts(VisibilityMode::All);
        for label in CONTROL_LABELS {
            assert!(
                texts.iter().any(|text| text == label),
                "control {label:?} is missing; painted: {texts:?}"
            );
        }
    }

    /// Health mode reads only the alpha of the skeleton colour, the same way the
    /// box colour works, so the tab must say so.
    #[test]
    fn the_skeleton_colour_says_that_health_mode_only_takes_the_alpha() {
        let health = esp_texts_with_skeleton(crate::config::player::DrawMode::Health);
        assert!(
            health.iter().any(|text| text.contains("alpha")),
            "health mode must explain that only the alpha is used; painted: {health:?}"
        );

        let colour = esp_texts_with_skeleton(crate::config::player::DrawMode::Color);
        assert!(
            !colour.iter().any(|text| text.contains("alpha")),
            "the hint must not show when the whole colour is used; painted: {colour:?}"
        );
    }

    #[test]
    fn behind_wall_shows_its_own_controls_and_hint() {
        let texts = esp_texts(VisibilityMode::BehindWall);
        assert!(
            texts.iter().any(|text| text.contains("behind-wall")),
            "behind-wall mode must explain why most controls are locked"
        );
        assert!(
            texts.iter().any(|text| text.contains("0 = off")),
            "wall gap must say what 0 means"
        );

        // the locked rows print their own reason in every mode, so this looks
        // for the mode hint itself, which explains the whole tab
        let all = esp_texts(VisibilityMode::All);
        assert!(
            !all.iter().any(|text| text.contains("only boxes are drawn")),
            "the behind-wall mode hint must not show in other modes"
        );
    }
}
