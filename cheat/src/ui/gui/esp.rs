use egui::{DragValue, Ui};

use crate::{
    config::player::DrawMode,
    ui::{
        app::AppState,
        gui::helpers::{
            card, checkbox, color_row, combo_box, combo_box_or_locked, keybind, row_or_locked,
            scroll, section, section_hint,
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

                if combo_box_or_locked(
                    ui,
                    live.box_mode,
                    "Box mode",
                    SOME_BOX,
                    "box_mode",
                    &mut self.config.player.box_mode,
                ) {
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

                // health, armor and money beside the box. Live in every mode:
                // the behind-wall branch draws the box, so it draws this too.
                if checkbox(ui, "Stats text", &mut self.config.player.stats_text) {
                    self.send_config_game();
                }
            });

            section(ui, "skeleton", |ui| {
                if combo_box_or_locked(
                    ui,
                    live.skeleton,
                    "Skeleton",
                    BEHIND_WALL_ONLY,
                    "draw_skeleton",
                    &mut self.config.player.draw_skeleton,
                ) {
                    self.send_config_game();
                }

                if row_or_locked(ui, live.head_circle, "Head circle", SOME_SKELETON, |ui| {
                    ui.checkbox(&mut self.config.player.head_circle, "")
                })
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
                if combo_box_or_locked(
                    ui,
                    live.snaplines,
                    "Snaplines",
                    BEHIND_WALL_ONLY,
                    "snaplines",
                    &mut self.config.player.snaplines,
                ) {
                    self.send_config_game();
                }

                if combo_box_or_locked(
                    ui,
                    live.snapline_anchor,
                    "Anchor",
                    SOME_SNAPLINES,
                    "snapline_anchor",
                    &mut self.config.player.snapline_anchor,
                ) {
                    self.send_config_game();
                }

                if combo_box_or_locked(
                    ui,
                    live.snaplines,
                    "Target",
                    SOME_SNAPLINES,
                    "snapline_target",
                    &mut self.config.player.snapline_target,
                ) {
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
                    section_hint(
                        ui,
                        "behind-wall mode: box, skeleton, head circle and stats text only, 0 = off",
                    );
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
            color::Colors,
            gui::{SIDEBAR_WIDTH, esp::BEHIND_WALL_ONLY, helpers::ROW_PITCH},
            test_support::{Harness, painted_texts},
        },
    };

    /// Every control spec §4 puts in this tab. A dropped row must fail here.
    const CONTROL_LABELS: [&str; 21] = [
        "Enabled",
        "Hotkey",
        "Show friendlies",
        "Box",
        "Box mode",
        "Health bar",
        "Armor bar",
        "Box (visible)",
        "Box (invisible)",
        "Stats text",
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

    /// The style the app runs with: the harness draws in egui's defaults, and a
    /// layout test that measures text has to measure it at the right size.
    fn app_style(harness: &mut Harness) {
        harness.ctx.style_mut_of(egui::Theme::Dark, |style| {
            crate::ui::window_context::gui_style(style, crate::ui::color::Colors::BLUE);
        });
    }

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
            texts.iter().any(|text| text.contains(BEHIND_WALL_ONLY)),
            "the locked rows must print their reason; painted: {texts:?}"
        );
    }

    /// The settings painted in the panel, grouped by the line each one sits on.
    ///
    /// A line is one row of a card, and a row is one `ROW_PITCH` tall: the label
    /// and the control of a line are laid out inside that band (a checkbox and a
    /// dropdown do not put their text at the same height), while the row below
    /// starts a whole pitch further down. So half a pitch is what tells a line
    /// from its neighbour, and it is the pitch the cards are drawn with, not a
    /// number picked to fit this tab today.
    ///
    /// The panel starts where the sidebar ends. That width is the same constant
    /// the panel is built with, so a wider sidebar cannot smuggle its labels in.
    ///
    /// Notes and card titles are left out. They are painted dim (`SUBTEXT`) and
    /// they belong to the card, not to a line: a dead row that only shares its
    /// band with the note under it has not shared it with a setting.
    fn setting_lines(output: &egui::FullOutput) -> Vec<Vec<String>> {
        fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(egui::Rect, String, egui::Color32)>) {
            match shape {
                egui::epaint::Shape::Text(text) => {
                    let color = text
                        .galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.color)
                        .filter(|color| *color != egui::Color32::PLACEHOLDER)
                        .unwrap_or(text.fallback_color);
                    out.push((
                        shape.visual_bounding_rect(),
                        text.galley.text().to_owned(),
                        color,
                    ));
                }
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, out);
                    }
                }
                _ => {}
            }
        }

        let mut painted = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut painted);
        }
        painted.retain(|(rect, text, color)| {
            !text.is_empty() && rect.min.x >= SIDEBAR_WIDTH && *color != Colors::SUBTEXT
        });
        painted.sort_by(|a, b| a.0.min.y.total_cmp(&b.0.min.y));

        let mut lines: Vec<Vec<String>> = Vec::new();
        let mut top = f32::NEG_INFINITY;
        for (rect, text, _) in painted {
            if (rect.min.y - top).abs() > ROW_PITCH / 2.0 {
                lines.push(Vec::new());
                top = rect.min.y;
            }
            lines.last_mut().expect("a line was just pushed").push(text);
        }
        lines
    }

    /// What behind-wall mode turns off costs no extra line: the rows it leaves
    /// dead share their line with another control, and what they have to say is
    /// written once, at the foot of the card, under the rows it explains and
    /// inside the card.
    #[test]
    fn a_dead_row_never_costs_a_line_of_its_own() {
        let mut harness = Harness::new("esp-behind-wall-lines");
        app_style(&mut harness);
        harness.state.config.player.visibility = VisibilityMode::BehindWall;
        harness.state.gui_state.current_tab = crate::ui::gui::Tab::Esp;
        let output = harness.frame(vec![], |state, ui| state.gui(ui));
        let lines = setting_lines(&output);

        // the rows this mode really leaves dead, with the default config: the box
        // bars behind a wall, and the snapline rows of `Snaplines = None`. The
        // dropdowns (`Box`, `Skeleton`, `Snaplines`, ...) are as wide as their
        // widest value and keep their line in every mode, so they are not here
        // (the helpers prove that rule on its own), and the skeleton rows are
        // live because this mode draws the skeleton.
        for dead in [
            "Health bar",
            "Armor bar",
            "Radius gap",
            "Snapline colour",
            "Max distance",
        ] {
            let line = lines
                .iter()
                .find(|line| line.iter().any(|text| text == dead))
                .unwrap_or_else(|| panic!("{dead} must be painted"));
            assert!(line.len() > 1, "{dead} still owns its line: {line:?}");
        }

        let note = "Health bar, Armor bar: not used in behind-wall mode";
        let reason = crate::ui::test_support::painted_text_rect(&output, note)
            .expect("the reason of the two dead bars must be painted");
        let health = crate::ui::test_support::painted_text_rect(&output, "Health bar")
            .expect("the bar must be painted");
        let armor = crate::ui::test_support::painted_text_rect(&output, "Armor bar")
            .expect("the bar must be painted");
        let next_card = crate::ui::test_support::painted_text_rect(&output, "SKELETON")
            .expect("the skeleton card follows the box one");
        assert!(
            reason.min.y > health.max.y
                && reason.min.y > armor.max.y
                && reason.max.y < next_card.min.y,
            "the reason at {reason:?} must sit under the two rows and inside the box card"
        );
        let texts = crate::ui::test_support::painted_texts(&output);
        assert_eq!(
            texts.iter().filter(|text| *text == note).count(),
            1,
            "the reason must be written once for the two rows; painted: {texts:?}"
        );
        assert!(
            !texts.iter().any(|text| text == BEHIND_WALL_ONLY),
            "the reason is repeated row by row instead of written once: {texts:?}"
        );
    }

    /// The list of dead rows is worked out while the tab is drawn, not written
    /// down here: the same card says nothing when the mode leaves its rows live.
    #[test]
    fn the_reason_follows_the_mode_and_is_absent_when_nothing_is_dead() {
        let all = esp_texts(VisibilityMode::All);
        assert!(
            !all.iter().any(|text| text.contains("Health bar,")),
            "the box card has nothing dead in All mode, so it must write no note; \
             painted: {all:?}"
        );

        let behind_wall = esp_texts(VisibilityMode::BehindWall);
        assert!(
            behind_wall
                .iter()
                .any(|text| text.contains("Health bar, Armor bar")),
            "the same card must name both dead rows in behind-wall mode; \
             painted: {behind_wall:?}"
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

    /// Two settings per line: the point of the change. `Box` and `Box mode` are
    /// two rows, and they have to end up on one line, side by side.
    #[test]
    fn two_controls_share_one_line() {
        let mut harness = Harness::new("esp-two-columns");
        // through the shell and with the app's own style: the two columns are as
        // wide as the real window and the real font leave them
        app_style(&mut harness);
        harness.state.gui_state.current_tab = crate::ui::gui::Tab::Esp;
        let output = harness.frame(vec![], |state, ui| state.gui(ui));
        let rect = |label: &str| {
            crate::ui::test_support::painted_text_rect(&output, label)
                .unwrap_or_else(|| panic!("{label} must be painted"))
        };

        // two rows of the tab, side by side; the dropdown rows (`Box`, `Skeleton`)
        // are as wide as their widest value and own their line, so the pairs are
        // the ones a short control ends up next to
        for (left, right) in [
            ("Box mode", "Health bar"),
            ("Armor bar", "Box (visible)"),
            ("Head circle", "Skeleton colour"),
        ] {
            let (left, right) = (rect(left), rect(right));
            assert!(
                (left.min.y - right.min.y).abs() < 0.5,
                "two settings are at y {:.1} and {:.1}: they are on different lines",
                left.min.y,
                right.min.y
            );
            assert!(
                right.min.x > left.max.x,
                "the second setting starts at {:.1}, on top of the first one ending at {:.1}",
                right.min.x,
                left.max.x
            );
        }
    }

    /// A dropdown is as wide as its widest value, so the ones the user reads keep
    /// the line to themselves instead of pushing text into the next column.
    #[test]
    fn a_wide_dropdown_keeps_the_line_to_itself() {
        let mut harness = Harness::new("esp-two-columns-wide");
        app_style(&mut harness);
        harness.state.gui_state.current_tab = crate::ui::gui::Tab::Esp;
        let output = harness.frame(vec![], |state, ui| state.gui(ui));
        let rect = |label: &str| {
            crate::ui::test_support::painted_text_rect(&output, label)
                .unwrap_or_else(|| panic!("{label} must be painted"))
        };

        let (visibility, distance) = (rect("Visibility"), rect("Max distance"));
        assert!(
            distance.min.y > visibility.max.y,
            "Visibility (widest value InvisibleOnly) may not share a line with Max distance"
        );

        // the same rule for the hotkey: a key name is as long as the keyboard
        harness.state.config.player.esp_hotkey = crate::cs2::key_codes::KeyCode::MouseWheelDown;
        let output = harness.frame(vec![], |state, ui| state.gui(ui));
        let key = crate::ui::test_support::painted_text_rect(&output, "MouseWheelDown")
            .expect("the hotkey must be painted");
        let card =
            crate::ui::test_support::painted_fill_rect(&output, crate::ui::color::Colors::BACKDROP)
                .expect("the cards must paint");
        assert!(
            key.max.x <= card.right(),
            "the hotkey ends at {:.1}, past the card at {:.1}",
            key.max.x,
            card.right()
        );
        assert!(
            !crate::ui::test_support::painted_texts(&output).is_empty(),
            "the tab must paint something"
        );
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

    /// The head circle is drawn by the skeleton, and only after the skeleton has
    /// decided to draw at all: with `Skeleton = None` the row is dead in every
    /// mode, and the card has to say which row turns it back on.
    #[test]
    fn the_head_circle_row_is_locked_while_the_skeleton_is_off() {
        let off = esp_texts_with_skeleton(crate::config::player::DrawMode::None);
        assert!(
            off.iter().any(|text| text.contains("Head circle")
                && text.contains("only used when Skeleton is not None")),
            "the dead head circle must name the row that turns it back on; painted: {off:?}"
        );

        let on = esp_texts_with_skeleton(crate::config::player::DrawMode::Color);
        assert!(
            !on.iter()
                .any(|text| text != "Head circle" && text.contains("Head circle")),
            "a drawn skeleton leaves nothing dead in that card; painted: {on:?}"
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
        assert!(
            texts
                .iter()
                .any(|text| text.contains("box, skeleton, head circle and stats text only")),
            "behind-wall draws the box, the skeleton, the head circle and the stats text, \
             so the hint must say so; painted: {texts:?}"
        );

        // every card writes its own note at its foot, so this looks for the mode
        // hint itself, which explains the whole tab
        let all = esp_texts(VisibilityMode::All);
        assert!(
            !all.iter().any(|text| text.contains("stats text only")),
            "the behind-wall mode hint must not show in other modes"
        );

        assert!(
            !texts
                .iter()
                .any(|text| text.contains("Skeleton, Head circle: not used")),
            "the skeleton card draws both of those rows in this mode, so its note \
             must not call them dead; painted: {texts:?}"
        );
    }
}
