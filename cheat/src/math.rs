use egui::Pos2;
use glam::{Vec2, Vec3};
use shared::Data;

pub const CYLINDER_SAMPLES: usize = 64;

pub fn world_to_screen(position: &Vec3, data: &Data) -> Option<egui::Pos2> {
    let screen_position = project(position, data)?;

    if screen_position.x < 0.0
        || screen_position.x > data.window_size.x
        || screen_position.y < 0.0
        || screen_position.y > data.window_size.y
    {
        return None;
    }

    Some(screen_position)
}

/// The same projection without the window test, for callers that want the
/// direction of an off-screen point. Points behind the camera have no such
/// direction: dividing by a negative `w` flips them to the other side of the
/// screen.
pub fn world_to_screen_normalized(position: &Vec3, data: &Data) -> Option<egui::Pos2> {
    project(position, data)
}

/// The projection behind [`world_to_screen`] and [`world_to_screen_normalized`]:
/// world to screen, `None` behind the camera. Written once so a caller that also
/// wants the depth cannot drift from the callers that do not.
fn project(position: &Vec3, data: &Data) -> Option<Pos2> {
    let vm = &data.view_matrix;
    let mut screen_position = Vec2::new(
        vm.x_axis.x * position.x
            + vm.x_axis.y * position.y
            + vm.x_axis.z * position.z
            + vm.x_axis.w,
        vm.y_axis.x * position.x
            + vm.y_axis.y * position.y
            + vm.y_axis.z * position.z
            + vm.y_axis.w,
    );

    let w = clip_depth(position, data);

    if w < 0.0001 {
        return None;
    }

    screen_position /= w;

    let half_size = Vec2::new(data.window_size.x * 0.5, data.window_size.y * 0.5);

    screen_position.x = half_size.x + 0.5 * screen_position.x * data.window_size.x + 0.5;
    screen_position.y = half_size.y - 0.5 * screen_position.y * data.window_size.y + 0.5;

    Some(egui::pos2(screen_position.x, screen_position.y))
}

/// The `w` the projection divides by: the distance along the view direction, in
/// world units, positive in front of the camera. Already computed by
/// [`project`], and the only depth a size on screen may be derived from.
pub fn clip_depth(position: &Vec3, data: &Data) -> f32 {
    let w_axis = data.view_matrix.w_axis;
    w_axis.x * position.x + w_axis.y * position.y + w_axis.z * position.z + w_axis.w
}

/// The vertical magnification of the projection: `|view_matrix.y_axis.xyz|`,
/// which a perspective matrix sets to `1 / tan(fov_y / 2)`. `Data` carries no
/// FOV field, so it is read off the matrix the game already hands us - nothing
/// new is read from memory. `1` when the matrix is empty (not in game yet).
pub fn fov_scale(data: &Data) -> f32 {
    let scale = data.view_matrix.y_axis.truncate().length();
    if scale.is_finite() && scale > 1e-4 {
        scale
    } else {
        1.0
    }
}

/// How big one player's esp is drawn, from Osiris: `500 / (depth / fov_scale +
/// 400)`, clamped. `depth` is the clip depth and not the straight line distance,
/// so a player to your side does not shrink faster than one straight ahead, and
/// `fov_scale` keeps the curve the same size whatever the player's FOV is set
/// to. A depth at or behind the camera is treated as depth `0`, the largest
/// size, so it can never come out below the floor either.
pub fn esp_scale(depth: f32, fov_scale: f32, floor: f32) -> f32 {
    let depth = if depth.is_finite() {
        depth.max(0.0)
    } else {
        0.0
    };
    let fov_scale = if fov_scale.is_finite() && fov_scale > 1e-4 {
        fov_scale
    } else {
        1.0
    };
    (500.0 / (depth / fov_scale + 400.0)).clamp(floor.clamp(0.0, 1.0), 1.0)
}

#[cfg(test)]
mod tests {
    use glam::{Mat4, Vec2, Vec3, Vec4};
    use shared::Data;

