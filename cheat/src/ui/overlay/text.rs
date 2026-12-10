use std::sync::Arc;

use egui::{Color32, FontId, Painter, Pos2, Vec2, epaint::Galley};
use shared::{Data, PlayerData};

use crate::ui::{app::AppState, color::Colors};

use super::box_geometry::BoxCorners;

/// Text size on screen before the distance curve.
const FONT_SIZE: f32 = 14.0;
/// The smallest it may get: below 9 pt the halo is most of what is left of the
/// glyph.
const MIN_FONT_SIZE: f32 = 9.0;
/// Room between the box and the labels, in points at full scale.
const GAP: f32 = 4.0;
/// The halo, not a drop shadow: epaint 0.37 has no glyph outline - `TextFormat`
/// carries a background fill, underline and strikethrough only
/// (`epaint-0.37.0/src/text/text_layout_types.rs`, `pub struct TextFormat`) - so
/// the same galley is painted around itself in this colour first, at
/// [`HALO_ALPHA`].
const HALO: Color32 = Color32::BLACK;
const HALO_ALPHA: f32 = 0.75;

impl AppState {
    /// Health, armor and money beside the box. Drawn for every mode that draws a
    /// box, behind-wall included: knowing who is behind the wall is the point.
    pub(super) fn player_text(
        &self,
        painter: &Painter,
        player: &PlayerData,
        data: &Data,
        corners: &BoxCorners,
        scale: f32,
        alpha: f32,
    ) {
        if !self.config.player.stats_text {
            return;
        }

        let font = FontId::proportional(font_size(scale));
        let lines: Vec<(Arc<Galley>, Color32)> = self
            .stat_lines(player, data)
            .into_iter()
            .map(|(text, color)| (painter.layout_no_wrap(text, font.clone(), color), color))
            .collect();

        let width = lines
            .iter()
            .map(|(galley, _)| galley.size().x)
            .fold(0.0, f32::max);
        let height: f32 = lines.iter().map(|(galley, _)| galley.size().y).sum();

        let window = egui::vec2(data.window_size.x, data.window_size.y);
        let Some(origin) = stats_origin(corners, egui::vec2(width, height), window) else {
            return;
        };

        let mut y = origin.y;
        for (galley, color) in lines {
            halo_text(
                painter,
                Pos2::new(origin.x, y),
                galley.clone(),
                Self::alpha(color, alpha),
                alpha,
            );
            y += galley.size().y;
        }
    }

    /// What the labels say. ASCII only: the overlay font is a subset without
    /// accents, and a name with one has come out as tofu before.
    fn stat_lines(&self, player: &PlayerData, data: &Data) -> Vec<(String, Color32)> {
        let mut lines = vec![(
            format!("{} HP", player.health),
            self.health_color(player.health, player.max_health, 255),
        )];
        if player.armor > 0 {
            lines.push((format!("{} AP", player.armor), Colors::BLUE));
        }
        // money for your own team only: an enemy's economy is not what a box is
        // for, and `data.players` holds the enemies
        if player.team.is_playing() && player.team == data.local_player.team {
            lines.push((format!("${}", player.money), Colors::GREEN));
        }
        lines
    }
}

/// The size the text is laid out at: the distance curve, floored and rounded to
/// a whole point.
///
/// Rounded on purpose. epaint keys its glyph atlas on the exact `f32` size
/// (`glyph_atlas.rs` hashes `px_scale_factor.to_bits()`), so a size that follows
/// the curve continuously misses the atlas for every player, every frame - all
/// the glyphs are rastered again and again, and a full atlas is cleared wholesale
/// when it runs out. Whole points bound it at [`MIN_FONT_SIZE`] to [`FONT_SIZE`]
/// entries instead, which is one atlas.
fn font_size(scale: f32) -> f32 {
    f32::max(FONT_SIZE * scale, MIN_FONT_SIZE).round()
}

