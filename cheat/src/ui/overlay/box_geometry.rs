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
        let mut points = [Pos2::ZERO; CYLINDER_SAMPLES * 2];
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
                    world_to_screen(&player.collision_transform.transform_point3(local), data)?;
            }
        }
        let left = (0..SAMPLES).min_by(|a, b| {
            points[*a]
                .x
                .min(points[*a + SAMPLES].x)
                .partial_cmp(&points[*b].x.min(points[*b + SAMPLES].x))
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        let right = (0..SAMPLES).max_by(|a, b| {
            points[*a]
                .x
                .max(points[*a + SAMPLES].x)
                .partial_cmp(&points[*b].x.max(points[*b + SAMPLES].x))
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        Some(BoxCorners {
            tl: points[left + SAMPLES],
            tr: points[right + SAMPLES],
            bl: points[left],
            br: points[right],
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