    use super::{clip_depth, esp_scale, fov_scale, world_to_screen_normalized};

    fn data(view_matrix: Mat4) -> Data {
        Data {
            window_size: Vec2::new(100.0, 100.0),
            view_matrix,
            ..Default::default()
        }
    }

    fn behind_the_camera() -> Mat4 {
        Mat4::from_cols(
            Vec4::new(1.0, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, -1.0),
        )
    }

    /// A camera looking down +z with `1 / tan(fov_y / 2) = vertical` and an
    /// aspect ratio wide enough to leave the y axis alone.
    fn projection(vertical: f32) -> Mat4 {
        Mat4::from_cols(
            Vec4::new(vertical * 0.75, 0.0, 0.0, 0.0),
            Vec4::new(0.0, vertical, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 1.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
        )
    }

    #[test]
    fn a_point_behind_the_camera_has_no_screen_position() {
        assert_eq!(
            world_to_screen_normalized(&Vec3::ZERO, &data(behind_the_camera())),
            None,
            "snapline toi diem sau lung camera phai bi bo"
        );
    }

    #[test]
    fn a_point_in_front_lands_in_the_middle_of_the_window() {
        assert_eq!(
            world_to_screen_normalized(&Vec3::ZERO, &data(Mat4::IDENTITY)),
            Some(egui::pos2(50.5, 50.5))
        );
    }

    #[test]
    fn the_clip_depth_is_the_distance_along_the_view_direction() {
        let data = data(projection(1.0));

        assert_eq!(clip_depth(&Vec3::new(0.0, 0.0, 700.0), &data), 700.0);
        assert_eq!(
            clip_depth(&Vec3::new(-300.0, 400.0, 700.0), &data),
            700.0,
            "lech sang ben khong duoc lam sau them"
        );
        assert!(
            clip_depth(&Vec3::new(0.0, 0.0, -700.0), &data) < 0.0,
            "sau lung camera la depth am"
        );
    }

    #[test]
    fn the_fov_scale_is_read_off_the_projection() {
        assert_eq!(fov_scale(&data(projection(2.0))), 2.0);
        assert_eq!(fov_scale(&data(Mat4::IDENTITY)), 1.0);
        assert_eq!(
            fov_scale(&data(Mat4::ZERO)),
            1.0,
            "ma tran rong (chua vao game) khong duoc chia cho 0"
        );
    }

    #[test]
    fn a_closer_depth_draws_bigger() {
        let near = esp_scale(100.0, 1.0, 0.4);
        let far = esp_scale(800.0, 1.0, 0.4);

        assert!(
            near > far,
            "nguoi gan phai to hon: {near} khong lon hon {far}"
        );
    }

    #[test]
    fn the_curve_stops_at_both_ends() {
        assert_eq!(esp_scale(0.0, 1.0, 0.4), 1.0, "sat mat bi chan tren");
        assert_eq!(esp_scale(50_000.0, 1.0, 0.4), 0.4, "rat xa bi chan duoi");
        assert_eq!(esp_scale(50_000.0, 1.0, 0.25), 0.25);
    }

    #[test]
    fn a_depth_at_or_behind_the_camera_keeps_the_biggest_size() {
        assert_eq!(
            esp_scale(-500.0, 1.0, 0.4),
            esp_scale(0.0, 1.0, 0.4),
            "depth am phai ra cung ket qua voi depth 0, khong phai NaN"
        );
        assert_eq!(esp_scale(f32::NAN, 1.0, 0.4), 1.0);
        assert_eq!(esp_scale(100.0, 0.0, 0.4), esp_scale(100.0, 1.0, 0.4));
    }

    #[test]
    fn a_wider_fov_shrinks_the_scale_at_the_same_depth() {
        // 1 / tan(fov_y / 2) = 2 is a ~53 deg fov, 1 is 90 deg: the wider lens
        // makes the same player cover less of the screen
        assert!(esp_scale(400.0, 1.0, 0.4) < esp_scale(400.0, 2.0, 0.4));
    }
}