/// Where the label block starts: right of the box, flipped to its left when the
/// window ends first, and `None` when it fits neither side - a block squeezed on
/// top of the box hides the box, which is the one thing it is there for.
///
/// Vertically it is clamped into the window instead: a label moved up or down
/// still sits beside the box and hides nothing.
fn stats_origin(corners: &BoxCorners, size: Vec2, window: Vec2) -> Option<Pos2> {
    if size.x > window.x || size.y > window.y {
        return None;
    }
    let right = corners.tr.x.max(corners.br.x) + GAP;
    let left = corners.tl.x.min(corners.bl.x) - GAP - size.x;
    let x = if right + size.x <= window.x {
        right
    } else if left >= 0.0 {
        left
    } else {
        return None;
    };
    let top = corners.tl.y.min(corners.tr.y);
    Some(Pos2::new(x, top.clamp(0.0, window.y - size.y)))
}

/// One text with the dark halo that makes it readable on a bright background:
/// eight copies around the centre in [`HALO`], then the text itself.
fn halo_text(painter: &Painter, pos: Pos2, galley: Arc<Galley>, color: Color32, alpha: f32) {
    // one clone for the eight copies, so the text itself is not cloned at all
    let halo = galley.clone();
    let reach = f32::max(halo.size().y * 0.1, 1.0);
    for (dx, dy) in [
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (-1.0, 0.0),
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
    ] {
        painter.galley_with_override_text_color(
            pos + egui::vec2(dx * reach, dy * reach),
            halo.clone(),
            AppState::alpha(HALO, alpha * HALO_ALPHA),
        );
    }
    painter.galley_with_override_text_color(pos, galley, color);
}

#[cfg(test)]
mod tests {
    use egui::vec2;
    use glam::{Mat4, Vec2, Vec3};
    use shared::{Data, PlayerData, Team};

    use super::{BoxCorners, FONT_SIZE, MIN_FONT_SIZE, font_size, stats_origin};
    use crate::ui::test_support::{Harness, painted_bounds, painted_texts};

    const WINDOW: f32 = 100.0;

    /// One player in the world, drawn by the whole overlay: the local player at
    /// the origin and the enemy box a little to the left of the middle.
    fn render(name: &str, player: PlayerData, team: Team) -> Vec<String> {
        let mut harness = Harness::new(name);
        {
            let data = harness.state.data.clone();
            let mut data = data.lock();
            *data = Data {
                esp_active: true,
                window_size: Vec2::splat(WINDOW),
                view_matrix: Mat4::IDENTITY,
                local_player: PlayerData {
                    team,
                    ..Default::default()
                },
                ..Default::default()
            };
            data.players.push(player);
        }
        let output = harness.frame(vec![], |state, ui| state.overlay(ui));
        painted_texts(&output)
    }

    /// Identity view matrix: one world metre is fifty pixels, and the collision
    /// transform carries the position, the way the game hands it over.
    fn player(x: f32, health: i32, money: i32) -> PlayerData {
        let position = Vec3::new(x, 0.0, 1.0);
        PlayerData {
            steam_id: 1,
            position,
            health,
            max_health: 100,
            money,
            team: Team::CT,
            collision_mins: Vec3::new(-0.1, -0.1, 0.0),
            collision_maxs: Vec3::new(0.1, 0.1, 0.2),
            collision_transform: Mat4::from_translation(position),
            ..Default::default()
        }
    }

    #[test]
    fn the_label_says_the_health_it_was_given() {
        let texts = render("stats-health", player(-0.3, 87, 0), Team::T);

        assert!(
            texts.iter().any(|text| text == "87 HP"),
            "nhan phai ghi dung mau con lai; painted: {texts:?}"
        );
    }

    #[test]
    fn the_money_is_only_shown_for_your_own_team() {
        let teammate = render("stats-money-team", player(-0.3, 100, 4321), Team::CT);
        assert!(
            teammate.iter().any(|text| text == "$4321"),
            "tien cua dong doi phai hien; painted: {teammate:?}"
        );

        let enemy = render("stats-money-enemy", player(-0.3, 100, 4321), Team::T);
        assert!(
            !enemy.iter().any(|text| text == "$4321"),
            "tien cua doi phuong khong hien; painted: {enemy:?}"
        );
        assert!(
            enemy.iter().any(|text| text == "100 HP"),
            "mau thi van hien cho moi nguoi; painted: {enemy:?}"
        );
    }

