//! Camera math: turns world positions into clip space positions.
//!
//! For now there is only a flat orthographic projection that fixes the
//! aspect ratio. Real 3D cameras (orthographic and perspective, with presets
//! such as isometric) come later in stage 3.

use glam::Mat4;
use glam::camera::rh::proj::directx;

/// Half of the visible height, in world units. The view shows Y from
/// -HALF_HEIGHT to +HALF_HEIGHT; the visible width follows the window shape.
const HALF_HEIGHT: f32 = 1.0;

/// Builds a projection matrix that keeps shapes in proportion on any window size.
///
/// Without it, clip space always spans -1..1 on both axes, so a wide window
/// stretches everything sideways. This matrix widens the visible area
/// horizontally instead, by the window's aspect ratio (width / height).
pub fn aspect_corrected_projection(width: u32, height: u32) -> Mat4 {
    let aspect = width as f32 / height.max(1) as f32;
    let half_width = HALF_HEIGHT * aspect;
    // `directx` = depth range 0..1 with Y up, which is what WebGPU expects.
    // Near/far of -1..1 keeps objects at Z = 0 inside the visible depth.
    directx::orthographic(
        -half_width,
        half_width,
        -HALF_HEIGHT,
        HALF_HEIGHT,
        -1.0,
        1.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn square_window_changes_nothing_on_screen() {
        let projection = aspect_corrected_projection(800, 800);
        let point = projection.project_point3(Vec3::new(0.5, -0.5, 0.0));
        assert!((point.x - 0.5).abs() < 1e-6);
        assert!((point.y + 0.5).abs() < 1e-6);
    }

    #[test]
    fn wide_window_shrinks_x_by_aspect_ratio() {
        // 2:1 window: world X = 1.0 should land halfway to the right edge.
        let projection = aspect_corrected_projection(2000, 1000);
        let point = projection.project_point3(Vec3::new(1.0, 1.0, 0.0));
        assert!((point.x - 0.5).abs() < 1e-6);
        assert!((point.y - 1.0).abs() < 1e-6);
    }

    #[test]
    fn equal_world_lengths_are_equal_pixels() {
        // A unit step right and a unit step up must cover the same number of pixels.
        let (width, height) = (1920, 1080);
        let projection = aspect_corrected_projection(width, height);
        let right = projection.project_point3(Vec3::X);
        let up = projection.project_point3(Vec3::Y);
        let right_pixels = right.x * width as f32 / 2.0;
        let up_pixels = up.y * height as f32 / 2.0;
        assert!((right_pixels - up_pixels).abs() < 1e-3);
    }

    #[test]
    fn z_zero_is_inside_the_depth_range() {
        let projection = aspect_corrected_projection(1920, 1080);
        let depth = projection.project_point3(Vec3::ZERO).z;
        assert!((0.0..=1.0).contains(&depth));
    }

    #[test]
    fn zero_height_does_not_divide_by_zero() {
        let projection = aspect_corrected_projection(800, 0);
        assert!(projection.is_finite());
    }
}
