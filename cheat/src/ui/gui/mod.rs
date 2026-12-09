use std::time::{Duration, Instant};

use egui::{Align, Ui};
use shared::Data;

use crate::{
    config::write_config,
    message::{GameMessage, GameStatus},
    ui::{
        app::{App, AppState},
        color::Colors,
        state::{SAVE_THROTTLE, should_flush},
        window_context::WindowContext,
    },
};

mod application;
mod config;
mod helpers;
mod hud;
mod player;

/// The three work tabs. The digit of a tab is the key that opens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Esp,
    Appearance,
    Config,
}

impl Tab {
    pub fn all() -> [Tab; 3] {
        [Tab::Esp, Tab::Appearance, Tab::Config]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Tab::Esp => "ESP",
            Tab::Appearance => "Appearance",
            Tab::Config => "Config",
        }
    }

    pub fn index(&self) -> usize {
        match self {
            Tab::Esp => 1,
            Tab::Appearance => 2,
            Tab::Config => 3,
        }
    }

    pub fn from_digit(digit: u8) -> Option<Tab> {
        Self::all().get(usize::from(digit).checked_sub(1)?).copied()
    }
}

/// What a key press means for the shell, once both "do not steal the key" gates
/// are checked. `Dismiss` closes the top popup; with no popup it does nothing
/// (closing the app is the window button, never a key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Switch(Tab),
    Dismiss,
}

pub fn shortcut_for(
    key: egui::Key,
    wants_keyboard_input: bool,
    capturing_keybind: bool,
) -> Option<Shortcut> {
    // the focused widget first, then the hotkey recorder: they own the keyboard
    if wants_keyboard_input || capturing_keybind {
        return None;
    }

    let digit = match key {
        egui::Key::Num1 => 1,
        egui::Key::Num2 => 2,
        egui::Key::Num3 => 3,
        egui::Key::Escape => return Some(Shortcut::Dismiss),
        _ => return None,
    };
    Tab::from_digit(digit).map(Shortcut::Switch)
}

impl AppState {
    /// Hand the config to the game right away, write it to disk at most every
    /// `SAVE_THROTTLE`. The places that must not lose the last change (leaving
    /// the app) call `save_now`.
    pub fn send_config_game(&mut self) {
        self.send_message_game(GameMessage::Config(Box::new(self.config.clone())));
        self.gui_state.dirty = true;
        let now = Instant::now();
        if should_flush(
            self.gui_state.dirty,
            self.gui_state.last_save,
            now,
            SAVE_THROTTLE,
        ) {
            self.save_now();
        }
    }

    pub fn send_message_game(&self, message: GameMessage) {
        if self.channel_game.send(message).is_err() {
            std::process::exit(1);
        }
    }

    pub fn save_now(&mut self) {
        write_config(&self.config, &self.config_files.current);
        self.gui_state.dirty = false;
        self.gui_state.last_save = Some(Instant::now());
    }

