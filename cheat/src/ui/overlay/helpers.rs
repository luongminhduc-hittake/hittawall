use egui::Color32;

use crate::ui::app::AppState;

impl AppState {
    pub(super) fn health_color(&self, health: i32, max_health: i32, alpha: u8) -> Color32 {
        let max_health = max_health.max(1);
        let health = health.clamp(0, max_health);
        let percent = health as f32 / max_health as f32;

        let (r, g) = if percent <= 0.5 {
            let factor = percent * 2.0;
            (255, (255.0 * factor) as u8)
        } else {
            let factor = 1.0 - (percent - 0.5) * 2.0;
            ((255.0 * factor) as u8, 255)
        };

        Color32::from_rgba_unmultiplied(r, g, 0, alpha)
    }

    pub(super) fn alpha(color: Color32, alpha: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            (alpha.clamp(0.0, 1.0) * 255.0) as u8,
        )
    }
}
