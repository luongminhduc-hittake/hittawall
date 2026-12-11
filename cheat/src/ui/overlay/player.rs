use egui::{Color32, Painter, Pos2, Stroke};
use shared::{Bones, Data, PlayerData};

use crate::{
    config::player::{
        BoxMode, DrawMode, SnaplineAnchor, SnaplineMode, SnaplineTarget, VisibilityMode,
    },
    math::{clip_depth, esp_scale, fov_scale, world_to_screen, world_to_screen_normalized},
    ui::app::AppState,
};

/// How small a box, a bar or a label may get: the floor of the size curve.
const ESP_SCALE_FLOOR: f32 = 0.4;
/// The skeleton's own floor: a bone line thinner than this disappears.
const SKELETON_SCALE_FLOOR: f32 = 0.25;

impl AppState {
    pub fn draw_player(&self, painter: &Painter, player: &PlayerData, data: &Data) {
        match self.config.player.visibility {
            VisibilityMode::InvisibleOnly if player.visible => {
                return;
            }
            VisibilityMode::BehindWall
                if !self.config.player.behind_wall_shown(player.wall_layers) =>
            {
                return;
            }
            _ => {}
        }

        if self.config.player.visibility == VisibilityMode::BehindWall {
            self.player_box(painter, player, data, Some(1.0), false);
            self.skeleton(painter, player, data, Some(1.0));
            return;
        }

        let visible_only = self.config.player.visibility == VisibilityMode::VisibleOnly;
        if !visible_only || player.visible {
            self.player_box(painter, player, data, Some(1.0), true);
            self.player_tracers(painter, player, data, Some(1.0));
        }
        self.skeleton(painter, player, data, Some(1.0));
    }

