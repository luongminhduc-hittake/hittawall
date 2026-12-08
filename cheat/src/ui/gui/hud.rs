use egui::{DragValue, Ui};

use crate::ui::{
    app::AppState,
    gui::helpers::{checkbox, collapsing_open, combo_box, drag, scroll},
};

impl AppState {
    pub fn hud_settings(&mut self, ui: &mut Ui) {
        scroll(ui, "hud", |ui| {
            collapsing_open(ui, "Appearance", |ui| {
                if drag(
                    ui,
                    "Line Width",
                    DragValue::new(&mut self.config.hud.line_width)
                        .range(0.1..=8.0)
                        .speed(0.02)
                        .max_decimals(1),
                ) {
                    self.send_config_game();
                }

                if combo_box(ui, "font", "Font", &mut self.config.font) {
                    self.config.font.set(ui.ctx());
                    if let Some(ctx) = &self.overlay_egui {
                        self.config.font.set(ctx);
                    }
                    self.send_config_game();
                }
            });

            collapsing_open(ui, "Advanced", |ui| {
                if checkbox(ui, "Debug Overlay", &mut self.config.hud.debug) {
                    self.send_config_game();
                }

                if drag(
                    ui,
                    "FPS",
                    DragValue::new(&mut self.config.fps).range(30..=500),
                ) {
                    self.send_config_game();
                }
            });
        });
    }
}
