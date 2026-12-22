//! Camera: where we look from, and how the 3D world becomes a 2D image.
//!
//! The camera orbits a target point. Its direction is two angles (yaw around
//! the vertical axis, pitch down from the horizon); its zoom is how many
//! meters of the world fit in the view's height at the target. Presets such
//! as isometric are just starting values for these fields: nothing else in
//! the engine knows about them.

use std::fmt;

use glam::camera::rh::{proj::directx, view};
use glam::{Mat4, Vec3};

/// Nearest visible distance from the camera, in meters.
const NEAR: f32 = 0.1;
/// Farthest visible distance from the camera, in meters.
const FAR: f32 = 1000.0;
/// How far back an orthographic camera stands, at least. Distance does not
/// change sizes in orthographic mode; it only has to put the scene in front.
const MIN_ORTHOGRAPHIC_DISTANCE: f32 = 100.0;
/// When zoomed out, the camera stands this many view heights back instead.
/// Otherwise the ground at the bottom of the view would end up behind it.
const ORTHOGRAPHIC_DISTANCE_PER_VIEW_HEIGHT: f32 = 2.0;

/// Smallest and largest zoom, as visible height in meters.
const MIN_VIEW_HEIGHT: f32 = 1.0;
const MAX_VIEW_HEIGHT: f32 = 200.0;
/// Each scroll step shows this fraction of the previous view height.
const ZOOM_STEP: f32 = 0.9;

/// How the 3D world is flattened onto the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Parallel lines stay parallel; far objects look as big as near ones.
    /// The classic look of isometric ARPGs and strategy games.
    Orthographic,
    /// Far objects look smaller, like a real eye or camera lens.
    Perspective {
        /// Vertical field of view in radians.
        vertical_fov: f32,
    },
}

impl Projection {
    /// Perspective with a 60 degree vertical field of view (the editor default).
    pub fn perspective() -> Self {
        Projection::Perspective {
            vertical_fov: 60f32.to_radians(),
        }
    }
}

/// `Display` decides how `{}` prints the value, like `toString()` in JavaScript.
impl fmt::Display for Projection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Projection::Orthographic => write!(f, "Orthographic"),
            Projection::Perspective { vertical_fov } => {
                write!(f, "Perspective {:.0}°", vertical_fov.to_degrees())
            }
        }
    }
}

/// An orbit camera: it always looks at `target` from the direction given by
/// `yaw` and `pitch`.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// The point in the middle of the view, in meters.
    pub target: Vec3,
    /// Turn around the vertical (Y) axis, in radians. At 45 degrees the
    /// camera stands on the +X +Z diagonal, looking back toward the origin.
    pub yaw: f32,
    /// Angle down from the horizon, in radians. 0 = level, 90 degrees = top-down.
    pub pitch: f32,
    /// Zoom: meters of the world visible from the bottom to the top of the
    /// view, measured at the target.
    pub view_height: f32,
    pub projection: Projection,
}

