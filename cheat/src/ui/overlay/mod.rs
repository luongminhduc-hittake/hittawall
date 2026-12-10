use egui::{Painter, Ui};
use glam::Vec3;
use shared::{Data, PlayerData};

use crate::ui::app::AppState;

mod box_geometry;
mod helpers;
mod hud;
mod player;
mod text;

impl AppState {
    pub fn overlay(&mut self, ui: &mut Ui) {
        ui.ctx().set_pixels_per_point(1.0);
        let painter = ui.layer_painter(egui::LayerId::background());

        let data_arc = self.data.clone();
        let data_guard = data_arc.lock();
        let data = &*data_guard;

        self.draw_world(&painter, data);
    }

    fn draw_world(&self, painter: &Painter, data: &Data) {
        self.overlay_debug(painter, data);

        if data.esp_active {
            // farthest first, so a near box is painted over a far one instead of
            // being cut by it
            for player in far_to_near(&data.players, data.local_player.position) {
                self.draw_player(painter, player, data);
            }
            if self.config.player.show_friendlies {
                for player in far_to_near(&data.friendlies, data.local_player.position) {
                    self.draw_player(painter, player, data);
                }
            }
        }
    }
}

/// The draw order: the player furthest from `eye` comes first.
fn far_to_near(players: &[PlayerData], eye: Vec3) -> Vec<&PlayerData> {
    let mut ordered: Vec<&PlayerData> = players.iter().collect();
    ordered.sort_by(|a, b| {
        eye.distance(b.position)
            .total_cmp(&eye.distance(a.position))
    });
    ordered
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use shared::{Data, PlayerData};

    use super::far_to_near;
    use crate::ui::test_support::Harness;

    fn player(steam_id: u64, x: f32) -> PlayerData {
        PlayerData {
            steam_id,
            position: Vec3::new(x, 0.0, 0.0),
            ..Default::default()
        }
    }

    #[test]
    fn the_furthest_player_is_painted_first() {
        let players = [
            player(1, 10.0),
            player(2, 40.0),
            player(3, 25.0),
            player(4, -20.0),
        ];

        let order: Vec<u64> = far_to_near(&players, Vec3::ZERO)
            .iter()
            .map(|player| player.steam_id)
            .collect();

        assert_eq!(
            order,
            vec![2, 3, 4, 1],
            "ve tu xa toi gan: nguoi gan phai de len nguoi xa"
        );
    }

    /// The overlay draws in this order, so a test of the order alone is not
    /// enough: the world loop has to use it.
    #[test]
    fn the_overlay_paints_the_far_player_before_the_near_one() {
        let mut harness = Harness::new("overlay-far-first");
        {
            let data = harness.state.data.clone();
            let mut data = data.lock();
            *data = Data {
                esp_active: true,
                window_size: glam::Vec2::new(100.0, 100.0),
                view_matrix: glam::Mat4::IDENTITY,
                ..Default::default()
            };
            // identity view matrix: one world metre is fifty pixels, so the
            // boxes at x -0.3 and 0.6 land inside the window and only the
            // distance from the local player separates them
            for (steam_id, x, health) in [(1, 0.6, 40), (2, -0.3, 100)] {
                let position = Vec3::new(x, 0.0, 1.0);
                data.players.push(PlayerData {
                    steam_id,
                    position,
                    health,
                    max_health: 100,
                    collision_mins: Vec3::new(-0.1, -0.1, 0.0),
                    collision_maxs: Vec3::new(0.1, 0.1, 0.2),
                    collision_transform: glam::Mat4::from_translation(position),
                    ..Default::default()
                });
            }
        }

        let output = harness.frame(vec![], |state, ui| state.overlay(ui));
        let texts = crate::ui::test_support::painted_texts(&output);
        let far = texts.iter().position(|text| text == "40 HP");
        let near = texts.iter().position(|text| text == "100 HP");
        assert!(
            matches!((far, near), (Some(far), Some(near)) if far < near),
            "the player at x 0.6 is the far one and must be painted first; painted: {texts:?}"
        );
    }
}
