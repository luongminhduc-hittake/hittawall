use egui::{Button, Color32, DragValue, Ui};

use crate::{
    config::player::{PlayerConfig, SnaplineMode},
    ui::{
        app::AppState,
        color::{Colors, PRESETS, Preset, apply_accent},
        gui::helpers::{combo_box, drag, own_line, scroll, section, section_hint, wide_row},
    },
};

/// Writes the four esp colours from a preset and nothing else: the same click on
/// another preset must not touch modes.
pub fn apply_preset(player: &mut PlayerConfig, preset: &Preset) {
    player.box_visible_color = preset.box_visible;
    player.box_invisible_color = preset.box_invisible;
    player.skeleton_color = preset.skeleton;
    player.snapline_color = preset.snapline;
}

impl AppState {
    /// Set the accent everywhere it lives: the config and the ui style. One place,
    /// because a config and a style that disagree show the old colour.
    fn set_accent(&mut self, ctx: &egui::Context, color: Color32) {
        self.config.accent_color = color;
        apply_accent(ctx, color);
    }

    pub fn appearance_tab(&mut self, ui: &mut Ui) {
        scroll(ui, "appearance", |ui| {
            section(ui, "line", |ui| {
                if drag(
                    ui,
                    "Line width",
                    DragValue::new(&mut self.config.hud.line_width)
                        .range(0.1..=8.0)
                        .speed(0.02)
                        .max_decimals(1),
                ) {
                    self.send_config_game();
                }
            });

            section(ui, "text", |ui| {
                if combo_box(ui, "font", "Font", &mut self.config.font) {
                    self.config.font.set(ui.ctx());
                    if let Some(ctx) = &self.overlay_egui {
                        self.config.font.set(ctx);
                    }
                    self.send_config_game();
                }
            });

            section(ui, "ui", |ui| {
                let current = Colors::ACCENT_COLORS
                    .iter()
                    .find(|(_, color)| *color == self.config.accent_color)
                    .unwrap_or(&Colors::ACCENT_COLORS[5])
                    .0;
                let mut chosen = None;

                // a dropdown, not a number field: it owns the line, so no cell
                // guard has to guess how wide the colour names make it
                wide_row(ui, "Accent", |ui| {
                    egui::ComboBox::new("accent_color", "")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (name, color) in Colors::ACCENT_COLORS {
                                let picked = ui
                                    .add(
                                        Button::selectable(color == self.config.accent_color, name)
                                            .fill(color),
                                    )
                                    .clicked();
                                if picked {
                                    chosen = Some(color);
                                }
                            }
                        })
                        .response
                });

                if let Some(color) = chosen {
                    self.set_accent(ui.ctx(), color);
                    self.send_config_game();
                }
            });

            section(ui, "palette", |ui| {
                // the preset buttons draw themselves: they start a fresh line
                own_line(ui);
                ui.horizontal(|ui| {
                    for preset in PRESETS.iter() {
                        if ui.button(preset.name).clicked() {
                            apply_preset(&mut self.config.player, preset);
                            self.send_config_game();
                        }
                    }
                });
                section_hint(ui, "each set assigns the four esp colours only");
                if self.config.player.snaplines != SnaplineMode::None {
                    section_hint(
                        ui,
                        "snapline colour is overridden while Snaplines computes it",
                    );
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        config::player::{DrawMode, PlayerConfig},
        ui::{
            color::{Colors, PRESETS},
            gui::appearance::apply_preset,
            test_support::{Harness, painted_texts},
        },
    };

    const CONTROL_LABELS: [&str; 3] = ["Line width", "Font", "Accent"];

    #[test]
    fn choosing_an_accent_repaints_the_style() {
        let mut harness = Harness::new("accent-set");
        let ctx = harness.ctx.clone();

        harness.state.set_accent(&ctx, Colors::TEAL);

        assert_eq!(harness.state.config.accent_color, Colors::TEAL);
        assert_eq!(
            ctx.global_style().visuals.selection.bg_fill,
            Colors::TEAL,
            "the style must follow the config the moment the accent changes"
        );
    }

    #[test]
    fn every_appearance_control_and_preset_is_on_the_tab() {
        let mut harness = Harness::new("appearance");
        let output = harness.frame(vec![], |state, ui| state.appearance_tab(ui));
        let texts = painted_texts(&output);

        for label in CONTROL_LABELS {
            assert!(
                texts.iter().any(|text| text == label),
                "control {label:?} is missing; painted: {texts:?}"
            );
        }
        for preset in PRESETS.iter() {
            assert!(
                texts.iter().any(|text| text == preset.name),
                "preset {:?} has no button",
                preset.name
            );
        }
    }

    #[test]
    fn a_preset_writes_exactly_the_four_esp_colours() {
        let preset = PRESETS[1];
        let mut player = PlayerConfig::default();
        apply_preset(&mut player, &preset);

        assert_eq!(player.box_visible_color, preset.box_visible);
        assert_eq!(player.box_invisible_color, preset.box_invisible);
        assert_eq!(player.skeleton_color, preset.skeleton);
        assert_eq!(player.snapline_color, preset.snapline);
        assert_eq!(
            player.draw_box,
            DrawMode::Color,
            "a preset must not change modes"
        );
        assert_eq!(player.visibility, PlayerConfig::default().visibility);
    }
}
