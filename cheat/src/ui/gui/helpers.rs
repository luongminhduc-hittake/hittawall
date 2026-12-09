use std::hash::Hash;

use egui::{Color32, DragValue, Event, Ui, Widget};

use crate::{cs2::key_codes::KeyCode, ui::color::Colors};

/// Fixed label column, so every control in a tab lines up.
const LABEL_WIDTH: f32 = 150.0;
/// Fixed width for numeric controls, so the digits line up too.
const VALUE_WIDTH: f32 = 72.0;
/// Distance between two rows. Owned by the row, not by the widget: a checkbox
/// and a combo have different heights, and letting that set the rhythm makes a
/// card look like it was assembled from parts.
pub(crate) const ROW_PITCH: f32 = 28.0;

/// One line of the grid inside a card: two settings side by side, so a tab of
/// twelve settings is six lines instead of twelve.
///
/// The line is owned by the card, not by a container the caller has to open: the
/// rows find it through [`LINES`], and the first row of a line takes the left
/// cell and the second one the right. Only a row that may not sit next to
/// another (`wide_row`) closes the line first: everything a row has to say is
/// written at the foot of the card (see [`notes`]), never under the row, so a
/// note can never be read as belonging to the setting beside it.
#[derive(Clone, Copy)]
struct Line {
    /// x of the card's left edge, and how wide one cell is
    left: f32,
    cell: f32,
    /// the y the open line starts at, and the deepest bottom reached on it
    top: f32,
    bottom: f32,
    /// the left cell is taken and the right one is still free
    open: bool,
}

impl Line {
    fn new(ui: &Ui) -> Self {
        // the gap between the cells is the one the layout already puts between
        // two widgets, so a line reads like the rest of the card
        let available = ui.available_rect_before_wrap();
        let cell = ((available.width() - ui.spacing().item_spacing.x) / 2.0).max(0.0);
        Self {
            left: available.left(),
            cell,
            top: available.top(),
            bottom: available.top(),
            open: false,
        }
    }

    /// x of the cell a row goes in.
    fn x(&self, ui: &Ui, right: bool) -> f32 {
        if right {
            self.left + self.cell + ui.spacing().item_spacing.x
        } else {
            self.left
        }
    }

    /// Is there room in one cell for a control this wide beside this label
    /// column? A label wider than the cell is not squeezed: the row takes the
    /// whole line instead, where the column can grow with the text.
    fn holds(&self, ui: &Ui, column: f32, needed: f32) -> bool {
        column + ui.spacing().item_spacing.x + needed <= self.cell
    }
}

thread_local! {
    /// The card whose body is being drawn, innermost last: a row looks its line
    /// up here. A stack and not one slot, so a card inside a card would keep its
    /// own lines. Empty outside a card, which is what keeps `row` usable on its
    /// own (the layout tests here draw single rows).
    static LINES: std::cell::RefCell<Vec<Line>> =
        const { std::cell::RefCell::new(Vec::new()) };

    /// What the dead rows of each card have to say, innermost last, as
    /// `(label, reason)`. A stack for the same reason as [`LINES`].
    static NOTES: std::cell::RefCell<Vec<Vec<(String, String)>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The open line of the innermost card, if there is one.
fn line() -> Option<Line> {
    LINES.with(|lines| lines.borrow().last().copied())
}

fn with_line<T>(change: impl FnOnce(&mut Line) -> T) -> Option<T> {
    LINES.with(|lines| lines.borrow_mut().last_mut().map(change))
}

/// Say why a row of this card is dead. Kept for the foot of the card instead of
/// being printed under the row: a note under the left cell of a line reads as a
/// note about the right one, and a row that prints something cannot be paired
/// with anything, while a row that stays quiet can.
///
/// A card always gives its rows a foot. A row drawn outside one has nowhere to
/// put its reason, and the reason is the only copy - a hover is not a place to
/// keep it, an overlay mouse may never pass over the control. So that case is
/// not silent: the reason goes under the row, the way it used to, and a debug
/// build refuses it outright, which is where the mistake is caught.
fn note(ui: &mut Ui, label: &str, reason: &str) {
    let collected = NOTES.with(|notes| match notes.borrow_mut().last_mut() {
        Some(notes) => {
            notes.push((label.to_owned(), reason.to_owned()));
            true
        }
        None => false,
    });
    if collected {
        return;
    }

    section_hint(ui, &format!("{label}: {reason}"));
    debug_assert!(
        false,
        "{label} is dead outside a card: every card writes the reason of its own rows, \
         so a dead row belongs inside `section`"
    );
}

/// The dead rows of this card, one line per reason: every name that does not
/// work, and the reason once instead of once per row.
///
/// Written at the foot of the card on purpose. The reason is still readable
/// without a hover (an overlay mouse may never pass over these controls at
/// all), and the rows it talks about keep their place in the grid.
fn notes(ui: &mut Ui, notes: Vec<(String, String)>) {
    // the order the rows were drawn in, so the names read down the card
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for (label, reason) in notes {
        match groups.iter().position(|(group, _)| *group == reason) {
            Some(index) => groups[index].1.push(label),
            None => groups.push((reason, vec![label])),
        }
    }
    for (reason, labels) in groups {
        section_hint(ui, &format!("{}: {reason}", labels.join(", ")));
    }
}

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
///
/// The card spans the width it is given: cards that shrink to their content leave
/// a ragged right edge and a dead strip down the side of a fixed-size window.
pub fn section(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    const INNER: f32 = 10.0;
    // the frame's own stroke is painted on top of the rect, so leave room for it
    let content_width = (ui.available_width() - INNER * 2.0 - 2.0).max(0.0);
    // a card may not start on a half-filled line of the card it sits in
    close_line(ui);
    egui::Frame::group(ui.style())
        // `Frame::group` paints no fill of its own: without this the card is a
        // stroke on the panel and the grouping is invisible
        .fill(Colors::BACKDROP)
        .inner_margin(INNER)
        .show(ui, |ui| {
            ui.set_min_width(content_width);
            if !title.is_empty() {
                ui.label(
                    egui::RichText::new(title.to_uppercase())
                        .size(13.0)
                        .strong()
                        .color(Colors::SUBTEXT),
                );
                ui.add_space(4.0);
            }
            // the card owns the lines its body fills, and closes the last one
            // itself: the card's height must include a line the body left open
            LINES.with(|lines| lines.borrow_mut().push(Line::new(ui)));
            NOTES.with(|notes| notes.borrow_mut().push(Vec::new()));
            body(ui);
            close_line(ui);
            // and it owns what its dead rows have to say: written once, here at
            // its foot, after every row and before the card's own border
            let dead = NOTES
                .with(|notes| notes.borrow_mut().pop())
                .unwrap_or_default();
            notes(ui, dead);
            LINES.with(|lines| lines.borrow_mut().pop());
        });
    ui.add_space(8.0);
}

/// A card with no heading, for the block whose name is already the tab name.
pub fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    section(ui, "", body);
}

