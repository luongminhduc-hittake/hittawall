use std::hash::Hash;

use egui::{Color32, DragValue, Event, Ui, Widget};

use crate::{cs2::key_codes::KeyCode, ui::color::Colors};

/// Fixed label column, so every control in a tab lines up.
const LABEL_WIDTH: f32 = 150.0;
/// Fixed width for numeric controls, so the digits line up too.
const VALUE_WIDTH: f32 = 72.0;

pub fn scroll(ui: &mut Ui, id: &str, add_content: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .id_salt(id)
        .show(ui, add_content);
}

pub fn checkbox(ui: &mut Ui, label: &str, value: &mut bool) -> bool {
    row(ui, label, |ui| ui.checkbox(value, "")).changed()
}

pub fn drag(ui: &mut Ui, label: &str, drag: DragValue) -> bool {
    row(ui, label, |ui| ui.add_sized([VALUE_WIDTH, 20.0], drag)).changed()
}

/// One group of controls. The only grouping device in the GUI: no `ui.separator`
/// anywhere.
pub fn section(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::group(ui.style())
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(title.to_uppercase())
                    .size(13.0)
                    .strong()
                    .color(Colors::SUBTEXT),
            );
            ui.add_space(4.0);
            body(ui);
        });
    ui.add_space(8.0);
}

/// Label first, control after, on one line.
pub fn row(
    ui: &mut Ui,
    label: &str,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    let column = label_column(ui, label);
    ui.horizontal(|ui| {
        ui.add_sized([column, 20.0], egui::Label::new(label));
        add(ui)
    })
    .inner
}

/// `LABEL_WIDTH` so the controls line up, but never narrower than the text: the
/// font is user-selectable, and a label cut mid-word is worse than a ragged
/// column.
fn label_column(ui: &Ui, label: &str) -> f32 {
    let font = ui.style().text_styles[&egui::TextStyle::Body].clone();
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE)
        .size()
        .x;
    LABEL_WIDTH.max(text + 2.0)
}

/// Like `row`, greyed out with the reason on hover while the value does nothing.
pub fn row_or_locked(
    ui: &mut Ui,
    live: bool,
    label: &str,
    reason: &str,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    let response = ui.add_enabled_ui(live, |ui| row(ui, label, add)).inner;
    if live {
        response
    } else {
        response.on_disabled_hover_text(reason)
    }
}

/// Small dim line that explains a mode. Not decoration.
pub fn section_hint(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(13.0).color(Colors::SUBTEXT));
}

/// A colour as one clickable swatch (hex + picker + copy) instead of r/g/b/a fields.
pub fn color_row(ui: &mut Ui, label: &str, color: &mut Color32, hint: Option<&str>) -> bool {
    let changed = row(ui, label, |ui| ui.color_edit_button_srgba(color)).changed();
    if let Some(hint) = hint {
        section_hint(ui, hint);
    }
    changed
}

/// Just the combo box, no label: wrap it in `row` or `row_or_locked`.
pub fn combo_widget<T: std::fmt::Display + strum::IntoEnumIterator + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    changed: &mut bool,
) -> egui::Response {
    egui::ComboBox::new(id, "")
        .selected_text(format!("{}", *value))
        .show_ui(ui, |ui| {
            for mode in T::iter() {
                let text = format!("{}", mode);
                if ui.selectable_value(value, mode, text).clicked() {
                    *changed = true;
                }
            }
        })
        .response
}

pub fn combo_box<T: std::fmt::Display + strum::IntoEnumIterator + PartialEq>(
    ui: &mut Ui,
    id: &str,
    label: &str,
    value: &mut T,
) -> bool {
    let mut changed = false;
    row(ui, label, |ui| combo_widget(ui, id, value, &mut changed));
    changed
}

pub fn keybind(ui: &mut Ui, id: &str, label: &str, keycode: &mut KeyCode) -> bool {
    row(ui, label, |ui| ui.add(Keybind::new(keycode, id))).changed()
}

pub struct Keybind<'gui> {
    keycode: &'gui mut KeyCode,
    id: egui::Id,
}

impl<'gui> Keybind<'gui> {
    pub fn new(keycode: &'gui mut KeyCode, id: impl std::fmt::Debug + Hash) -> Self {
        Self {
            keycode,
            id: egui::Id::unique(id),
        }
    }
}

