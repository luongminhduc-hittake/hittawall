use std::hash::Hash;

use egui::{CollapsingHeader, Color32, DragValue, Event, Sense, Ui, Widget};

use crate::{cs2::key_codes::KeyCode, ui::color::Colors};

/// Fixed label column, so every control in a tab lines up.
const LABEL_WIDTH: f32 = 110.0;
/// Fixed width for numeric controls, so the digits line up too.
const VALUE_WIDTH: f32 = 72.0;

pub fn collapsing_open(ui: &mut Ui, title: &str, add_body: impl FnOnce(&mut Ui)) {
    CollapsingHeader::new(title)
        .default_open(true)
        .show(ui, add_body);
}

pub fn scroll(ui: &mut Ui, id: &str, add_content: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .id_salt(id)
        .show(ui, add_content);
}

pub fn checkbox(ui: &mut Ui, label: &str, value: &mut bool) -> bool {
    ui.checkbox(value, label).changed()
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
    ui.horizontal(|ui| {
        ui.add_sized([LABEL_WIDTH, 20.0], egui::Label::new(label).truncate());
        add(ui)
    })
    .inner
}

/// Like `row`, greyed out with the reason on hover while the value does nothing.
pub fn row_or_locked(
    ui: &mut Ui,
    live: bool,
    reason: &str,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    let response = ui.add_enabled_ui(live, |ui| row(ui, "", add)).inner;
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

pub fn combo_box<T: std::fmt::Display + strum::IntoEnumIterator + PartialEq>(
    ui: &mut Ui,
    id: &str,
    label: &str,
    value: &mut T,
) -> bool {
    let mut changed = false;
    egui::ComboBox::new(id, label)
        .selected_text(format!("{}", *value))
        .show_ui(ui, |ui| {
            for mode in T::iter() {
                let text = format!("{}", mode);
                if ui.selectable_value(value, mode, text).clicked() {
                    changed = true;
                }
            }
        });
    changed
}

pub fn color_picker(ui: &mut Ui, label: &str, color: &mut Color32) -> bool {
    let [mut r, mut g, mut b, mut a] = color.to_srgba_unmultiplied();
    let res = ui
        .horizontal(|ui| {
            let (response, painter) =
                ui.allocate_painter(ui.spacing().interact_size, Sense::hover());
            painter.rect_filled(
                response.rect,
                ui.style().visuals.widgets.inactive.corner_radius,
                *color,
            );
            let mut res = ui.add(DragValue::new(&mut r).prefix("r: "));
            res = res.union(ui.add(DragValue::new(&mut g).prefix("g: ")));
            res = res.union(ui.add(DragValue::new(&mut b).prefix("b: ")));
            res = res.union(ui.add(DragValue::new(&mut a).prefix("a: ")));
            ui.label(label);
            res
        })
        .inner;

    let changed = res.changed();
    if changed {
        *color = Color32::from_rgba_unmultiplied(r, g, b, a);
    }

    changed
}

pub fn keybind(ui: &mut Ui, id: &str, label: &str, keycode: &mut KeyCode) -> bool {
    ui.horizontal(|ui| {
        let res = ui.add(Keybind::new(keycode, id));
        ui.label(label);
        res
    })
    .inner
    .changed()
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
        let listening_id = ui.make_persistent_id(self.id);

        let mut listening = {
            let ctx = ui.ctx();
            ctx.memory(|mem| mem.data.get_temp::<bool>(listening_id).unwrap_or(false))
        };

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
        set_keybind_capturing(ctx, listening);
        ctx.memory_mut(|mem| mem.data.insert_temp(listening_id, listening));

        response
    }
}

fn capturing_id() -> egui::Id {
    // Id::unique is a deterministic hash of the source: same id every frame
    egui::Id::unique("keybind_capturing")
}

/// `true` while a `Keybind` waits for a key, so tab shortcuts stay quiet.
pub fn keybind_capturing(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(capturing_id()).unwrap_or(false))
}

fn set_keybind_capturing(ctx: &egui::Context, listening: bool) {
    ctx.data_mut(|data| data.insert_temp(capturing_id(), listening));
}

pub fn open_url(url: &str) {
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

#[cfg(test)]
mod tests {
    use egui::DragValue;

    use super::{
        LABEL_WIDTH, VALUE_WIDTH, drag, keybind_capturing, row, row_or_locked, section,
        set_keybind_capturing,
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

    #[test]
    fn locked_rows_disable_the_control() {
        let mut value = 5.0f32;
        let mut locked = None;
        let mut live = None;
        headless(|ui| {
            let mut add = |ui: &mut egui::Ui| ui.add(DragValue::new(&mut value));
            locked = Some(row_or_locked(ui, false, "only used behind walls", &mut add).enabled());
            live = Some(row_or_locked(ui, true, "", &mut add).enabled());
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
        set_keybind_capturing(&ctx, false);
        assert!(
            !keybind_capturing(&ctx),
            "the flag must clear when it stops"
        );
    }
}
