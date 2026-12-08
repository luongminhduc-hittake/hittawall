use egui::Ui;

use crate::{
    config::application::write_app_config,
    ui::{
        app::AppState,
        gui::helpers::checkbox,
    },
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

impl AppState {
    pub fn application_settings(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.heading("hittawall");
            ui.label("author: avitrano");
            ui.label(format!("Version: v{VERSION}"));

            ui.separator();

            ui.separator();

            if checkbox(ui, "Show Overlay", &mut self.overlay_enabled) {
                self.config_files.app_config.overlay_enabled = self.overlay_enabled;
                write_app_config(&self.config_files.app_config);
            }
        });
    }
}