impl Camera {
    /// "Game isometric" preset, as in the editor mockup: tiles on the ground
    /// look twice as wide as they are tall (2:1). The camera turns 45 degrees
    /// and looks down 30 degrees, because sin(30 degrees) = 1/2.
    ///
    /// True mathematical isometric would look down about 35.26 degrees instead.
    pub fn isometric() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 45f32.to_radians(),
            pitch: 30f32.to_radians(),
            view_height: 8.0,
            projection: Projection::Orthographic,
        }
    }

    /// Unit vector from the target toward the camera.
    fn direction_to_eye(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        Vec3::new(cos_pitch * sin_yaw, sin_pitch, cos_pitch * cos_yaw)
    }

    /// Distance from the target to the camera.
    ///
    /// In perspective mode it is chosen so that exactly `view_height` meters
    /// fit at the target. That keeps objects at the target the same size when
    /// switching between orthographic and perspective.
    fn distance(&self) -> f32 {
        match self.projection {
            Projection::Orthographic => (self.view_height * ORTHOGRAPHIC_DISTANCE_PER_VIEW_HEIGHT)
                .max(MIN_ORTHOGRAPHIC_DISTANCE),
            Projection::Perspective { vertical_fov } => {
                (self.view_height / 2.0) / (vertical_fov / 2.0).tan()
            }
        }
    }

    /// Where the camera stands, in meters.
    pub fn eye(&self) -> Vec3 {
        self.target + self.direction_to_eye() * self.distance()
    }

    /// The view matrix moves the whole world so the camera sits at the origin
    /// looking down -Z. Then the projection only has to handle one fixed setup.
    pub fn view_matrix(&self) -> Mat4 {
        view::look_at_mat4(self.eye(), self.target, Vec3::Y)
    }

    /// The projection matrix flattens the view onto the screen.
    /// `aspect_ratio` is the window's width divided by its height.
    pub fn projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        // `directx` = depth range 0..1 with Y up, which is what WebGPU expects.
        match self.projection {
            Projection::Orthographic => {
                let half_height = self.view_height / 2.0;
                let half_width = half_height * aspect_ratio;
                directx::orthographic(
                    -half_width,
                    half_width,
                    -half_height,
                    half_height,
                    NEAR,
                    FAR,
                )
            }
            Projection::Perspective { vertical_fov } => {
                directx::perspective(vertical_fov, aspect_ratio, NEAR, FAR)
            }
        }
    }

    /// Projection x View: one matrix that takes a world position all the way
    /// to clip space. Matrices apply right to left, so the view runs first.
    pub fn view_projection(&self, aspect_ratio: f32) -> Mat4 {
        self.projection_matrix(aspect_ratio) * self.view_matrix()
    }

    /// Zooms in for positive `steps` (scroll up) and out for negative ones.
    pub fn zoom(&mut self, steps: f32) {
        self.view_height =
            (self.view_height * ZOOM_STEP.powf(steps)).clamp(MIN_VIEW_HEIGHT, MAX_VIEW_HEIGHT);
    }

    /// Slides the target along the ground so the world follows the mouse.
    ///
    /// `dx`, `dy` are how far the mouse moved in pixels (right and down are
    /// positive); `screen_height` is the window height in pixels.
    pub fn pan(&mut self, dx: f32, dy: f32, screen_height: f32) {
        let meters_per_pixel = self.view_height / screen_height.max(1.0);
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        // Flat directions on the ground (Y = 0), seen from the camera.
        let right = Vec3::new(cos_yaw, 0.0, -sin_yaw);
        let forward = Vec3::new(-sin_yaw, 0.0, -cos_yaw);
        // Looking down at an angle squashes the ground vertically on screen,
        // so one pixel up covers more ground than one pixel sideways.
        let ground_stretch = 1.0 / self.pitch.sin().max(0.1);
        self.target += (-dx * right + dy * ground_stretch * forward) * meters_per_pixel;
    }

    /// Switches between orthographic and perspective.
    pub fn toggle_projection(&mut self) {
        self.projection = match self.projection {
            Projection::Orthographic => Projection::perspective(),
            Projection::Perspective { .. } => Projection::Orthographic,
        };
    }
}