impl<'gui> Widget for Keybind<'gui> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        let keybind_id = ui.make_persistent_id(self.id);

        // the owner slot outlives a frame (the button has to remember it waits
        // for a key); the per-pass flag below is what the shell reads
        let mut listening = capturing_keybind(ui.ctx()) == Some(keybind_id);

        let text = if listening {
            "...".to_string()
        } else {
            format!("{:?}", self.keycode)
        };

        let mut response = ui.button(text);

        if response.clicked() {
            listening = !listening;
        }

        if response.secondary_clicked() {
            listening = false;
        }

        if listening {
            let input = ui.input(|i| {
                for event in &i.events {
                    if let Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = event
                    {
                        if *key == egui::Key::F35 {
                            return KeyCode::from_egui_modifiers(*modifiers);
                        } else {
                            return KeyCode::from_egui(*key);
                        }
                    }

                    if let Event::PointerButton {
                        button,
                        pressed: true,
                        ..
                    } = event
                    {
                        return Some(KeyCode::from_egui_mouse(*button));
                    }
                }
                None
            });

            if let Some(input) = input {
                if input == KeyCode::Escape {
                    *self.keycode = KeyCode::None;
                    response.mark_changed();
                } else {
                    *self.keycode = input;
                    response.mark_changed();
                }
                listening = false;
            }
        }

        let ctx = ui.ctx();
        if listening {
            set_capturing_keybind(ctx, Some(keybind_id));
        } else if capturing_keybind(ctx) == Some(keybind_id) {
            set_capturing_keybind(ctx, None);
        }
        // published every pass on purpose: the shell clears the flag at the top
        // of each frame, so a button that stops being drawn cannot leave the
        // shell deaf to the tab keys
        set_keybind_capturing(ctx, capturing_keybind(ctx).is_some());

        response
    }
}

fn capturing_flag_id() -> egui::Id {
    // Id::unique is a deterministic hash of the source: same id every frame
    egui::Id::unique("keybind_capturing")
}

fn capturing_owner_id() -> egui::Id {
    egui::Id::unique("keybind_capturing_owner")
}

/// `true` while a `Keybind` waits for a key, so tab shortcuts stay quiet.
///
/// Published by the button during its own pass and cleared by the shell at the
/// top of every frame: the flag never outlives the button being on screen.
pub fn keybind_capturing(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(capturing_flag_id()).unwrap_or(false))
}

pub(crate) fn set_keybind_capturing(ctx: &egui::Context, capturing: bool) {
    ctx.data_mut(|data| data.insert_temp(capturing_flag_id(), capturing));
}

/// The shell calls this once per frame, before the widgets run.
pub(crate) fn clear_keybind_capturing(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<bool>(capturing_flag_id()));
}

/// The button that waits for a key, if any. It outlives a frame on purpose.
pub(crate) fn capturing_keybind(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.data(|data| {
        data.get_temp::<Option<egui::Id>>(capturing_owner_id())
            .flatten()
    })
}

pub(crate) fn set_capturing_keybind(ctx: &egui::Context, keybind: Option<egui::Id>) {
    ctx.data_mut(|data| data.insert_temp(capturing_owner_id(), keybind));
}

/// The shell is about to show another tab, which hides the button: a capture
/// nobody can see must not keep eating keys.
pub(crate) fn cancel_keybind_capture(ctx: &egui::Context) {
    set_capturing_keybind(ctx, None);
    clear_keybind_capturing(ctx);
}