/// Label first, control after, on one line. Two rows share a line when the card
/// has room for both, so a tab of settings does not have to be scrolled as much.
///
/// A row that would not fit a cell takes the whole line by itself; see
/// [`wide_row`] for the rows that say so on purpose.
pub fn row(
    ui: &mut Ui,
    label: &str,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    place(ui, label, VALUE_WIDTH, add, false, true)
}

/// A row that owns the whole line, whatever the card has room for.
///
/// The composite rows use it: a control wider than a cell (a keybind whose name
/// is as long as the keyboard, a text field). Nothing else does: a row with
/// something to say keeps its line and says it at the foot of the card, so it
/// still pairs with the row beside it.
pub fn wide_row(
    ui: &mut Ui,
    label: &str,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    place(ui, label, VALUE_WIDTH, add, true, true)
}

/// Put one row on the card: beside the row before it when both fit their cells,
/// on a line of its own when they do not.
fn place(
    ui: &mut Ui,
    label: &str,
    needed: f32,
    add: impl FnOnce(&mut Ui) -> egui::Response,
    whole: bool,
    live: bool,
) -> egui::Response {
    let column = label_column(ui, label);
    let slot = with_line(|line| {
        if whole || !line.holds(ui, column, needed) {
            return None;
        }
        let right = line.open;
        if !right {
            // the first cell of a line sets where the line starts
            line.top = ui.cursor().top();
            line.bottom = line.top;
            line.open = true;
        }
        Some((*line, right))
    })
    .flatten();

    match slot {
        Some((line, right)) => {
            let response = cell(ui, line, right, label, column, live, add);
            if right {
                // the second cell ends the line
                close_line(ui);
            }
            response
        }
        None => {
            close_line(ui);
            whole_line(ui, label, column, live, add)
        }
    }
}

/// Draw the row inside one cell of the open line, at the line's own y.
fn cell(
    ui: &mut Ui,
    line: Line,
    right: bool,
    label: &str,
    column: f32,
    live: bool,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    let x = line.x(ui, right);
    // as tall as the card has left: the cell measures itself by what it draws
    let bottom = ui
        .available_rect_before_wrap()
        .bottom()
        .max(line.top + ROW_PITCH);
    let rect = egui::Rect::from_min_max(egui::pos2(x, line.top), egui::pos2(x + line.cell, bottom));
    // a child, not a scope: the card's cursor stays on the line until the line
    // is closed, so the second cell can be put next to the first
    let mut cell = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let response = line_body(&mut cell, label, column, live, add).inner;
    let drawn = cell.min_rect().bottom();
    with_line(|line| line.bottom = line.bottom.max(drawn));
    response
}

/// A row on a line of its own, topped up to the pitch.
fn whole_line(
    ui: &mut Ui,
    label: &str,
    column: f32,
    live: bool,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    let drawn = line_body(ui, label, column, live, add);
    // top the row up to the pitch, spacing included
    let missing = ROW_PITCH - drawn.response.rect.height() - ui.spacing().item_spacing.y;
    if missing > 0.0 {
        ui.add_space(missing);
    }
    drawn.inner
}