/// The default camera is the isometric preset. Implementing the `Default`
/// trait lets `Camera::default()` and `..Default::default()` use it.
impl Default for Camera {
    fn default() -> Self {
        Self::isometric()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASPECT: f32 = 16.0 / 9.0;

    /// Projects a world point to screen pixels (Y down) for a 1920x1080 view.
    fn to_pixels(camera: &Camera, point: Vec3) -> (f32, f32) {
        let clip = camera.view_projection(ASPECT).project_point3(point);
        ((clip.x + 1.0) * 960.0, (1.0 - clip.y) * 540.0)
    }

    fn both_projections() -> [Camera; 2] {
        let mut perspective = Camera::isometric();
        perspective.toggle_projection();
        [Camera::isometric(), perspective]
    }

    #[test]
    fn isometric_ground_tiles_are_two_to_one() {
        // A 1 m ground tile seen from the preset is a diamond twice as wide as tall.
        let camera = Camera::isometric();
        let (left, _) = to_pixels(&camera, Vec3::new(0.0, 0.0, 1.0));
        let (right, _) = to_pixels(&camera, Vec3::new(1.0, 0.0, 0.0));
        let (_, top) = to_pixels(&camera, Vec3::ZERO);
        let (_, bottom) = to_pixels(&camera, Vec3::new(1.0, 0.0, 1.0));
        let ratio = (right - left) / (bottom - top);
        assert!((ratio - 2.0).abs() < 1e-3, "ratio was {ratio}");
    }

    #[test]
    fn isometric_axes_match_the_editor_mockup() {
        // Mockup: +X points right and down, +Z left and down, +Y straight up.
        let camera = Camera::isometric();
        let origin = to_pixels(&camera, Vec3::ZERO);
        let x = to_pixels(&camera, Vec3::X);
        let z = to_pixels(&camera, Vec3::Z);
        let y = to_pixels(&camera, Vec3::Y);
        assert!(x.0 > origin.0 && x.1 > origin.1);
        assert!(z.0 < origin.0 && z.1 > origin.1);
        assert!((y.0 - origin.0).abs() < 1e-3 && y.1 < origin.1);
    }

    #[test]
    fn target_lands_in_the_middle_in_both_projections() {
        for mut camera in both_projections() {
            camera.target = Vec3::new(3.0, 0.0, -2.0);
            let clip = camera.view_projection(ASPECT).project_point3(camera.target);
            assert!(clip.x.abs() < 1e-4 && clip.y.abs() < 1e-4);
            assert!((0.0..=1.0).contains(&clip.z));
        }
    }

    #[test]
    fn switching_projection_keeps_target_size() {
        // One meter to the screen's right of the target covers the same pixels
        // in both. (It must be a line facing the camera: perspective makes
        // anything closer than the target bigger, like real eyes do.)
        let [orthographic, perspective] = both_projections();
        let width = |camera: &Camera| {
            let screen_right = Vec3::new(camera.yaw.cos(), 0.0, -camera.yaw.sin());
            let (left, _) = to_pixels(camera, camera.target);
            let (right, _) = to_pixels(camera, camera.target + screen_right);
            right - left
        };
        let difference = (width(&orthographic) - width(&perspective)).abs();
        assert!(difference < 0.5, "sizes differ by {difference} px");
    }

    #[test]
    fn closer_points_get_smaller_depth() {
        // The depth test keeps the smaller value, so this order must hold.
        for camera in both_projections() {
            let toward_eye = (camera.eye() - camera.target).normalize();
            let matrix = camera.view_projection(ASPECT);
            let near = matrix.project_point3(camera.target + toward_eye).z;
            let far = matrix.project_point3(camera.target - toward_eye).z;
            assert!(near < far);
        }
    }

    #[test]
    fn zoom_in_shows_less_and_stays_in_range() {
        let mut camera = Camera::isometric();
        let before = camera.view_height;
        camera.zoom(1.0);
        assert!(camera.view_height < before);
        camera.zoom(-1000.0);
        assert_eq!(camera.view_height, MAX_VIEW_HEIGHT);
        camera.zoom(1000.0);
        assert_eq!(camera.view_height, MIN_VIEW_HEIGHT);
    }

    #[test]
    fn ground_is_never_clipped_at_any_zoom() {
        // The ground at the bottom edge is the closest to the camera, the
        // ground at the top edge the farthest. Both must stay in 0..1 depth.
        for view_height in [MIN_VIEW_HEIGHT, 8.0, 116.0, MAX_VIEW_HEIGHT] {
            let mut camera = Camera::isometric();
            camera.view_height = view_height;
            let away = Vec3::new(-camera.yaw.sin(), 0.0, -camera.yaw.cos());
            let reach = (view_height / 2.0) / camera.pitch.sin();
            for (point, edge) in [(-away * reach, -1.0), (away * reach, 1.0)] {
                let clip = camera.view_projection(ASPECT).project_point3(point);
                assert!((clip.y - edge).abs() < 1e-3);
                assert!(
                    (0.0..=1.0).contains(&clip.z),
                    "clipped at view height {view_height}: depth {}",
                    clip.z
                );
            }
        }
    }

    #[test]
    fn pan_keeps_the_ground_under_the_mouse() {
        // Drag 100 px right: the ground point that was in the middle of the
        // screen must now sit 100 px right of the middle.
        for mut camera in both_projections() {
            let grabbed = camera.target;
            camera.pan(100.0, 0.0, 1080.0);
            let (x, y) = to_pixels(&camera, grabbed);
            assert!((x - 1060.0).abs() < 0.5 && (y - 540.0).abs() < 0.5);
        }
        // Drag 100 px down: the same holds vertically (exact in orthographic).
        let mut camera = Camera::isometric();
        let grabbed = camera.target;
        camera.pan(0.0, 100.0, 1080.0);
        let (x, y) = to_pixels(&camera, grabbed);
        assert!((x - 960.0).abs() < 0.5 && (y - 640.0).abs() < 0.5);
    }

    #[test]
    fn pan_stays_on_the_ground() {
        let mut camera = Camera::isometric();
        camera.pan(37.0, -250.0, 1080.0);
        assert_eq!(camera.target.y, 0.0);
    }

    #[test]
    fn toggle_goes_back_and_forth() {
        let mut camera = Camera::isometric();
        camera.toggle_projection();
        assert_eq!(camera.projection.to_string(), "Perspective 60°");
        camera.toggle_projection();
        assert_eq!(camera.projection, Projection::Orthographic);
    }
}