    /// The overlay font is a subset without accents: a name with one came out as
    /// tofu before, so nothing drawn here may leave ASCII.
    #[test]
    fn every_label_is_ascii() {
        let texts = render("stats-ascii", player(-0.3, 100, 800), Team::CT);

        assert!(!texts.is_empty(), "phai ve it nhat mot dong");
        for text in &texts {
            assert!(text.is_ascii(), "nhan {text:?} co ky tu ngoai ASCII");
        }
    }

    /// A block that does not fit the right of the box goes to its left rather
    /// than off the window.
    #[test]
    fn a_label_at_the_right_edge_moves_to_the_left_of_the_box() {
        let mut harness = Harness::new("stats-edge");
        {
            let data = harness.state.data.clone();
            let mut data = data.lock();
            *data = Data {
                esp_active: true,
                window_size: Vec2::splat(WINDOW),
                view_matrix: Mat4::IDENTITY,
                ..Default::default()
            };
            // box at screen x 93..100: there is no room on its right
            data.players.push(player(0.86, 100, 0));
        }
        let output = harness.frame(vec![], |state, ui| state.overlay(ui));

        let texts = painted_texts(&output);
        assert!(
            texts.iter().any(|text| text == "100 HP"),
            "nhan phai duoc ve o ben trai box; painted: {texts:?}"
        );
        let bounds = painted_bounds(&output);
        assert!(
            bounds.min.x >= 0.0
                && bounds.min.y >= 0.0
                && bounds.max.x <= WINDOW
                && bounds.max.y <= WINDOW,
            "khong duoc tran ra ngoai man hinh: {bounds:?}"
        );
    }

    #[test]
    fn the_toggle_off_paints_no_label() {
        let mut harness = Harness::new("stats-off");
        harness.state.config.player.stats_text = false;
        {
            let data = harness.state.data.clone();
            let mut data = data.lock();
            *data = Data {
                esp_active: true,
                window_size: Vec2::splat(WINDOW),
                view_matrix: Mat4::IDENTITY,
                ..Default::default()
            };
            data.players.push(player(-0.3, 100, 800));
        }
        let output = harness.frame(vec![], |state, ui| state.overlay(ui));

        assert!(
            painted_texts(&output).is_empty(),
            "tat Stats text thi khong ve dong nao: {:?}",
            painted_texts(&output)
        );
    }

    fn corners(left: f32, right: f32, top: f32, bottom: f32) -> BoxCorners {
        BoxCorners {
            tl: egui::pos2(left, top),
            tr: egui::pos2(right, top),
            bl: egui::pos2(left, bottom),
            br: egui::pos2(right, bottom),
        }
    }

    #[test]
    fn a_label_that_fits_nowhere_is_not_drawn() {
        assert_eq!(
            stats_origin(
                &corners(0.0, WINDOW, 0.0, 50.0),
                vec2(30.0, 20.0),
                vec2(WINDOW, WINDOW)
            ),
            None,
            "box chiem het chieu ngang thi khong con cho cho nhan"
        );
    }

    #[test]
    fn a_label_is_kept_inside_the_window_vertically() {
        let origin = stats_origin(
            &corners(10.0, 20.0, -30.0, 40.0),
            vec2(10.0, 20.0),
            vec2(WINDOW, WINDOW),
        )
        .expect("con cho ben phai box");

        assert_eq!(origin.x, 24.0, "nhan nam cach box mot khoang trong");
        assert_eq!(
            origin.y, 0.0,
            "nhan bi keo len tren cung, khong tran ra ngoai"
        );
    }

    /// A fractional size is a fresh entry in the glyph atlas for every player,
    /// every frame (see [`font_size`]): the layout may only ask for whole points.
    #[test]
    fn the_text_never_asks_the_atlas_for_a_fractional_size() {
        for step in 0..=200 {
            let scale = step as f32 / 200.0;
            let size = font_size(scale);

            assert_eq!(
                size.fract(),
                0.0,
                "scale {scale} asked for {size} pt, which the atlas cannot reuse"
            );
            assert!(
                (MIN_FONT_SIZE..=FONT_SIZE).contains(&size),
                "scale {scale} left the range: {size} pt"
            );
        }

        assert!(
            font_size(0.4) < font_size(1.0),
            "co theo esp_scale van phai con: {} khong nho hon {}",
            font_size(0.4),
            font_size(1.0)
        );
    }
}