/// Label first, control after, on one line.
///
/// The label is laid out left to right inside its fixed column, not centered in
/// it: a column of centered text has no straight left edge to scan down.
fn line_body(
    ui: &mut Ui,
    label: &str,
    column: f32,
    live: bool,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::InnerResponse<egui::Response> {
    ui.horizontal(|ui| {
        if !live {
            ui.disable();
        }
        // the caption is drawn at its natural width from the row's left edge, and
        // the rest of the column is filled with empty space: `add_sized` centers
        // the text in the column instead, which leaves no straight left edge
        let start = ui.cursor().left();
        ui.label(label);
        let used = ui.cursor().left() - start;
        if column > used {
            ui.add_space(column - used);
        }
        add(ui)
    })
}

/// Finish the open line: the card's cursor moves below the deepest cell on it,
/// one pitch down.
fn close_line(ui: &mut Ui) {
    let Some(line) = line().filter(|line| line.open) else {
        return;
    };
    // the pitch is folded into the line, so every row of the card is one pitch
    // from the row above it whatever the control's own height happens to be
    let used = (line.bottom - line.top).max(ROW_PITCH - ui.spacing().item_spacing.y);
    let right = line.x(ui, true) + line.cell;
    let line_rect = egui::Rect::from_min_max(
        egui::pos2(line.left, line.top),
        egui::pos2(right, line.top + used),
    );
    ui.advance_cursor_after_rect(line_rect);
    with_line(|line| line.open = false);
}

/// Start a fresh line. The blocks that draw by hand (a row of buttons, a list of
/// profiles) call this first: a half-filled line is still at the card's cursor,
/// and the block would land on top of the cell already on it.
pub fn own_line(ui: &mut Ui) {
    close_line(ui);
}

/// `LABEL_WIDTH` so the controls line up, but never narrower than the text: the
/// font is user-selectable, and a label cut mid-word is worse than a ragged
/// column.
fn label_column(ui: &Ui, label: &str) -> f32 {
    LABEL_WIDTH.max(text_width(ui, egui::TextStyle::Body, label) + 2.0)
}

/// How wide one string is in one of the style's text roles. The font is
/// user-selectable, so the width of a word is measured, never guessed.
fn text_width(ui: &Ui, style: egui::TextStyle, text: &str) -> f32 {
    let font = ui.style().text_styles[&style].clone();
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

/// How wide the dropdown showing this value really is: the word, the arrow, and
/// the padding and gaps the button puts around them.
///
/// `combo_width` is only a floor (egui gives the button `at_least` that, and the
/// button still gets wider with a long word), so the row reserves the wider of
/// the two. Rounded up on purpose: too wide costs the row a line of its own, too
/// narrow lets the dropdown stick out of its cell and eat the clicks of the
/// column beside it.
fn combo_width(ui: &Ui, value: &str) -> f32 {
    let spacing = ui.spacing();
    let text = text_width(ui, egui::TextStyle::Button, value);
    let chrome = spacing.icon_width + spacing.button_padding.x * 2.0 + spacing.item_spacing.x * 2.0;
    (spacing.combo_width + spacing.button_padding.x).max(text + chrome)
}

/// How wide the dropdown of this enum is: the widest value it can show, and
/// never less than `combo_width` - every row that draws a dropdown reserves it,
/// so the width the layout reasons about is the width the widget really takes.
fn combo_needed<T: std::fmt::Display + strum::IntoEnumIterator>(ui: &Ui) -> f32 {
    T::iter()
        .map(|mode| combo_width(ui, &format!("{mode}")))
        .fold(0.0, f32::max)
}

/// Like `row`, greyed out while the value does nothing.
///
/// The row keeps its place in the grid: the reason it is dead is collected with
/// the card's other notes (see [`notes`]) and printed once at its foot, so six
/// dead rows cost three lines and not twelve. The hover keeps saying it for the
/// row itself.
pub fn row_or_locked(
    ui: &mut Ui,
    live: bool,
    label: &str,
    reason: &str,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    locked_place(ui, live, label, reason, VALUE_WIDTH, add)
}

/// `row_or_locked` for a dropdown. A dropdown is at least `combo_width` wide
/// whatever it shows, so the row reserves that much and not the width of a
/// number field: the guard that decides whether two rows fit one line would
/// otherwise let the dropdown stick out of its cell, over the next column.
pub fn combo_box_or_locked<T: std::fmt::Display + strum::IntoEnumIterator + PartialEq>(
    ui: &mut Ui,
    live: bool,
    label: &str,
    reason: &str,
    id: &str,
    value: &mut T,
) -> bool {
    let mut changed = false;
    locked_place(ui, live, label, reason, combo_needed::<T>(ui), |ui| {
        combo_widget(ui, id, value, &mut changed)
    });
    changed
}

/// A row that is dead right now, drawn with the width its control needs.
fn locked_place(
    ui: &mut Ui,
    live: bool,
    label: &str,
    reason: &str,
    needed: f32,
    add: impl FnOnce(&mut Ui) -> egui::Response,
) -> egui::Response {
    // a dead row is laid out like a live one: the reason is not under it any
    // more, so nothing stops it from sharing its line
    let response = place(ui, label, needed, add, false, live);
    if live {
        return response;
    }
    note(ui, label, reason);
    response.on_disabled_hover_text(reason)
}

/// Small dim line that explains a mode. Not decoration.
///
/// It closes the line first: a note belongs under the row it explains, never
/// beside it.
pub fn section_hint(ui: &mut Ui, text: &str) {
    close_line(ui);
    ui.label(egui::RichText::new(text).size(13.0).color(Colors::SUBTEXT));
}

/// A single-line text input.
///
/// The one control that keeps a frame: a well of the same colour as the card it
/// sits on is not recognisable as something you can type into.
pub fn text_field(ui: &mut Ui, text: &mut String) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(text).desired_width(140.0).frame(
            egui::Frame::new()
                .fill(Colors::BASE)
                .stroke(egui::Stroke::new(1.0, Colors::SUBTEXT))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(6, 2)),
        ),
    )
}