    pub(crate) fn gui(&mut self, ui: &mut Ui) {
        ui.ctx().set_pixels_per_point(self.gui_state.display_scale);
        egui::Panel::left("sidebar")
            .resizable(false)
            .show(ui, |ui| {
                for tab in Tab::all() {
                    ui.selectable_value(
                        &mut self.gui_state.current_tab,
                        tab,
                        format!("{}  {}", tab.index(), tab.label()),
                    );
                }

                ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
                    ui.label(concat!("v", env!("CARGO_PKG_VERSION")));

                    ui.label(egui::RichText::new(format!("{}", self.game_status)).color(
                        match self.game_status {
                            GameStatus::Working => Colors::GREEN,
                            GameStatus::NotStarted => Colors::YELLOW,
                        },
                    ));

                    let frame_avg = if self.frame_times.is_empty() {
                        0.0f32
                    } else {
                        let frame_sum =
                            self.frame_times.iter().sum::<Duration>().as_secs_f32() * 1000.0;
                        frame_sum / self.frame_times.len() as f32
                    };
                    ui.label(format!("{frame_avg:.1} ms"));
                });
            });

        egui::CentralPanel::default().show(ui, |ui| match self.gui_state.current_tab {
            // bridge until gui/esp.rs, appearance.rs and profiles.rs land
            Tab::Esp => self.player_settings(ui),
            Tab::Appearance | Tab::Config => self.hud_settings(ui),
        });

        self.render_error_popup(ui);

        if self.popups.debug {
            let mut close = false;
            egui::Window::new("Debug Mode Warning")
                .id(egui::Id::unique("debug_mode_warning_popup"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.label(egui::RichText::new("Debug mode is enabled").color(Colors::YELLOW));
                    ui.label("You should run it in release mode instead.");
                    ui.separator();
                    if ui.button("Continue").clicked() {
                        close = true;
                    }
                });
            if close {
                self.popups.debug = false;
            }
        }
    }

    fn render_error_popup(&mut self, ui: &mut Ui) {
        let Some(error) = self.popups.errors.first() else {
            return;
        };

        let mut dismiss = false;
        egui::Window::new(&error.title)
            .id(egui::Id::unique("error_popup"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .max_width(480.0)
            .show(ui.ctx(), |ui| {
                ui.label(&error.message);
                if let Some(details) = &error.details {
                    egui::CollapsingHeader::new("Details")
                        .id_salt(("error_details", &error.id))
                        .show(ui, |ui| {
                            ui.monospace(details);
                        });
                }
                if !error.fixes.is_empty() {
                    egui::CollapsingHeader::new("Suggestions")
                        .id_salt(("error_suggestions", &error.id))
                        .show(ui, |ui| {
                            for fix in &error.fixes {
                                ui.label(format!("\u{2022} {fix}"));
                            }
                        });
                }
                let remaining = self.popups.errors.len() - 1;
                ui.horizontal(|ui| {
                    if ui.button("Dismiss").clicked() {
                        dismiss = true;
                    }
                    if remaining > 0 {
                        ui.label(format!("{remaining} more"));
                    }
                });
            });
        if dismiss {
            self.popups.errors.remove(0);
        }
    }
}

impl App {
    pub(crate) fn update_overlay_window(overlay: &WindowContext, data: &Data) {
        use winit::dpi::PhysicalPosition;
        let position =
            PhysicalPosition::new(data.window_position.x as i32, data.window_position.y as i32);
        if !match overlay.window().outer_position() {
            Ok(pos) => pos == position,
            Err(_) => false,
        } {
            overlay.window().set_outer_position(position);
        }

        let size = winit::dpi::PhysicalSize::new(
            data.window_size.x.max(1.0) as u32,
            data.window_size.y.max(1.0) as u32,
        );
        if overlay.window().inner_size() != size {
            let _ = overlay.window().request_inner_size(size);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::Key;

    use super::{Shortcut, Tab, shortcut_for};

    #[test]
    fn digits_map_to_tabs_in_order() {
        assert_eq!(Tab::from_digit(1), Some(Tab::Esp));
        assert_eq!(Tab::from_digit(2), Some(Tab::Appearance));
        assert_eq!(Tab::from_digit(3), Some(Tab::Config));
        assert_eq!(Tab::from_digit(0), None);
        assert_eq!(Tab::from_digit(4), None);
    }

    #[test]
    fn every_tab_has_a_label_and_a_stable_index() {
        for (index, tab) in Tab::all().iter().enumerate() {
            assert_eq!(tab.index(), index + 1, "index must match the digit");
            assert!(!tab.label().is_empty());
        }
    }

    #[test]
    fn digits_pick_tabs_when_nothing_else_wants_the_keyboard() {
        assert_eq!(
            shortcut_for(Key::Num2, false, false),
            Some(Shortcut::Switch(Tab::Appearance))
        );
        assert_eq!(
            shortcut_for(Key::Num1, false, false),
            Some(Shortcut::Switch(Tab::Esp))
        );
        assert_eq!(
            shortcut_for(Key::Num3, false, false),
            Some(Shortcut::Switch(Tab::Config))
        );
    }

    #[test]
    fn a_focused_text_field_keeps_the_digits_and_the_escape() {
        for key in [Key::Num1, Key::Num2, Key::Num3, Key::Escape] {
            assert_eq!(
                shortcut_for(key, true, false),
                None,
                "{key:?} must reach the text field, not the shell"
            );
        }
    }

    #[test]
    fn a_keybind_being_recorded_keeps_every_key() {
        for key in [Key::Num1, Key::Num2, Key::Num3, Key::Escape] {
            assert_eq!(
                shortcut_for(key, false, true),
                None,
                "{key:?} belongs to the hotkey, not to the shell"
            );
        }
    }

    #[test]
    fn escape_asks_to_dismiss_and_other_keys_do_nothing() {
        assert_eq!(
            shortcut_for(Key::Escape, false, false),
            Some(Shortcut::Dismiss),
            "escape closes the top popup and must never close the app"
        );
        assert_eq!(shortcut_for(Key::A, false, false), None);
        assert_eq!(shortcut_for(Key::Num0, false, false), None);
    }
}
