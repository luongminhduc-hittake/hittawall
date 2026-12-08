use egui::{Painter, Ui};
use shared::Data;

use crate::ui::app::AppState;

mod box_geometry;
mod helpers;
mod hud;
mod player;

impl AppState {
    pub fn overlay(&mut self, ui: &mut Ui) {
        ui.ctx().set_pixels_per_point(1.0);
        let painter = ui.layer_painter(egui::LayerId::background());

        let data_arc = self.data.clone();
        let data_guard = data_arc.lock();
        let data = &*data_guard;

        self.draw_world(&painter, data);
        self.draw_hud(&painter, data);
    }

    fn draw_world(&self, painter: &Painter, data: &Data) {
        self.overlay_debug(painter, data);

        if data.esp_active {
            for player in &data.players {
                self.draw_player(painter, player, data);
            }
            if self.config.player.show_friendlies {
                for player in &data.friendlies {
                    self.draw_player(painter, player, data);
                }
            }
        }
    }

    fn draw_hud(&self, _painter: &Painter, _data: &Data) {}
}