/// A colour as one clickable swatch (hex + picker + copy) instead of r/g/b/a fields.
///
/// A `hint` about what the value means is collected with the card's notes and
/// printed at its foot, so the row can keep sharing its line.
pub fn color_row(ui: &mut Ui, label: &str, color: &mut Color32, hint: Option<&str>) -> bool {
    let changed = place(
        ui,
        label,
        VALUE_WIDTH,
        |ui| ui.color_edit_button_srgba(color),
        false,
        true,
    )
    .changed();
    if let Some(hint) = hint {
        note(ui, label, hint);
    }
    changed
}

/// Just the combo box, no label.
///
/// `row` and `row_or_locked` reserve the width of a value field (72pt), and a
/// dropdown is at least `combo_width` wide whatever it shows, so a row built by
/// hand around this widget needs a short label. Prefer [`combo_box`] and
/// [`combo_box_or_locked`]: they reserve the width the dropdown really takes.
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
    // a dropdown is as wide as its widest value: the ones too wide for a cell
    // take the whole line, because a value the user reads is not the place to
    // drop characters to save a line
    let mut changed = false;
    place(
        ui,
        label,
        combo_needed::<T>(ui),
        |ui| combo_widget(ui, id, value, &mut changed),
        false,
        true,
    );
    changed
}

