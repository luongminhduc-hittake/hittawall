use egui::{Painter, Pos2, Stroke};
use shared::{Data, PlayerData};

use crate::{
    math::{CYLINDER_SAMPLES, world_to_screen},
    ui::app::AppState,
};

impl AppState {
    pub(super) fn projected_world_bounds(
        &self,
        player: &PlayerData,
        data: &Data,
    ) -> Option<BoxCorners> {
        let min = player.collision_mins;
        let max = player.collision_maxs;
        if !min.is_finite() || !max.is_finite() || min.cmpgt(max).any() || min == max {
            return None;
        }
        const SAMPLES: usize = CYLINDER_SAMPLES;
        let center = (min + max) * 0.5;
        let radius = 0.5 * (max.x - min.x).abs().max((max.y - min.y).abs());
        // samples that miss the window are dropped: an enemy standing in front
        // of the camera has most of his cylinder off screen, and losing the
        // whole box there is the one case where the esp is needed most
        let mut points = [None; CYLINDER_SAMPLES * 2];
        for layer in 0..2 {
            let z = if layer == 0 { min.z } else { max.z };
            for i in 0..SAMPLES {
                let angle = std::f32::consts::TAU * i as f32 / SAMPLES as f32;
                let local = glam::Vec3::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                    z,
                );
                points[layer * SAMPLES + i] =
                    world_to_screen(&player.collision_transform.transform_point3(local), data);
            }
        }
        let bottom = &points[..SAMPLES];
        let top = &points[SAMPLES..];
        // horizontal extent of the two rims at one angle, `None` when both miss
        let extent = |i: usize| -> Option<(f32, f32)> {
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            for point in [bottom[i], top[i]].into_iter().flatten() {
                min_x = min_x.min(point.x);
                max_x = max_x.max(point.x);
            }
            min_x.is_finite().then_some((min_x, max_x))
        };
        let left = (0..SAMPLES)
            .filter_map(|i| extent(i).map(|(min_x, _)| (i, min_x)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?
            .0;
        let right = (0..SAMPLES)
            .filter_map(|i| extent(i).map(|(_, max_x)| (i, max_x)))
            .max_by(|a, b| a.1.total_cmp(&b.1))?
            .0;
        // a rim with nothing on screen borrows the corner of the other one
        Some(BoxCorners {
            tl: top[left].or(bottom[left])?,
            tr: top[right].or(bottom[right])?,
            bl: bottom[left].or(top[left])?,
            br: bottom[right].or(top[right])?,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct BoxCorners {
    pub tl: Pos2,
    pub tr: Pos2,
    pub bl: Pos2,
    pub br: Pos2,
}

impl BoxCorners {
    pub fn draw_projected_gap(&self, painter: &Painter, stroke: Stroke) {
        let Self { tl, tr, bl, br } = *self;
        let width = (tr - tl).length();
        let height = (bl - tl).length();
        let gap = width.max(height) / 8.0;
        let corner = width.max(height) / 4.0 - 2.0;
        let mark = |point: Pos2, first: Pos2, second: Pos2| {
            painter.line(
                vec![
                    point + (first - point).normalized() * gap,
                    point,
                    point + (second - point).normalized() * corner,
                ],
                stroke,
            );
        };
        mark(tl, tr, bl);
        mark(tr, tl, br);
        mark(bl, br, tl);
        mark(br, bl, tr);
    }
}

#[cfg(test)]
mod tests {
    use glam::{Mat4, Vec2, Vec3};
    use shared::{Data, PlayerData};

    use crate::ui::test_support::Harness;

    // identity view matrix: one world metre is fifty screen pixels
    fn data() -> Data {
        Data {
            window_size: Vec2::new(100.0, 100.0),
            view_matrix: Mat4::IDENTITY,
            ..Default::default()
        }
    }

    fn player(radius: f32) -> PlayerData {
        PlayerData {
            collision_mins: Vec3::new(-radius, -radius, 0.0),
            collision_maxs: Vec3::new(radius, radius, 2.0),
            collision_transform: Mat4::IDENTITY,
            ..Default::default()
        }
    }

    #[test]
    fn an_enemy_half_off_screen_still_gets_a_box() {
        let harness = Harness::new("box-half-off");
        // 1.2 m radius puts the extreme samples outside the 100x100 window,
        // which is exactly the enemy standing in front of your nose
        let corners = harness
            .state
            .projected_world_bounds(&player(1.2), &data())
            .expect("enemy gan mep man hinh van phai co box");
        for corner in [corners.tl, corners.tr, corners.bl, corners.br] {
            assert!(
                (0.0..=100.0).contains(&corner.x) && (0.0..=100.0).contains(&corner.y),
                "goc box phai nam trong man hinh, duoc {corner:?}"
            );
        }
    }

    #[test]
    fn an_enemy_entirely_off_screen_gets_no_box() {
        let harness = Harness::new("box-all-off");
        assert!(
            harness
                .state
                .projected_world_bounds(&player(20.0), &data())
                .is_none(),
            "khong co diem nao tren man hinh thi khong ve gi"
        );
    }
}
