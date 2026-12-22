//! A tiny demo scene: trees, cubes, a crate and a character, all spinning.
//!
//! Data and logic are kept apart, ECS style: `Spinner` only holds data, and
//! the `spin` function (a "system") updates every spinner at once. This maps
//! directly onto bevy_ecs components and systems in stage 6.

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec3};

/// Longest time step we simulate at once. If a frame takes longer (for
/// example while the window is being dragged), the animation slows down
/// instead of jumping ahead.
pub const MAX_FRAME_TIME: f32 = 0.1;

/// What an object looks like. Only a name: `main` decides which meshes and
/// textures belong to it, so the scene does not depend on the renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Cube,
    Tree,
    Crate,
    Character,
}

/// An object that sits at one spot and turns around an axis.
#[derive(Clone, Copy, Debug)]
pub struct Spinner {
    pub shape: Shape,
    /// The object's origin in the world, in meters.
    pub position: Vec3,
    /// The line the object turns around. Must have length 1.
    pub axis: Vec3,
    /// Turning speed in radians per second (TAU = one full turn).
    pub speed: f32,
    /// Current angle in radians, always between 0 and TAU.
    pub angle: f32,
}

impl Spinner {
    fn new(shape: Shape, position: Vec3, axis: Vec3, turns_per_second: f32) -> Self {
        Self {
            shape,
            position,
            axis: axis.normalize(),
            speed: turns_per_second * TAU,
            angle: 0.0,
        }
    }

    /// Model matrix: rotate the object around its own origin, then move it
    /// to its place in the world.
    pub fn model_matrix(&self) -> Mat4 {
        let rotation = Quat::from_axis_angle(self.axis, self.angle);
        Mat4::from_rotation_translation(rotation, self.position)
    }
}

/// The objects shown in the demo, laid out like a plus sign on the ground.
pub fn demo_spinners() -> Vec<Spinner> {
    vec![
        // The tree's origin is at its foot; the cubes' origin is at their center.
        Spinner::new(Shape::Tree, Vec3::new(0.0, -0.5, 0.0), Vec3::Y, 1.1),
        Spinner::new(Shape::Tree, Vec3::new(-2.0, 0.0, 0.0), Vec3::X, 0.5),
        Spinner::new(Shape::Cube, Vec3::new(2.0, 0.0, 0.0), Vec3::Z, 0.5),
        Spinner::new(
            Shape::Cube,
            Vec3::new(0.0, 0.0, -2.0),
            Vec3::new(1.0, 1.0, 0.0),
            0.2,
        ),
        Spinner::new(
            Shape::Cube,
            Vec3::new(0.0, 0.0, 2.0),
            Vec3::new(0.0, 1.0, 1.0),
            0.35,
        ),
        Spinner::new(Shape::Crate, Vec3::new(2.0, -0.5, -2.0), Vec3::Y, 0.1),
        Spinner::new(Shape::Character, Vec3::new(-2.0, -0.5, 2.0), Vec3::Y, 0.1),
    ]
}

/// System: turns every spinner by its speed times the elapsed time.
///
/// `delta_seconds` is the time since the last frame. Multiplying by it makes
/// the speed the same on a 60 Hz and a 144 Hz monitor.
pub fn spin(spinners: &mut [Spinner], delta_seconds: f32) {
    let delta = delta_seconds.clamp(0.0, MAX_FRAME_TIME);
    for spinner in spinners {
        spinner.angle = (spinner.angle + spinner.speed * delta).rem_euclid(TAU);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_spinner(turns_per_second: f32) -> Vec<Spinner> {
        vec![Spinner::new(
            Shape::Cube,
            Vec3::ZERO,
            Vec3::Y,
            turns_per_second,
        )]
    }

    #[test]
    fn speed_is_per_second_not_per_frame() {
        // 60 small frames and 6 bigger frames cover the same 0.1 second.
        let mut at_60_fps = one_spinner(1.0);
        let mut at_6_fps = one_spinner(1.0);
        for _ in 0..60 {
            spin(&mut at_60_fps, 0.1 / 60.0);
        }
        for _ in 0..6 {
            spin(&mut at_6_fps, 0.1 / 6.0);
        }
        assert!((at_60_fps[0].angle - at_6_fps[0].angle).abs() < 1e-4);
    }

    #[test]
    fn long_frames_are_clamped() {
        let mut spinners = one_spinner(1.0);
        spin(&mut spinners, 5.0);
        assert!((spinners[0].angle - MAX_FRAME_TIME * TAU).abs() < 1e-5);
    }

    #[test]
    fn angle_wraps_after_a_full_turn() {
        let mut spinners = one_spinner(1.0);
        for _ in 0..25 {
            spin(&mut spinners, 0.05);
        }
        // 25 x 0.05 s = 1.25 turns, so a quarter turn is left.
        assert!((spinners[0].angle - 0.25 * TAU).abs() < 1e-4);
    }

    #[test]
    fn model_matrix_moves_the_center_to_the_position() {
        let mut spinner = Spinner::new(Shape::Cube, Vec3::new(2.0, 0.0, -1.0), Vec3::Y, 1.0);
        spinner.angle = 1.0;
        let center = spinner.model_matrix().transform_point3(Vec3::ZERO);
        assert!(center.abs_diff_eq(spinner.position, 1e-6));
    }

    #[test]
    fn demo_axes_are_normalized() {
        for spinner in demo_spinners() {
            assert!((spinner.axis.length() - 1.0).abs() < 1e-6);
        }
    }
}