/// The hotkey owns the whole line: a key name is as wide as the keyboard the
/// user has (`MouseWheelDown`), and it grows to "press a key" while it waits.
pub fn keybind(ui: &mut Ui, id: &str, label: &str, keycode: &mut KeyCode) -> bool {
    wide_row(ui, label, |ui| ui.add(Keybind::new(keycode, id))).changed()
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

        // monospace and a chip of its own: a keybinding is a value you can change,
        // not a checkbox you can tick, and the two must not share a shape
        let text = if listening {
            "press a key".to_string()
        } else {
            format!("{:?}", self.keycode)
        };

        // The frame is always on: a bare word is a caption, and nothing else in
        // this gui is a word you can click. At rest the chip is flat (the palette
        // gives `inactive` no border); a hover adds one; waiting for a key paints
        // the accent, so the three states are told apart by the surface and not
        // only by the text.
        let mut response = ui.add(
            egui::Button::new(egui::RichText::new(text).monospace())
                .frame(true)
                .selected(listening),
        );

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
        Keybind, LABEL_WIDTH, VALUE_WIDTH, cancel_keybind_capture, clear_keybind_capturing,
        combo_box_or_locked, combo_widget, drag, keybind_capturing, label_column, row,
        row_or_locked, section, set_keybind_capturing,
    };
    use crate::ui::{
        color::Colors,
        test_support::{
            painted_fill_rect, painted_rect_fills, painted_rect_strokes, painted_text_rect,
            painted_texts,
        },
    };

    /// The fill `section` paints under a card.
    fn card_fill() -> egui::Color32 {
        Colors::BACKDROP
    }

    /// one pass, keeping the painted shapes: these tests measure what is on screen
    fn painted(width: f32, add: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
        let ctx = egui::Context::default();
        ctx.style_mut_of(egui::Theme::Dark, |style| {
            crate::ui::window_context::gui_style(style, crate::ui::color::Colors::BLUE);
        });
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 400.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, add);
        output.textures_delta.clear();
        output
    }

    #[test]
    fn a_section_fills_the_width_it_is_given() {
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                ui.label("Box");
            });
        });

        let card =
            painted_fill_rect(&output, card_fill()).expect("the card must paint its own surface");
        assert!(
            card.min.x <= 1.0 && card.max.x >= 598.0,
            "the card spans {card:?}: it must fill the width it is given"
        );
    }

    /// The label sits in a fixed column; the text inside it must start at the
    /// column, or every row has a different left edge. Two columns now, so the
    /// straight edge is the one each column has.
    #[test]
    fn every_label_of_a_column_starts_at_the_same_x() {
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                row(ui, "Box", |ui| ui.checkbox(&mut true, ""));
                row(ui, "Box mode", |ui| ui.checkbox(&mut true, ""));
                row(ui, "Box (invisible)", |ui| ui.checkbox(&mut true, ""));
                row(ui, "Armor bar", |ui| ui.checkbox(&mut true, ""));
            });
        });

        let x = |label: &str| {
            painted_text_rect(&output, label)
                .unwrap_or_else(|| panic!("{label} must be painted"))
                .min
                .x
        };
        let (short, long) = (x("Box"), x("Box (invisible)"));
        assert!(
            (short - long).abs() < 1.0,
            "labels of one column start at {short:.1} and {long:.1}: the column centers its text"
        );
        let (right, next_line) = (x("Box mode"), x("Armor bar"));
        assert!(
            (right - next_line).abs() < 1.0,
            "labels of the second column start at {right:.1} and {next_line:.1}"
        );
        assert!(
            right > long,
            "the second column starts at {right:.1}, inside the first one at {long:.1}"
        );
    }

    /// Two settings share a line: same y, same height, second one to the right.
    /// This is the whole point of the change - half the lines to scroll through.
    #[test]
    fn two_settings_share_one_line() {
        let (mut left, mut right) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        let mut one = 1.0f32;
        let mut two = 2.0f32;
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                left = row(ui, "Line width", |ui| {
                    ui.add_sized([VALUE_WIDTH, 20.0], DragValue::new(&mut one))
                })
                .rect;
                right = row(ui, "Radius gap", |ui| {
                    ui.add_sized([VALUE_WIDTH, 20.0], DragValue::new(&mut two))
                })
                .rect;
            });
        });

        let y = |label: &str| {
            painted_text_rect(&output, label)
                .unwrap_or_else(|| panic!("{label} must be painted"))
                .min
                .y
        };
        assert!(
            (y("Line width") - y("Radius gap")).abs() < 0.5,
            "the two rows are at {:.1} and {:.1}: they must share one line",
            y("Line width"),
            y("Radius gap")
        );
        assert!(
            (left.min.y - right.min.y).abs() < 0.5 && (left.height() - right.height()).abs() < 0.5,
            "the two controls differ: {left:?} and {right:?}"
        );
        assert!(
            right.left() > left.left() + LABEL_WIDTH,
            "the second control is at {:.1}, beside the first at {:.1}",
            right.left(),
            left.left()
        );
    }

    /// The second column is a real column: its control takes the click, and the
    /// click does not fall on the control beside it.
    #[test]
    fn a_click_lands_on_the_control_of_the_second_cell() {
        let ctx = egui::Context::default();
        ctx.style_mut_of(egui::Theme::Dark, |style| {
            crate::ui::window_context::gui_style(style, crate::ui::color::Colors::BLUE);
        });
        let two_boxes = |events: Vec<egui::Event>, one: &mut bool, two: &mut bool| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    section(ui, "box", |ui| {
                        row(ui, "One", |ui| ui.checkbox(one, ""));
                        row(ui, "Two", |ui| ui.checkbox(two, ""));
                    });
                },
            );
            output.textures_delta.clear();
            output
        };

        let (mut one, mut two) = (true, true);
        let painted = two_boxes(vec![], &mut one, &mut two);
        let label = painted_text_rect(&painted, "Two").expect("the label of the second row");
        // the control of a row sits one label column right of its own label
        let target = egui::pos2(label.min.x + LABEL_WIDTH + 10.0, label.center().y);
        two_boxes(pointer(target, true), &mut one, &mut two);
        two_boxes(pointer(target, false), &mut one, &mut two);

        assert!(!two, "the click on the second column missed its checkbox");
        assert!(one, "the click on the second column reached the first one");
    }

    /// A control may not be pushed out of its own cell: the second column's
    /// label is where the first column's control has to stop.
    #[test]
    fn a_control_stays_inside_its_own_cell() {
        let (mut left, mut right) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        let mut one = 1.0f32;
        let mut two = 2.0f32;
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                left = row(ui, "Line width", |ui| {
                    ui.add_sized([VALUE_WIDTH, 20.0], DragValue::new(&mut one))
                })
                .rect;
                right = row(ui, "Radius gap", |ui| {
                    ui.add_sized([VALUE_WIDTH, 20.0], DragValue::new(&mut two))
                })
                .rect;
            });
        });

        let next_label = painted_text_rect(&output, "Radius gap")
            .expect("the second label")
            .min
            .x;
        let card = painted_fill_rect(&output, card_fill()).expect("the card");
        assert!(
            left.right() <= next_label,
            "the first control ends at {:.1}, on top of the second column at {next_label:.1}",
            left.right()
        );
        assert!(
            right.right() <= card.right(),
            "the second control ends at {:.1}, past the card at {:.1}",
            right.right(),
            card.right()
        );
    }

    /// A dropdown is at least `combo_width` (100pt) wide whatever it shows, so a
    /// long label may leave it no room in a cell: the row takes the whole line.
    /// The same label on a checkbox row still pairs, so the label alone is not
    /// what decides - the width the control reserves is.
    #[test]
    fn a_dropdown_row_is_not_squeezed_beside_another() {
        // long enough that a dropdown does not fit a cell any more, short enough
        // that a number field still does (the checkbox row below is the control)
        const LABEL: &str = "Snapline anchor";
        let mut mode = crate::config::player::BoxMode::Gap;

        let with_dropdown = painted(580.0, |ui| {
            section(ui, "box", |ui| {
                combo_box_or_locked(ui, true, LABEL, "", "box_mode", &mut mode);
                row(ui, "Armor bar", |ui| ui.checkbox(&mut true, ""));
            });
        });
        let with_checkbox = painted(580.0, |ui| {
            section(ui, "box", |ui| {
                row(ui, LABEL, |ui| ui.checkbox(&mut true, ""));
                row(ui, "Armor bar", |ui| ui.checkbox(&mut true, ""));
            });
        });
        let top = |output: &egui::FullOutput, label: &str| {
            painted_text_rect(output, label)
                .unwrap_or_else(|| panic!("{label} must be painted"))
                .min
                .y
        };

        assert!(
            (top(&with_checkbox, LABEL) - top(&with_checkbox, "Armor bar")).abs() < 0.5,
            "a checkbox row with this label must still share the line, or the label is the reason"
        );
        let (dropdown, next) = (top(&with_dropdown, LABEL), top(&with_dropdown, "Armor bar"));
        assert!(
            next > dropdown,
            "the dropdown row at {dropdown:.1} was paired with the row at {next:.1}: \
             the guard reserved 72pt instead of the dropdown's own width"
        );

        // and the dropdown stays inside the card it is drawn in
        let card = painted_fill_rect(&with_dropdown, card_fill()).expect("the card");
        let shown = painted_text_rect(&with_dropdown, "Gap").expect("the shown value");
        assert!(
            shown.max.x <= card.right(),
            "the dropdown ends at {:.1}, past the card at {:.1}",
            shown.max.x,
            card.right()
        );
    }

    /// A dropdown that does fit its cell stays inside it: the guard reserved the
    /// dropdown's real width, so the button ends before the next column starts.
    #[test]
    fn a_dropdown_that_fits_stays_inside_its_cell() {
        let mut mode = crate::config::player::BoxMode::Gap;
        let mut button = egui::Rect::NOTHING;
        let output = painted(580.0, |ui| {
            section(ui, "box", |ui| {
                let mut changed = false;
                button = row(ui, "Box mode", |ui| {
                    combo_widget(ui, "box_mode", &mut mode, &mut changed)
                })
                .rect;
                row(ui, "Armor bar", |ui| ui.checkbox(&mut true, ""));
            });
        });

        let next = painted_text_rect(&output, "Armor bar")
            .expect("the second column")
            .min
            .x;
        assert!(
            button.right() <= next,
            "the dropdown ends at {:.1}, over the second column at {next:.1}",
            button.right()
        );
    }

    /// A dead row is laid out like a live one, so the grid of a card does not
    /// break where a mode turns a row off: it pairs with the row beside it, and
    /// what it has to say is written once at the foot of the card.
    #[test]
    fn a_dead_row_pairs_and_says_why_at_the_foot_of_the_card() {
        let mut live = false;
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                row(ui, "Box", |ui| ui.checkbox(&mut live, ""));
                row_or_locked(ui, false, "Health bar", "not used here", |ui| {
                    ui.checkbox(&mut live, "")
                });
                row(ui, "Armor bar", |ui| ui.checkbox(&mut live, ""));
            });
        });
        let rect = |label: &str| {
            painted_text_rect(&output, label).unwrap_or_else(|| panic!("{label} must be painted"))
        };
        let (boxed, health, armor) = (rect("Box"), rect("Health bar"), rect("Armor bar"));
        let reason = rect("Health bar: not used here");

        assert!(
            (health.min.y - boxed.min.y).abs() < 0.5,
            "the dead row is at {:.1} and the row before it at {:.1}: they must share one line",
            health.min.y,
            boxed.min.y
        );
        assert!(
            health.min.x > boxed.max.x,
            "the dead row starts at {:.1}, over the row before it ending at {:.1}",
            health.min.x,
            boxed.max.x
        );
        assert!(
            reason.min.y > health.max.y && armor.min.y < reason.min.y,
            "the reason at {reason:?} must be under every row of the card, not after one of them"
        );
        let card = painted_fill_rect(&output, card_fill()).expect("the card");
        assert!(
            reason.max.y < card.max.y,
            "the reason ends at {:.1}, past the card's own border at {:.1}",
            reason.max.y,
            card.max.y
        );
    }

    /// A label wider than one cell is not squeezed into it: the row takes the
    /// whole line, where the column can grow with the text.
    #[test]
    fn a_label_wider_than_a_cell_takes_the_whole_line() {
        // wider than LABEL_WIDTH + a value, so no cell can hold it
        let long = "A label that is wider than half of the card is not squeezed";
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                row(ui, long, |ui| ui.checkbox(&mut true, ""));
                row(ui, "Armor bar", |ui| ui.checkbox(&mut true, ""));
            });
        });
        let label = painted_text_rect(&output, long).expect("the long label");
        let next = painted_text_rect(&output, "Armor bar").expect("the row after it");
        let card = painted_fill_rect(&output, card_fill()).expect("the card");

        assert!(
            next.min.y > label.max.y,
            "the long label was paired with the row after it"
        );
        assert!(
            label.max.x <= card.right(),
            "the label runs to {:.1}, past the card at {:.1}",
            label.max.x,
            card.right()
        );
    }

    /// A card whose rows are spaced by whatever the control happens to be tall
    /// reads as jitter; the rhythm must come from the line, not the widget. Two
    /// settings share a line, so the pitch is measured between lines.
    #[test]
    fn every_line_has_the_same_pitch() {
        let output = painted(600.0, |ui| {
            section(ui, "rhythm", |ui| {
                row(ui, "one", |ui| ui.checkbox(&mut true, ""));
                row(ui, "two", |ui| ui.add(DragValue::new(&mut 1.0f32)));
                row(ui, "three", |ui| ui.add(DragValue::new(&mut 2.0f32)));
                row(ui, "four", |ui| ui.checkbox(&mut true, ""));
                row(ui, "five", |ui| ui.add(DragValue::new(&mut 3.0f32)));
                row(ui, "six", |ui| ui.checkbox(&mut true, ""));
            });
        });
        let y = |label: &str| {
            painted_text_rect(&output, label)
                .unwrap_or_else(|| panic!("{label} must be painted"))
                .min
                .y
        };
        assert!(
            (y("one") - y("two")).abs() < 0.5 && (y("three") - y("four")).abs() < 0.5,
            "two settings of one line are at different heights"
        );
        let first = y("three") - y("one");
        let second = y("five") - y("three");
        assert!(
            (first - second).abs() < 0.5,
            "lines are {first} and {second} apart: the pitch depends on the control"
        );
    }

    /// The reason a row is dead is on screen, without a hover: an overlay mouse
    /// may never pass over the control at all. Written once for the whole card,
    /// with every name it covers, and never repeated row by row.
    #[test]
    fn a_dead_row_says_why_once_at_the_foot_of_the_card() {
        let mut value = false;
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                row_or_locked(ui, false, "Health bar", "not used here", |ui| {
                    ui.checkbox(&mut value, "")
                });
                row_or_locked(ui, false, "Armor bar", "not used here", |ui| {
                    ui.checkbox(&mut value, "")
                });
            });
        });
        let texts = painted_texts(&output);
        let note = "Health bar, Armor bar: not used here";
        assert_eq!(
            texts.iter().filter(|text| *text == note).count(),
            1,
            "one line must name both dead rows; painted: {texts:?}"
        );
        assert!(
            !texts.iter().any(|text| text == "not used here"),
            "the reason is repeated row by row instead of written once: {texts:?}"
        );
    }

    /// A card with nothing dead writes nothing: no note line, and no empty line
    /// where one would go.
    #[test]
    fn a_card_with_no_dead_row_writes_no_note() {
        let mut value = false;
        let output = painted(600.0, |ui| {
            section(ui, "box", |ui| {
                row(ui, "One", |ui| ui.checkbox(&mut value, ""));
                row(ui, "Two", |ui| ui.checkbox(&mut value, ""));
            });
        });
        let painted: Vec<String> = painted_texts(&output)
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect();
        assert_eq!(
            painted,
            vec!["BOX".to_owned(), "One".to_owned(), "Two".to_owned()],
            "a card with no dead row must paint its rows and nothing else"
        );
    }

    /// The card says it once, and the control still says it on a hover: the row
    /// the mouse rests on must answer for itself, not point at a list.
    #[test]
    fn a_dead_row_answers_a_hover_with_its_reason() {
        let ctx = egui::Context::default();
        ctx.style_mut_of(egui::Theme::Dark, |style| {
            crate::ui::window_context::gui_style(style, crate::ui::color::Colors::BLUE);
        });
        let mut value = false;
        let mut one_pass = |events: Vec<egui::Event>, at: f64| -> (egui::FullOutput, egui::Rect) {
            let mut control = egui::Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600.0, 400.0),
                    )),
                    time: Some(at),
                    events,
                    ..Default::default()
                },
                |ui| {
                    section(ui, "box", |ui| {
                        control = row_or_locked(ui, false, "Health bar", "not used here", |ui| {
                            ui.checkbox(&mut value, "")
                        })
                        .rect;
                    });
                },
            );
            output.textures_delta.clear();
            (output, control)
        };
        let reasons = |output: &egui::FullOutput| {
            painted_texts(output)
                .into_iter()
                .filter(|text| text.contains("not used here"))
                .count()
        };

        let (first, control) = one_pass(vec![], 0.0);
        assert_eq!(
            reasons(&first),
            1,
            "the card writes the reason once, and no tooltip before a hover"
        );

        // egui opens a tooltip only once the pointer has rested on the control
        // for `tooltip_delay`, so the passes below let the time run
        let target = control.center();
        one_pass(vec![egui::Event::PointerMoved(target)], 0.0);
        let mut rested = 0.0;
        let mut hovered = one_pass(vec![], rested).0;
        while reasons(&hovered) < 2 && rested < 2.0 {
            rested += 0.1;
            hovered = one_pass(vec![], rested).0;
        }
        assert_eq!(
            reasons(&hovered),
            2,
            "a hover must repeat the reason on the control itself; painted: {:?}",
            painted_texts(&hovered)
        );
    }

    #[test]
    fn a_keybind_waiting_for_a_key_says_so() {
        let mut keycode = KeyCode::X;
        let ctx = egui::Context::default();
        let screen = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 200.0),
            )),
            ..Default::default()
        };
        let mut rect = egui::Rect::NOTHING;
        let mut output = ctx.run_ui(screen(), |ui| {
            rect = ui.add(Keybind::new(&mut keycode, "hotkey-state")).rect;
        });
        output.textures_delta.clear();
        assert!(
            painted_texts(&output).iter().any(|text| text == "X"),
            "a key at rest shows the key name"
        );

        // a click registers on release, so the label changes on the next pass
        let center = rect.center();
        for pressed in [true, false] {
            let input = egui::RawInput {
                events: vec![egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                }],
                ..screen()
            };
            let mut _drawn = ctx.run_ui(input, |ui| {
                ui.add(Keybind::new(&mut keycode, "hotkey-state"));
            });
            _drawn.textures_delta.clear();
        }
        let mut output = ctx.run_ui(screen(), |ui| {
            ui.add(Keybind::new(&mut keycode, "hotkey-state"));
        });
        output.textures_delta.clear();

        let texts = painted_texts(&output);
        assert!(
            texts.iter().any(|text| text.contains("press")),
            "a capturing keybind must say it waits for a key; painted: {texts:?}"
        );
        assert!(
            keybind_capturing(&ctx),
            "the button must be waiting for a key, not just look like it"
        );
    }

    /// One pass of the hotkey button, with the given events and the pointer where
    /// the caller puts it. Returns the button's rect, the accent the style uses for
    /// a selected control, and what the pass painted.
    fn keybind_pass(
        ctx: &egui::Context,
        keycode: &mut KeyCode,
        events: Vec<egui::Event>,
    ) -> (egui::Rect, egui::Color32, egui::FullOutput) {
        let mut rect = egui::Rect::NOTHING;
        let mut accent = egui::Color32::PLACEHOLDER;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 200.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                rect = ui.add(Keybind::new(keycode, "hotkey-hover")).rect;
                accent = ui.visuals().selection.bg_fill;
            },
        );
        output.textures_delta.clear();
        (rect, accent, output)
    }

    /// A keybinding at rest is a control, not a caption: it owns a surface it does
    /// not share with a label, it answers a hover with a border, and waiting for a
    /// key does not wear the surface of a resting one.
    #[test]
    fn a_keybind_at_rest_looks_clickable() {
        let mut keycode = KeyCode::X;
        let ctx = egui::Context::default();
        let far_away = egui::pos2(2.0, 2.0);

        let (rect, accent, away) = keybind_pass(
            &ctx,
            &mut keycode,
            vec![egui::Event::PointerMoved(far_away)],
        );
        let rest = painted_rect_strokes(&away);
        assert!(
            rest.iter().all(|stroke| *stroke == egui::Stroke::NONE),
            "a resting keybind must not wear a border, got {rest:?}"
        );
        let resting_fills = painted_rect_fills(&away);
        assert!(
            resting_fills
                .iter()
                .any(|fill| *fill != egui::Color32::TRANSPARENT),
            "a resting keybind must own a surface, got {resting_fills:?}"
        );
        assert!(
            !resting_fills.contains(&accent),
            "a resting keybind must not look like it waits for a key, got {resting_fills:?}"
        );

        // the pointer on it: a border is the answer to a hover
        let (_, _, hovered) = keybind_pass(
            &ctx,
            &mut keycode,
            vec![egui::Event::PointerMoved(rect.center())],
        );
        let strokes = painted_rect_strokes(&hovered);
        assert!(
            strokes.iter().any(|stroke| stroke.width > 0.0),
            "hovering must change the button, got {strokes:?}"
        );

        // a click starts the capture: the button then says so with its surface too
        let click = |pressed| {
            vec![
                egui::Event::PointerMoved(rect.center()),
                egui::Event::PointerButton {
                    pos: rect.center(),
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                },
            ]
        };
        keybind_pass(&ctx, &mut keycode, click(true));
        keybind_pass(&ctx, &mut keycode, click(false));
        assert!(
            keybind_capturing(&ctx),
            "the button must be waiting for a key, not just look like it"
        );
        // the click is handled after the widget painted itself, so the capture
        // surface shows on the pass that follows
        let (_, _, waiting) = keybind_pass(
            &ctx,
            &mut keycode,
            vec![egui::Event::PointerMoved(rect.center())],
        );
        let waiting_fills = painted_rect_fills(&waiting);
        assert!(
            waiting_fills.contains(&accent),
            "waiting for a key must change the surface, got {waiting_fills:?}"
        );
    }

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
            // inside a card, the way every row of the app is drawn
            section(ui, "box", |ui| {
                let mut add = |ui: &mut egui::Ui| ui.add(DragValue::new(&mut value));
                locked = Some(
                    row_or_locked(ui, false, "Line width", "only used behind walls", &mut add)
                        .enabled(),
                );
                live = Some(row_or_locked(ui, true, "Line width", "", &mut add).enabled());
            });
        });

        assert_eq!(locked, Some(false), "a locked row must not be editable");
        assert_eq!(live, Some(true), "a live row must be editable");
    }

    /// A card is what writes the reason of a dead row. A dead row outside one has
    /// nowhere to put it, and the reason cannot be dropped on the floor: the
    /// debug build refuses it, so the mistake surfaces in the test run and not
    /// on the user's screen.
    #[test]
    #[should_panic(expected = "is dead outside a card")]
    fn a_dead_row_outside_a_card_is_refused() {
        let mut value = false;
        headless(|ui| {
            row_or_locked(ui, false, "Health bar", "not used here", |ui| {
                ui.checkbox(&mut value, "")
            });
        });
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
