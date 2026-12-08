use egui::{DragValue, Ui};

use crate::ui::{
    app::AppState,
    gui::helpers::{checkbox, collapsing_open, color_picker, combo_box, drag, keybind, scroll},
};

impl AppState {
    pub fn player_settings(&mut self, ui: &mut Ui) {
        scroll(ui, "player", |ui| {
            ui.columns(2, |cols| {
                let left = &mut cols[0];
                self.player_left(left);
                let right = &mut cols[1];
                self.player_right(right);
            });

            ui.collapsing("Colors", |ui| {
                if color_picker(
                    ui,
                    "Box (visible)",
                    &mut self.config.player.box_visible_color,
                ) {
                    self.send_config_game();
                }

                if color_picker(
                    ui,
                    "Box (invisible)",
                    &mut self.config.player.box_invisible_color,
                ) {
                    self.send_config_game();
                }

                if color_picker(ui, "Skeleton", &mut self.config.player.skeleton_color) {
                    self.send_config_game();
                }

                if color_picker(ui, "Tracers", &mut self.config.player.snapline_color) {
                    self.send_config_game();
                }
            });
        });
    }

    fn player_left(&mut self, ui: &mut Ui) {
        collapsing_open(ui, "Players", |ui| {
            if checkbox(ui, "Player", &mut self.config.player.enabled) {
                self.send_config_game();
            }

            if keybind(
                ui,
                "esp_hotkey",
                "ESP Hotkey",
                &mut self.config.player.esp_hotkey,
            ) {
                self.send_config_game();
            }

            if checkbox(
                ui,
                "Show Friendlies",
                &mut self.config.player.show_friendlies,
            ) {
                self.send_config_game();
            }

            if drag(
                ui,
                "Max distance (u)",
                DragValue::new(&mut self.config.player.max_distance)
                    .range(0.0..=8000.0)
                    .speed(10.0)
                    .suffix(" u"),
            ) {
                self.send_config_game();
            }

            if combo_box(ui, "draw_box", "Box", &mut self.config.player.draw_box) {
                self.send_config_game();
            }

            if combo_box(ui, "box_mode", "Box Mode", &mut self.config.player.box_mode) {
                self.send_config_game();
            }

            if combo_box(
                ui,
                "draw_skeleton",
                "Skeleton",
                &mut self.config.player.draw_skeleton,
            ) {
                self.send_config_game();
            }

            if checkbox(ui, "Head Circle", &mut self.config.player.head_circle) {
                self.send_config_game();
            }

            if combo_box(
                ui,
                "visibility",
                "Visibility",
                &mut self.config.player.visibility,
            ) {
                self.send_config_game();
            }

            if drag(
                ui,
                "Wall thickness (u)",
                DragValue::new(&mut self.config.player.wall_thickness)
                    .range(0.0..=512.0)
                    .speed(1.0)
                    .suffix(" u"),
            ) {
                self.send_config_game();
            }
        });

        ui.collapsing("Snaplines", |ui| {
            if combo_box(
                ui,
                "snapline_mode",
                "Mode",
                &mut self.config.player.snaplines,
            ) {
                self.send_config_game();
            }

            if combo_box(
                ui,
                "snapline_anchor",
                "Anchor",
                &mut self.config.player.snapline_anchor,
            ) {
                self.send_config_game();
            }

            if combo_box(
                ui,
                "snapline_target",
                "Target",
                &mut self.config.player.snapline_target,
            ) {
                self.send_config_game();
            }

            if drag(
                ui,
                "Radius Gap",
                DragValue::new(&mut self.config.player.snapline_radius_gap)
                    .range(0.0..=100.0)
                    .speed(0.02)
                    .max_decimals(1),
            ) {
                self.send_config_game();
            }
        });
    }

    fn player_right(&mut self, ui: &mut Ui) {
        collapsing_open(ui, "Info", |ui| {
            if ui
                .checkbox(&mut self.config.player.health_bar, "Health Bar")
                .changed()
            {
                self.send_config_game();
            }

            if ui
                .checkbox(&mut self.config.player.armor_bar, "Armor Bar")
                .changed()
            {
                self.send_config_game();
            }
        });
    }
}
