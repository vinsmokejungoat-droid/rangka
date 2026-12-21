//! Camera math: turns world positions into clip space positions.
//!
//! For now the camera sits at a fixed spot and uses an orthographic
//! projection. A movable camera with orthographic and perspective modes
//! (and presets such as isometric) comes in step 4 of stage 3.

use glam::camera::rh::{proj::directx, view};
use glam::{Mat4, Vec3};

/// Where the camera stands, in meters. Temporary until the real camera arrives.
/// Far enough back that the whole demo scene sits in front of it.
const EYE: Vec3 = Vec3::new(6.0, 4.5, 9.0);
/// The point the camera looks at.
const TARGET: Vec3 = Vec3::ZERO;

/// Half of the visible height, in meters. The view shows 2 x HALF_HEIGHT
/// meters from bottom to top; the visible width follows the window shape.
const HALF_HEIGHT: f32 = 3.0;
/// Nearest and farthest visible distance from the camera, in meters.
const NEAR: f32 = 0.1;
const FAR: f32 = 100.0;

/// The view matrix moves the whole world so the camera sits at the origin
/// looking down -Z. Then the projection only has to handle one fixed setup.
pub fn view_matrix() -> Mat4 {
    view::look_at_mat4(EYE, TARGET, Vec3::Y)
}

/// Orthographic projection that keeps shapes in proportion on any window size.
///
/// Clip space always spans -1..1 on both axes, so a wide window would stretch
/// everything sideways. This matrix widens the visible area horizontally
/// instead, by the window's aspect ratio (width / height).
pub fn projection_matrix(width: u32, height: u32) -> Mat4 {
    let aspect = width as f32 / height.max(1) as f32;
    let half_width = HALF_HEIGHT * aspect;
    // `directx` = depth range 0..1 with Y up, which is what WebGPU expects.
    directx::orthographic(
        -half_width,
        half_width,
        -HALF_HEIGHT,
        HALF_HEIGHT,
        NEAR,
        FAR,
    )
}

/// Projection x View: one matrix that takes a world position all the way
/// to clip space. Matrices apply right to left, so the view runs first.
pub fn view_projection(width: u32, height: u32) -> Mat4 {
    projection_matrix(width, height) * view_matrix()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_lands_in_the_middle_of_the_screen() {
        let point = view_projection(1920, 1080).project_point3(TARGET);
        assert!(point.x.abs() < 1e-5 && point.y.abs() < 1e-5);
        assert!((0.0..=1.0).contains(&point.z));
    }

    #[test]
    fn closer_points_get_smaller_depth() {
        // The depth test keeps the smaller value, so this order must hold.
        let matrix = view_projection(1920, 1080);
        let toward_eye = (EYE - TARGET).normalize();
        let near_depth = matrix.project_point3(TARGET + toward_eye).z;
        let far_depth = matrix.project_point3(TARGET - toward_eye).z;
        assert!(near_depth < far_depth);
    }

    #[test]
    fn equal_world_lengths_are_equal_pixels() {
        // A unit step right and a unit step up must cover the same number of pixels.
        let (width, height) = (1920, 1080);
        let projection = projection_matrix(width, height);
        let right = projection.project_point3(Vec3::X);
        let up = projection.project_point3(Vec3::Y);
        let right_pixels = right.x * width as f32 / 2.0;
        let up_pixels = up.y * height as f32 / 2.0;
        assert!((right_pixels - up_pixels).abs() < 1e-3);
    }

    #[test]
    fn demo_area_is_fully_visible() {
        // The demo cubes fit in a box 6 m wide and 2 m tall around the origin.
        let matrix = view_projection(1920, 1080);
        for x in [-3.0, 3.0] {
            for y in [-1.0, 1.0] {
                for z in [-3.0, 3.0] {
                    let p = matrix.project_point3(Vec3::new(x, y, z));
                    assert!(
                        p.x.abs() <= 1.0 && p.y.abs() <= 1.0,
                        "corner off screen: {p}"
                    );
                    assert!(
                        (0.0..=1.0).contains(&p.z),
                        "corner outside depth range: {p}"
                    );
                }
            }
        }
    }

    #[test]
    fn zero_height_does_not_divide_by_zero() {
        assert!(view_projection(800, 0).is_finite());
    }
}
