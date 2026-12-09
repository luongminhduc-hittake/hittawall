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

mod appearance;
mod esp;
mod helpers;
mod profiles;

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
            Tab::Config => "Profiles",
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
            // the game is gone and this process is about to die: the last edit
            // must not die with it
            self.flush_config();
            std::process::exit(1);
        }
    }

    /// Write the config where it belongs. Takes `&self` on purpose: the
    /// send-failure path has no `&mut` left to give.
    fn flush_config(&self) {
        write_config(&self.config, &self.config_files.current);
    }

    pub fn save_now(&mut self) {
        self.flush_config();
        self.gui_state.dirty = false;
        self.gui_state.last_save = Some(Instant::now());
    }

    pub(crate) fn gui(&mut self, ui: &mut Ui) {
        ui.ctx().set_pixels_per_point(self.gui_state.display_scale);
        // the hotkey flag is published by the button during its own pass, so the
        // shell drops it here: a button that is no longer drawn must not keep
        // the tab keys hostage
        helpers::clear_keybind_capturing(ui.ctx());

        egui::Panel::left("sidebar")
            .exact_size(170.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(8.0);
                for tab in Tab::all() {
                    let label = format!("{}  {}", tab.index(), tab.label());
                    let selected = self.gui_state.current_tab == tab;
                    if ui
                        .add(egui::Button::selectable(selected, label).truncate())
                        .clicked()
                    {
                        self.switch_tab(ui.ctx(), tab);
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
                    ui.label(concat!("v", env!("CARGO_PKG_VERSION")));

                    let profile = self.config_files.current.file_name().map_or_else(
                        || "no profile".to_owned(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    ui.add(
                        egui::Label::new(egui::RichText::new(profile).color(Colors::SUBTEXT))
                            .truncate(),
                    );

                    let (overlay, overlay_color) = if self.overlay_enabled {
                        ("overlay: on", Colors::GREEN)
                    } else {
                        ("overlay: off", Colors::SUBTEXT)
                    };
                    ui.label(egui::RichText::new(overlay).color(overlay_color));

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
            Tab::Esp => self.esp_tab(ui),
            Tab::Appearance => self.appearance_tab(ui),
            Tab::Config => self.config_tab(ui),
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

        // after the widgets: the hotkey button publishes during its own pass,
        // and the tab keys must respect that in the same frame
        self.handle_shortcuts(ui.ctx());
    }

    /// Opening a tab is a natural break in the burst of edits, so it flushes
    /// instead of leaving the last change waiting for the throttle. One place,
    /// because the sidebar and the digits must behave the same.
    fn switch_tab(&mut self, ctx: &egui::Context, tab: Tab) {
        if self.gui_state.current_tab != tab {
            self.gui_state.current_tab = tab;
            // the button that was waiting for a key is on the tab we leave
            helpers::cancel_keybind_capture(ctx);
            self.save_now();
        }
    }

    /// The shell keys: a digit opens its tab, escape closes the top popup.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let Some(key) = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => Some(*key),
                _ => None,
            })
        }) else {
            return;
        };

        let shortcut = shortcut_for(
            key,
            ctx.egui_wants_keyboard_input(),
            helpers::keybind_capturing(ctx),
        );

        match shortcut {
            Some(Shortcut::Switch(tab)) => self.switch_tab(ctx, tab),
            Some(Shortcut::Dismiss) => {
                self.dismiss_top_popup();
            }
            None => {}
        }

        // the shell acts at the end of the pass, so ask for the pass that shows it
        ctx.request_repaint();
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

    use super::{Shortcut, Tab, helpers, shortcut_for};
    use crate::ui::test_support::Harness;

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

    fn key_event(key: Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }
    }

    fn key_press(key: Key) -> egui::Event {
        key_event(key, true)
    }

    /// egui marks a press as a repeat while the key is still down, so a test that
    /// presses the same key twice must let go in between, like a finger does.
    fn key_release(key: Key) -> egui::Event {
        key_event(key, false)
    }

    /// One complete keystroke: down on one frame, up on the next.
    fn press(harness: &mut Harness, key: Key) {
        harness.frame(vec![key_press(key)], |state, ui| state.gui(ui));
        harness.frame(vec![key_release(key)], |state, ui| state.gui(ui));
    }

    #[test]
    fn escape_closes_the_top_popup_and_never_the_app() {
        let mut harness = Harness::new("shell-escape");
        harness
            .state
            .popups
            .errors
            .push(crate::error::AppError::new(
                "test".to_owned(),
                "title".to_owned(),
                "message".to_owned(),
            ));
        harness.state.popups.debug = true;

        press(&mut harness, Key::Escape);
        assert!(
            harness.state.popups.errors.is_empty(),
            "escape closes the error on top first"
        );
        assert!(harness.state.popups.debug, "the debug warning comes second");

        press(&mut harness, Key::Escape);
        assert!(!harness.state.popups.debug, "second escape closes it");

        let tab = harness.state.gui_state.current_tab;
        press(&mut harness, Key::Escape);
        assert_eq!(
            harness.state.gui_state.current_tab, tab,
            "escape with nothing to close must do nothing"
        );
    }

    #[test]
    fn digits_switch_tabs_and_flush_the_config_to_disk() {
        let mut harness = Harness::new("shell-digits");
        let path = harness.state.config_files.current.clone();
        assert!(!path.exists(), "nothing on disk before the first frame");

        harness.frame(vec![key_press(Key::Num2)], |state, ui| state.gui(ui));
        assert_eq!(
            harness.state.gui_state.current_tab,
            Tab::Appearance,
            "2 opens the second tab"
        );
        assert!(
            path.exists(),
            "switching tabs must flush the config, not wait for the throttle"
        );
    }

    /// The window is 750 wide; the harness screen is the same width, so anything
    /// past it is off-screen in the real app too.
    /// The exit path (the game side is gone) has no `&mut` left, so the flush has
    /// to work from `&self`: this is the routine it runs before dying.
    #[test]
    fn the_flush_puts_the_config_in_memory_on_disk() {
        let mut harness = Harness::new("flush");
        harness.state.config.player.max_distance = 1234.0;

        harness.state.flush_config();

        let text = std::fs::read_to_string(&harness.state.config_files.current)
            .expect("the flush must write the profile");
        assert!(
            text.contains("1234"),
            "the file must hold the config in memory: {text}"
        );
    }

    #[test]
    fn a_stale_keybind_capture_flag_does_not_freeze_the_shell() {
        let mut harness = Harness::new("stale-capture");
        // keybind lives on the esp header only: on this tab nothing can re-publish
        harness.state.gui_state.current_tab = Tab::Appearance;
        helpers::set_keybind_capturing(&harness.ctx, true);

        press(&mut harness, Key::Num3);

        assert_eq!(
            harness.state.gui_state.current_tab,
            Tab::Config,
            "a flag left over from another frame must not eat the shell keys"
        );
        assert!(
            !helpers::keybind_capturing(&harness.ctx),
            "the shell must clear the flag every frame"
        );
    }

    fn click(harness: &mut Harness, pos: egui::Pos2) {
        let button = |pressed| {
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            }]
        };
        harness.frame(button(true), |state, ui| state.gui(ui));
        harness.frame(button(false), |state, ui| state.gui(ui));
    }

    /// The reviewer's case: the user clicks the hotkey button, then clicks another
    /// tab. The capture must die with the tab, or the next key becomes the hotkey.
    #[test]
    fn clicking_another_tab_drops_the_half_started_hotkey_capture() {
        let mut harness = Harness::new("capture-tab-click");
        helpers::set_capturing_keybind(&harness.ctx, Some(egui::Id::unique("esp_hotkey")));

        let output = harness.frame(vec![], |state, ui| state.gui(ui));
        let center = crate::ui::test_support::painted_text_rect(&output, "2  Appearance")
            .expect("the sidebar must show the second tab")
            .center();
        click(&mut harness, center);

        assert_eq!(
            harness.state.gui_state.current_tab,
            Tab::Appearance,
            "the click must open the tab, even with a hotkey capture pending"
        );
        assert_eq!(
            helpers::capturing_keybind(&harness.ctx),
            None,
            "a half-started hotkey capture must not follow the user to another tab"
        );
    }

    #[test]
    fn no_tab_paints_outside_the_window_width() {
        for tab in Tab::all() {
            let mut harness = Harness::new(&format!("width-{}", tab.index()));
            harness.state.gui_state.current_tab = tab;
            let output = harness.frame(vec![], |state, ui| state.gui(ui));
            let bounds = crate::ui::test_support::painted_bounds(&output);
            assert!(
                bounds.max.x <= 750.0,
                "{:?} paints to x = {:.1}, past the 750pt window",
                tab,
                bounds.max.x
            );
            assert!(bounds.min.x >= 0.0, "{tab:?} paints left of the window");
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