    fn player_box(
        &self,
        painter: &Painter,
        player: &PlayerData,
        data: &Data,
        alpha: Option<f32>,
        bars: bool,
    ) {
        let alpha = match alpha {
            Some(alpha) => alpha.clamp(0.0, 1.0),
            None => 1.0,
        };

        // osiris sizes the esp from the clip depth, not from the straight line
        // distance: see `math::esp_scale`
        let scale = esp_scale(
            clip_depth(&player.position, data),
            fov_scale(data),
            ESP_SCALE_FLOOR,
        );
        let line_width = self.config.hud.line_width * scale;

        let health_color = self.health_color(
            player.health,
            player.max_health,
            self.config.player.box_visible_color.a(),
        );
        let mut color = match &self.config.player.draw_box {
            DrawMode::None => health_color,
            DrawMode::Health => health_color,
            DrawMode::Color => {
                if player.visible {
                    self.config.player.box_visible_color
                } else {
                    self.config.player.box_invisible_color
                }
            }
        };

        color = Self::alpha(color, alpha);

        let stroke = Stroke::new(line_width, color);

        let Some(corners) = self.projected_world_bounds(player, data) else {
            return;
        };

        if self.config.player.draw_box != DrawMode::None {
            if self.config.player.box_mode == BoxMode::Gap {
                corners.draw_projected_gap(painter, stroke);
            } else {
                painter.rect(
                    egui::Rect::from_min_max(corners.tl, corners.br),
                    0,
                    Color32::TRANSPARENT,
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }

        let edge = corners.tl - corners.bl;
        let edge_length = edge.length();
        if edge_length > f32::EPSILON {
            let direction = edge / edge_length;
            let outward = egui::vec2(direction.y, -direction.x);
            let mut offset = outward * line_width * 2.0;
            let draw_bar = |offset: egui::Vec2, fraction: f32, color: Color32| {
                let start = corners.bl + offset;
                painter.line_segment(
                    [start, start + edge * fraction.clamp(0.0, 1.0)],
                    Stroke::new(line_width, Self::alpha(color, alpha)),
                );
            };
            if bars && self.config.player.health_bar {
                draw_bar(
                    offset,
                    player.health.max(0) as f32 / player.max_health.max(1) as f32,
                    health_color,
                );
                offset += outward * line_width * 2.0;
            }
            if bars && self.config.player.armor_bar && player.armor > 0 {
                draw_bar(offset, player.armor as f32 / 100.0, Color32::BLUE);
            }
        }

        self.player_text(painter, player, data, &corners, scale, alpha);
    }

    fn player_tracers(
        &self,
        painter: &Painter,
        player: &PlayerData,
        data: &Data,
        alpha: Option<f32>,
    ) {
        let mode = &self.config.player.snaplines;

        let alpha_col = (alpha.unwrap_or(1.0) * 255.0) as u8;

        let color: Color32 = match mode {
            SnaplineMode::None => return,
            SnaplineMode::Color => self.config.player.snapline_color,
            SnaplineMode::Distance => {
                const MAX_DIST: f32 = 3000.0;
                let dist: u8 = (data
                    .local_player
                    .position
                    .distance(player.position)
                    .min(MAX_DIST)
                    / MAX_DIST
                    * 255.0) as u8;
                Color32::from_rgba_unmultiplied(255 - dist, dist, 0, alpha_col)
            }
            SnaplineMode::Health => {
                let h: u8 = ((player.health as f32 / player.max_health as f32) * 255.0) as u8;
                Color32::from_rgba_unmultiplied(255 - h, h, 0, alpha_col)
            }
        };

        let stroke = Stroke::new(self.config.hud.line_width, color);

        let target_pos = match self.config.player.snapline_target {
            SnaplineTarget::Position => player.position,
            SnaplineTarget::Head => player.head,
        };

        let y_value = match self.config.player.snapline_anchor {
            SnaplineAnchor::Center => 50.0,
            SnaplineAnchor::Bottom => 100.0,
        };

        let origin = Pos2::new(
            data.window_size.x / 2.0,
            data.window_size.y / 100.0 * y_value,
        );

        let snapline_radius = self.config.player.snapline_radius_gap;
        // an enemy behind the camera has no direction to draw towards
        let Some(target) = world_to_screen_normalized(&target_pos, data) else {
            return;
        };

        let direction = target - origin;
        let distance = direction.length();

        let (anchor, target) = match self.config.player.snapline_anchor {
            SnaplineAnchor::Center => {
                let anchor = if distance > snapline_radius {
                    origin + direction * (snapline_radius / distance)
                } else {
                    target
                };

                (anchor, target)
            }
            SnaplineAnchor::Bottom => {
                let target = if distance > snapline_radius {
                    target - direction * (snapline_radius / distance)
                } else {
                    origin
                };

                (origin, target)
            }
        };
        let points = vec![anchor, target];
        painter.line(points, stroke);
    }

    fn skeleton(&self, painter: &Painter, player: &PlayerData, data: &Data, alpha: Option<f32>) {
        // the skeleton keeps its own, lower floor: thin bones need the extra room
        let scale = esp_scale(
            clip_depth(&player.position, data),
            fov_scale(data),
            SKELETON_SCALE_FLOOR,
        );

        let mut color = match &self.config.player.draw_skeleton {
            DrawMode::None => return,
            DrawMode::Health => self.health_color(
                player.health,
                player.max_health,
                self.config.player.skeleton_color.a(),
            ),
            DrawMode::Color => self.config.player.skeleton_color,
        };
        if let Some(alpha) = alpha {
            color = Self::alpha(color, alpha);
        }
        let stroke = Stroke::new(self.config.hud.line_width * scale, color);

        let visible_only = self.config.player.visibility == VisibilityMode::VisibleOnly;
        for (a, b) in &Bones::CONNECTIONS {
            if visible_only
                && (!player
                    .skeleton
                    .get(a.u64() as usize)
                    .is_some_and(|bone| bone.visibility >= 0.5)
                    || !player
                        .skeleton
                        .get(b.u64() as usize)
                        .is_some_and(|bone| bone.visibility >= 0.5))
            {
                continue;
            }

            let Some(a) = player.bones.get(a) else {
                continue;
            };
            let Some(b) = player.bones.get(b) else {
                continue;
            };

            let Some(a) = world_to_screen(a, data) else {
                continue;
            };
            let Some(b) = world_to_screen(b, data) else {
                continue;
            };

            painter.line(vec![a, b], stroke);
        }

        // head circle
        if !self.config.player.head_circle {
            return;
        }
        if visible_only
            && ![Bones::Neck, Bones::Spine3, Bones::Head]
                .iter()
                .all(|bone| {
                    player
                        .skeleton
                        .get(bone.u64() as usize)
                        .is_some_and(|bone| bone.visibility >= 0.5)
                })
        {
            return;
        }
        let Some(neck) = player.bones.get(&Bones::Neck) else {
            return;
        };
        let Some(spine) = player.bones.get(&Bones::Spine3) else {
            return;
        };
        let Some(head) = player.bones.get(&Bones::Head) else {
            return;
        };

        let Some(neck) = world_to_screen(neck, data) else {
            return;
        };
        let Some(spine) = world_to_screen(spine, data) else {
            return;
        };
        let Some(head) = world_to_screen(head, data) else {
            return;
        };

        let radius = (spine.y - neck.y).abs() / 2.4;
        painter.circle_stroke(head, radius, stroke);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use egui::epaint::Shape;
    use glam::{Mat4, Vec2, Vec3};
    use shared::{Bones, Data, PlayerData};

    use crate::{
        config::player::{DrawMode, SnaplineMode, VisibilityMode},
        ui::test_support::Harness,
    };

    /// Every bone the skeleton connects: a player carrying all of them draws one
    /// line per connection and nothing is skipped for a missing bone.
    const ALL_BONES: [Bones; 19] = [
        Bones::Hip,
        Bones::Spine1,
        Bones::Spine2,
        Bones::Spine3,
        Bones::Spine4,
        Bones::Neck,
        Bones::Head,
        Bones::LeftShoulder,
        Bones::LeftElbow,
        Bones::LeftHand,
        Bones::RightShoulder,
        Bones::RightElbow,
        Bones::RightHand,
        Bones::LeftHip,
        Bones::LeftKnee,
        Bones::LeftFoot,
        Bones::RightHip,
        Bones::RightKnee,
        Bones::RightFoot,
    ];

    /// An enemy behind one wall layer, standing in the middle of the window.
    fn player() -> PlayerData {
        let mut bones = HashMap::new();
        for (index, bone) in ALL_BONES.into_iter().enumerate() {
            let x = -0.9 + 0.1 * (index % 8) as f32;
            let y = 0.9 - 0.2 * (index / 8) as f32;
            bones.insert(bone, Vec3::new(x, y, 0.0));
        }
        PlayerData {
            health: 100,
            max_health: 100,
            bones,
            wall_layers: 1,
            // the box needs a body to project onto the window
            collision_mins: Vec3::new(-0.3, -0.3, 0.0),
            collision_maxs: Vec3::new(0.3, 0.3, 1.8),
            collision_transform: Mat4::IDENTITY,
            ..Default::default()
        }
    }

    // identity view matrix: one world metre is fifty screen pixels
    fn data() -> Data {
        Data {
            window_size: Vec2::new(100.0, 100.0),
            view_matrix: Mat4::IDENTITY,
            ..Default::default()
        }
    }

    /// Render one player into an otherwise empty frame and count the painted
    /// paths of a given length: the skeleton and the snaplines draw two points,
    /// the four marks of the gap box three.
    fn painted(output: &egui::FullOutput, points: usize) -> usize {
        fn walk(shape: &Shape, points: usize, count: &mut usize) {
            match shape {
                Shape::Path(path) if path.points.len() == points => *count += 1,
                Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, points, count);
                    }
                }
                _ => {}
            }
        }

        let mut count = 0;
        for clipped in &output.shapes {
            walk(&clipped.shape, points, &mut count);
        }
        count
    }

