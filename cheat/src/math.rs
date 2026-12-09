use glam::{Vec2, Vec3};
use shared::Data;

pub const CYLINDER_SAMPLES: usize = 64;

pub fn world_to_screen(position: &Vec3, data: &Data) -> Option<egui::Pos2> {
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

    let w = vm.w_axis.x * position.x
        + vm.w_axis.y * position.y
        + vm.w_axis.z * position.z
        + vm.w_axis.w;

    if w < 0.0001 {
        return None;
    }

    screen_position /= w;

    let half_size = Vec2::new(data.window_size.x * 0.5, data.window_size.y * 0.5);

    screen_position.x = half_size.x + 0.5 * screen_position.x * data.window_size.x + 0.5;
    screen_position.y = half_size.y - 0.5 * screen_position.y * data.window_size.y + 0.5;

    if screen_position.x < 0.0
        || screen_position.x > data.window_size.x
        || screen_position.y < 0.0
        || screen_position.y > data.window_size.y
    {
        return None;
    }

    Some(egui::pos2(screen_position.x, screen_position.y))
}

/// The same projection without the window test, for callers that want the
/// direction of an off-screen point. Points behind the camera have no such
/// direction: dividing by a negative `w` flips them to the other side of the
/// screen.
pub fn world_to_screen_normalized(position: &Vec3, data: &Data) -> Option<egui::Pos2> {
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

    let w = vm.w_axis.x * position.x
        + vm.w_axis.y * position.y
        + vm.w_axis.z * position.z
        + vm.w_axis.w;

    if w < 0.0001 {
        return None;
    }

    screen_position /= w;

    let half_size = Vec2::new(data.window_size.x * 0.5, data.window_size.y * 0.5);

    screen_position.x = half_size.x + 0.5 * screen_position.x * data.window_size.x + 0.5;
    screen_position.y = half_size.y - 0.5 * screen_position.y * data.window_size.y + 0.5;

    Some(egui::pos2(screen_position.x, screen_position.y))
}

#[cfg(test)]
mod tests {
    use glam::{Mat4, Vec2, Vec3, Vec4};
    use shared::Data;

    use super::world_to_screen_normalized;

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
}