pub fn open_url(url: &str) {
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

#[cfg(test)]
mod tests {
    use egui::DragValue;

    use crate::cs2::key_codes::KeyCode;

    use super::{
        Keybind, LABEL_WIDTH, VALUE_WIDTH, cancel_keybind_capture, clear_keybind_capturing, drag,
        keybind_capturing, label_column, row, row_or_locked, section, set_keybind_capturing,
    };

    /// one headless egui pass, enough to lay widgets out and read their rects
    fn headless(add: impl FnMut(&mut egui::Ui)) {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, add);
        // nothing paints in a test: drop the font atlas deltas on purpose
        output.textures_delta.clear();
    }

    #[test]
    fn rows_put_the_label_first_and_the_control_after_the_label_column() {
        let mut value = 5.0f32;
        let mut control_left = None;
        headless(|ui| {
            let response = row(ui, "Line width", |ui| ui.add(DragValue::new(&mut value)));
            control_left = Some(response.rect.left());
        });

        let left = control_left.expect("the row must be laid out");
        assert!(
            left >= LABEL_WIDTH,
            "control at {left} starts inside the {LABEL_WIDTH}pt label column"
        );
    }

    #[test]
    fn drag_rows_keep_the_label_column_and_the_fixed_value_width() {
        let mut value = 1.0f32;
        let mut row_width = 0.0;
        headless(|ui| {
            let left_before = ui.min_rect().left();
            drag(ui, "Line width", DragValue::new(&mut value));
            row_width = ui.min_rect().width();
            assert_eq!(left_before, ui.min_rect().left(), "the row must not shift");
        });

        assert!(
            row_width >= LABEL_WIDTH + VALUE_WIDTH,
            "row is {row_width}pt wide: the label column or the fixed value width is gone"
        );
    }

    /// Every label spec §4 puts in a row, so a label wider than the column is a bug
    /// (it would be cut with an ellipsis in the middle of a word).
    const SPEC_LABELS: [&str; 12] = [
        "Show friendlies",
        "Box (invisible)",
        "Skeleton colour",
        "Snapline colour",
        "Max distance",
        "Wall gap (u)",
        "Line width",
        "Radius gap",
        "Health bar",
        "Show overlay",
        "Debug overlay",
        "FPS cap",
    ];

    #[test]
    fn no_label_of_spec_4_is_narrower_than_its_text() {
        let ctx = egui::Context::default();
        // the app's own font and text sizes: the defaults measure differently
        crate::font::Font::JetBrainsMono.set(&ctx);
        ctx.style_mut_of(egui::Theme::Dark, |style| {
            crate::ui::window_context::gui_style(style, crate::ui::color::Colors::BLUE);
        });
        let mut too_tight = Vec::new();
        let mut short_label_column = 0.0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = ui.style().text_styles[&egui::TextStyle::Body].clone();
            for label in SPEC_LABELS {
                let text = ui
                    .painter()
                    .layout_no_wrap(label.to_owned(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x;
                let column = label_column(ui, label);
                if column < text {
                    too_tight.push(format!("{label:?} needs {text:.1}, got {column:.1}"));
                }
            }
            short_label_column = label_column(ui, "Font");
        });
        output.textures_delta.clear();

        assert!(
            too_tight.is_empty(),
            "labels would be cut mid-word: {}",
            too_tight.join(", ")
        );
        assert_eq!(
            short_label_column, LABEL_WIDTH,
            "short labels must still share one column, or the controls stop lining up"
        );
    }

    #[test]
    fn locked_rows_disable_the_control() {
        let mut value = 5.0f32;
        let mut locked = None;
        let mut live = None;
        headless(|ui| {
            let mut add = |ui: &mut egui::Ui| ui.add(DragValue::new(&mut value));
            locked = Some(
                row_or_locked(ui, false, "Line width", "only used behind walls", &mut add)
                    .enabled(),
            );
            live = Some(row_or_locked(ui, true, "Line width", "", &mut add).enabled());
        });

        assert_eq!(locked, Some(false), "a locked row must not be editable");
        assert_eq!(live, Some(true), "a live row must be editable");
    }

    #[test]
    fn a_section_draws_its_body_once() {
        let mut runs = 0;
        let mut body_width = 0.0;
        headless(|ui| {
            section(ui, "movement", |ui| {
                runs += 1;
                body_width = ui.available_width();
            });
        });

        assert_eq!(runs, 1, "the body runs exactly once");
        assert!(body_width > 0.0, "the body must get a usable width");
    }

    #[test]
    fn the_keybind_capturing_flag_round_trips() {
        let ctx = egui::Context::default();
        assert!(!keybind_capturing(&ctx), "nobody captures by default");
        set_keybind_capturing(&ctx, true);
        assert!(keybind_capturing(&ctx), "capturing must be visible");
        clear_keybind_capturing(&ctx);
        assert!(
            !keybind_capturing(&ctx),
            "the shell must be able to forget a stale flag"
        );
    }

    /// one pass with the given events; `add` decides what this pass draws
    fn pass(ctx: &egui::Context, events: Vec<egui::Event>, add: impl FnMut(&mut egui::Ui)) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 200.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, add);
        output.textures_delta.clear();
    }

    fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        }]
    }

    fn key_of(key: egui::Key) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }]
    }

    /// Click the keybind button, so it waits for a key.
    fn start_capture(ctx: &egui::Context, keycode: &mut KeyCode) -> egui::Pos2 {
        let mut rect = egui::Rect::NOTHING;
        pass(ctx, vec![], |ui| {
            rect = ui.add(Keybind::new(keycode, "hotkey")).rect;
        });
        let center = rect.center();
        pass(ctx, pointer(center, true), |ui| {
            ui.add(Keybind::new(keycode, "hotkey"));
        });
        pass(ctx, pointer(center, false), |ui| {
            ui.add(Keybind::new(keycode, "hotkey"));
        });
        center
    }

    #[test]
    fn a_capture_the_shell_cancels_does_not_come_back() {
        let ctx = egui::Context::default();
        let mut keycode = KeyCode::X;
        start_capture(&ctx, &mut keycode);
        assert!(
            keybind_capturing(&ctx),
            "clicking the keybind must start the capture"
        );

        // the shell moved to another tab: the button is no longer on screen
        cancel_keybind_capture(&ctx);
        assert!(!keybind_capturing(&ctx), "the shell cancelled the capture");

        pass(&ctx, key_of(egui::Key::W), |ui| {
            ui.add(Keybind::new(&mut keycode, "hotkey"));
        });
        assert!(
            !keybind_capturing(&ctx),
            "coming back to the tab must not re-arm the capture silently"
        );
        assert_eq!(
            keycode,
            KeyCode::X,
            "the key pressed after the cancel belongs to the shell, not the hotkey"
        );
    }

    #[test]
    fn the_widget_publishes_its_capture_every_pass() {
        let ctx = egui::Context::default();
        let mut keycode = KeyCode::X;
        start_capture(&ctx, &mut keycode);
        assert!(keybind_capturing(&ctx));

        // the shell drops the per-pass flag at the start of a frame; the button
        // is still on screen, so it must publish again
        clear_keybind_capturing(&ctx);
        assert!(!keybind_capturing(&ctx));
        pass(&ctx, vec![], |ui| {
            ui.add(Keybind::new(&mut keycode, "hotkey"));
        });
        assert!(
            keybind_capturing(&ctx),
            "a visible capturing button must keep the flag up"
        );
    }
}