    fn painted_circles(output: &egui::FullOutput) -> usize {
        fn walk(shape: &Shape, count: &mut usize) {
            match shape {
                Shape::Circle(_) => *count += 1,
                Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, count);
                    }
                }
                _ => {}
            }
        }

        let mut count = 0;
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut count);
        }
        count
    }

    fn frame_with(
        setup: impl FnOnce(&mut crate::config::player::PlayerConfig),
    ) -> egui::FullOutput {
        let mut harness = Harness::new("overlay-player");
        setup(&mut harness.state.config.player);
        let player = player();
        let data = data();
        harness.frame(vec![], |state, ui| {
            state.draw_player(&ui.painter().clone(), &player, &data)
        })
    }

    /// The point of the change: behind a wall the skeleton is drawn too.
    #[test]
    fn behind_wall_draws_the_skeleton() {
        let output = frame_with(|config| {
            config.visibility = VisibilityMode::BehindWall;
            config.draw_skeleton = DrawMode::Color;
            config.head_circle = false;
        });
        assert_eq!(
            painted(&output, 2),
            Bones::CONNECTIONS.len(),
            "every bone connection must be a line of its own in behind-wall mode"
        );

        let off = frame_with(|config| {
            config.visibility = VisibilityMode::BehindWall;
            config.draw_skeleton = DrawMode::None;
            config.head_circle = false;
        });
        assert_eq!(
            painted(&off, 2),
            0,
            "Skeleton = None still draws no skeleton in behind-wall mode"
        );
    }

    /// The box was the one thing this mode drew, and it keeps drawing it.
    #[test]
    fn behind_wall_keeps_the_box() {
        let output = frame_with(|config| {
            config.visibility = VisibilityMode::BehindWall;
            config.draw_skeleton = DrawMode::None;
        });
        assert_eq!(
            painted(&output, 3),
            4,
            "the four marked corners of the gap box must still be painted"
        );
    }

    /// The head circle is part of the skeleton, so it comes back with it.
    #[test]
    fn behind_wall_draws_the_head_circle() {
        let output = frame_with(|config| {
            config.visibility = VisibilityMode::BehindWall;
            config.draw_skeleton = DrawMode::Color;
            config.head_circle = true;
        });
        assert_eq!(painted_circles(&output), 1, "one head circle per player");

        let off = frame_with(|config| {
            config.visibility = VisibilityMode::BehindWall;
            config.draw_skeleton = DrawMode::Color;
            config.head_circle = false;
        });
        assert_eq!(
            painted_circles(&off),
            0,
            "head circle off must stay off in this mode"
        );

        // `fn skeleton` returns at `DrawMode::None` before the head circle, so a
        // ticked head circle cannot outlive the skeleton it is drawn by
        let no_skeleton = frame_with(|config| {
            config.visibility = VisibilityMode::BehindWall;
            config.draw_skeleton = DrawMode::None;
            config.head_circle = true;
        });
        assert_eq!(
            painted_circles(&no_skeleton),
            0,
            "Skeleton = None draws no head circle whatever the head circle flag says"
        );
    }

    /// The snaplines stay locked: they are gated by the mode, not by the config.
    #[test]
    fn behind_wall_still_draws_no_snaplines() {
        let output = frame_with(|config| {
            config.visibility = VisibilityMode::BehindWall;
            config.draw_skeleton = DrawMode::None;
            config.snaplines = SnaplineMode::Color;
        });
        assert_eq!(
            painted(&output, 2),
            0,
            "behind-wall mode must not draw the tracers"
        );

        // the same config in All mode proves the counter can see one
        let all = frame_with(|config| {
            config.visibility = VisibilityMode::All;
            config.draw_skeleton = DrawMode::None;
            config.snaplines = SnaplineMode::Color;
        });
        assert_eq!(painted(&all, 2), 1, "All mode draws the tracer");
    }
}
