mod asset;
mod camera;
mod renderer;
mod scene;

use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use asset::{ImageData, MeshData};
use camera::Camera;
use renderer::{DrawItem, MeshId, Renderer, TextureId, is_minimized};
use scene::{Shape, Spinner};

const WINDOW_TITLE: &str = "Rangka";
/// Size used when the app leaves fullscreen. Logical units, so it looks the
/// same on any display scale. Small enough for a 1280x800 logical laptop screen.
const WINDOWED_WIDTH: f64 = 960.0;
const WINDOWED_HEIGHT: f64 = 540.0;
const MIN_WIDTH: f64 = 320.0;
const MIN_HEIGHT: f64 = 240.0;
/// Touchpads report scrolling in pixels instead of wheel steps. This many
/// pixels count as one wheel step.
const PIXELS_PER_SCROLL_STEP: f32 = 50.0;
/// Image on the cube's faces, inside the `assets/` folder.
const CUBE_TEXTURE: &str = "textures/checker.png";
/// Models in the demo, inside the `assets/` folder.
const TREE_MODEL: &str = "models/tree.glb";
const CRATE_MODEL: &str = "models/crate.glb";
const CHARACTER_MODEL: &str = "models/character.glb";

/// Holds everything the application owns while it runs.
#[derive(Default)]
struct App {
    /// The window does not exist until the OS tells us the app is resumed,
    /// so it starts as `None`. It is shared (`Arc`) with the renderer.
    window: Option<Arc<Window>>,
    /// Created right after the window, because it needs the window to draw into.
    renderer: Option<Renderer>,
    /// What each kind of object in the scene looks like.
    visuals: Visuals,
    /// The objects in the scene.
    spinners: Vec<Spinner>,
    /// When the previous frame was drawn; `None` before the first frame.
    last_frame: Option<Instant>,
    /// While minimized there is nothing to draw, so the frame loop pauses.
    minimized: bool,
    /// What we look at the scene through. Starts as the isometric preset.
    camera: Camera,
    /// State of the mouse drag that moves the camera.
    pan_drag: PanDrag,
    /// An error that stopped the app during start-up. `main` returns it, so
    /// it is printed and the program exits with a failure code.
    startup_error: Option<anyhow::Error>,
}

/// One mesh and the texture on it, both already on the GPU.
#[derive(Clone, Copy)]
struct Visual {
    mesh: MeshId,
    texture: TextureId,
}

/// The parts to draw for each `Shape`. A model can have several parts.
#[derive(Default)]
struct Visuals {
    cube: Vec<Visual>,
    tree: Vec<Visual>,
    wooden_crate: Vec<Visual>,
    character: Vec<Visual>,
}

impl Visuals {
    fn of(&self, shape: Shape) -> &[Visual] {
        match shape {
            Shape::Cube => &self.cube,
            Shape::Tree => &self.tree,
            Shape::Crate => &self.wooden_crate,
            Shape::Character => &self.character,
        }
    }
}

/// Tracks a mouse drag with the middle or right button.
///
/// The left button is kept free for selecting objects in the editor later.
#[derive(Default)]
struct PanDrag {
    /// True while a pan button is held down.
    held: bool,
    /// Last known cursor position, in pixels. `None` when the cursor is
    /// outside the window.
    last_cursor: Option<PhysicalPosition<f64>>,
}

impl PanDrag {
    /// Remembers the new cursor position. Returns how far the cursor moved
    /// (right and down positive), but only while a pan button is held.
    fn cursor_moved(&mut self, position: PhysicalPosition<f64>) -> Option<(f32, f32)> {
        let movement = match (self.held, self.last_cursor) {
            (true, Some(last)) => {
                Some(((position.x - last.x) as f32, (position.y - last.y) as f32))
            }
            _ => None,
        };
        self.last_cursor = Some(position);
        movement
    }
}

impl ApplicationHandler for App {
    /// Called when the app is ready to show something. This is the
    /// recommended place to create the window (required on Android).
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // `resumed` can be called more than once; only create one window.
        if self.window.is_some() {
            return;
        }

        // `resumed` cannot return an error, so the fallible work lives in
        // `open_window` and any failure is reported here, in one place.
        match open_window(event_loop) {
            Ok((window, renderer, visuals)) => {
                self.window = Some(window);
                self.visuals = visuals;
                self.renderer = Some(renderer);
            }
            Err(error) => {
                // Keep the error for `main`, then stop the event loop.
                self.startup_error = Some(error);
                event_loop.exit();
            }
        }
    }

    /// Called for every event that belongs to one of our windows.
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                println!("Close button pressed, exiting.");
                event_loop.exit();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if is_exit_key(event.physical_key, event.state) {
                    println!("Escape pressed, exiting.");
                    event_loop.exit();
                } else if is_new_press(event.physical_key, event.state, event.repeat, KeyCode::F11)
                    && let Some(window) = &self.window
                {
                    toggle_fullscreen(window);
                } else if is_new_press(event.physical_key, event.state, event.repeat, KeyCode::KeyP)
                {
                    self.camera.toggle_projection();
                    println!("Camera: {} · 1 unit = 1 m", self.camera.projection);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.camera.zoom(scroll_steps(delta));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if matches!(button, MouseButton::Middle | MouseButton::Right) {
                    self.pan_drag.held = state == ElementState::Pressed;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some((dx, dy)) = self.pan_drag.cursor_moved(position)
                    && let Some(renderer) = &self.renderer
                {
                    self.camera.pan(dx, dy, renderer.height() as f32);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                // Forget the old position so the next move does not jump.
                self.pan_drag.last_cursor = None;
            }
            WindowEvent::Focused(false) => {
                // After Alt+Tab the button may be released over another app,
                // and we would never hear about it. So end the drag now.
                self.pan_drag.held = false;
            }
            WindowEvent::Resized(size) => {
                self.minimized = is_minimized(size);
                if self.minimized {
                    println!("Window minimized.");
                    return;
                }
                println!("Window resized to {}x{}.", size.width, size.height);
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                }
                // Ask for a new frame so the window shows the new size right
                // away. This also restarts the frame loop after a minimize.
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.draw_frame(),
            // Ignore every other event for now.
            _ => {}
        }
    }
}

impl App {
    /// One step of the frame loop: advance time, update the scene, draw it,
    /// then ask for the next frame (like `requestAnimationFrame` in a browser).
    fn draw_frame(&mut self) {
        // Time since the previous frame. The first frame has none, so it is 0.
        let now = Instant::now();
        let delta_seconds = match self.last_frame {
            Some(previous) => now.duration_since(previous).as_secs_f32(),
            None => 0.0,
        };
        self.last_frame = Some(now);

        // Update: run the systems on the scene data.
        scene::spin(&mut self.spinners, delta_seconds);

        // Draw: one item for every part of every object.
        let mut items = Vec::new();
        for spinner in &self.spinners {
            let model_matrix = spinner.model_matrix();
            for visual in self.visuals.of(spinner.shape) {
                items.push(DrawItem {
                    mesh: visual.mesh,
                    texture: visual.texture,
                    model_matrix,
                });
            }
        }
        if let Some(renderer) = &mut self.renderer {
            let view_projection = self.camera.view_projection(renderer.aspect_ratio());
            renderer.render(view_projection, &items);
        }

        // Keep the loop going. vsync (Fifo) limits it to the monitor's refresh
        // rate. While minimized we stop asking; a resize restarts the loop.
        if !self.minimized
            && let Some(window) = &self.window
        {
            window.request_redraw();
        }
    }
}

/// Creates the window and the renderer, and loads everything the scene shows.
///
/// `anyhow::Result` can hold any error type. `.context(...)` wraps an error
/// with a sentence about what we were doing, so the final message reads
/// like "could not start the renderer: no graphics card (GPU) can ...".
fn open_window(event_loop: &ActiveEventLoop) -> anyhow::Result<(Arc<Window>, Renderer, Visuals)> {
    // Start in borderless fullscreen on the current monitor. `None` means
    // "whatever monitor the window is on", so it adapts to any screen size.
    let attributes = Window::default_attributes()
        .with_title(WINDOW_TITLE)
        .with_inner_size(LogicalSize::new(WINDOWED_WIDTH, WINDOWED_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_fullscreen(Some(Fullscreen::Borderless(None)));

    let window = event_loop
        .create_window(attributes)
        .context("could not create the window")?;
    let window = Arc::new(window);

    let mut renderer = Renderer::new(Arc::clone(&window), event_loop.owned_display_handle())
        .context("could not start the renderer")?;
    let visuals = load_visuals(&mut renderer).context("could not load the demo scene")?;

    Ok((window, renderer, visuals))
}

/// Loads the demo's files and uploads them to the GPU.
fn load_visuals(renderer: &mut Renderer) -> anyhow::Result<Visuals> {
    let checker = asset::load_image(&asset::asset_path(CUBE_TEXTURE))?;
    let cube = Visual {
        mesh: renderer.add_mesh(&MeshData::cube()),
        texture: renderer.add_texture(&checker)?,
    };

    // Colors are multiplied with the texture, so a white pixel leaves them as
    // they are. Used for model parts without an image.
    let white = renderer.add_texture(&ImageData::white())?;
    Ok(Visuals {
        cube: vec![cube],
        tree: load_model_visuals(renderer, TREE_MODEL, white)?,
        // `crate` is a reserved word in Rust, hence the longer name.
        wooden_crate: load_model_visuals(renderer, CRATE_MODEL, white)?,
        character: load_model_visuals(renderer, CHARACTER_MODEL, white)?,
    })
}

/// Loads one model file and uploads its meshes and images to the GPU.
fn load_model_visuals(
    renderer: &mut Renderer,
    file: &str,
    white: TextureId,
) -> anyhow::Result<Vec<Visual>> {
    let model = asset::load_model(&asset::asset_path(file))?;
    let triangles: usize = model.parts.iter().map(|p| p.mesh.triangle_count()).sum();
    println!(
        "Model {file}: {} parts, {triangles} triangles, {} images",
        model.parts.len(),
        model.images.len()
    );

    let mut textures = Vec::new();
    for image in &model.images {
        let texture = renderer
            .add_texture(image)
            .with_context(|| format!("could not use an image in {file}"))?;
        textures.push(texture);
    }
    Ok(model
        .parts
        .iter()
        .map(|part| Visual {
            mesh: renderer.add_mesh(&part.mesh),
            texture: part.image.map_or(white, |position| textures[position]),
        })
        .collect())
}

/// Returns `true` when the key event should close the app.
/// Uses the physical key so it works on any keyboard layout.
fn is_exit_key(key: PhysicalKey, state: ElementState) -> bool {
    key == PhysicalKey::Code(KeyCode::Escape) && state == ElementState::Pressed
}

/// Returns `true` for the first press of `wanted`. Holding a key down sends
/// repeated events; those are ignored so toggles do not flicker.
fn is_new_press(key: PhysicalKey, state: ElementState, repeat: bool, wanted: KeyCode) -> bool {
    key == PhysicalKey::Code(wanted) && state == ElementState::Pressed && !repeat
}

/// Turns a scroll event into zoom steps: positive = wheel rolled away from
/// you (zoom in), negative = toward you (zoom out).
fn scroll_steps(delta: MouseScrollDelta) -> f32 {
    match delta {
        MouseScrollDelta::LineDelta(_, lines) => lines,
        MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32 / PIXELS_PER_SCROLL_STEP,
    }
}

/// Switches between borderless fullscreen and a normal window.
fn toggle_fullscreen(window: &Window) {
    if window.fullscreen().is_some() {
        window.set_fullscreen(None);
    } else {
        window.set_fullscreen(Some(Fullscreen::Borderless(None)));
    }
}

/// Returning `anyhow::Result` from `main` makes Rust print the error (and its
/// causes) and exit with a failure code if something goes wrong.
fn main() -> anyhow::Result<()> {
    let event_loop = EventLoop::new().context("could not start the event loop")?;

    // `Wait` sleeps until the next event arrives. The frame loop still runs
    // every frame, because each frame requests the next redraw itself.
    event_loop.set_control_flow(ControlFlow::Wait);

    // `..Default::default()` fills every field not listed with its default.
    let mut app = App {
        spinners: scene::demo_spinners(),
        ..Default::default()
    };
    event_loop
        .run_app(&mut app)
        .context("the event loop stopped with an error")?;

    // `match` on an `Option`: `Some` carries a value, `None` is empty, like
    // a value that may be `null` in JavaScript, but checked by the compiler.
    match app.startup_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_press_exits() {
        let escape = PhysicalKey::Code(KeyCode::Escape);
        assert!(is_exit_key(escape, ElementState::Pressed));
    }

    #[test]
    fn escape_release_does_not_exit() {
        let escape = PhysicalKey::Code(KeyCode::Escape);
        assert!(!is_exit_key(escape, ElementState::Released));
    }

    #[test]
    fn other_keys_do_not_exit() {
        let space = PhysicalKey::Code(KeyCode::Space);
        assert!(!is_exit_key(space, ElementState::Pressed));
    }

    #[test]
    fn first_press_counts() {
        let f11 = PhysicalKey::Code(KeyCode::F11);
        assert!(is_new_press(
            f11,
            ElementState::Pressed,
            false,
            KeyCode::F11
        ));
    }

    #[test]
    fn repeats_releases_and_other_keys_do_not_count() {
        let f11 = PhysicalKey::Code(KeyCode::F11);
        assert!(!is_new_press(
            f11,
            ElementState::Pressed,
            true,
            KeyCode::F11
        ));
        assert!(!is_new_press(
            f11,
            ElementState::Released,
            false,
            KeyCode::F11
        ));
        assert!(!is_new_press(
            f11,
            ElementState::Pressed,
            false,
            KeyCode::KeyP
        ));
    }

    #[test]
    fn wheel_and_touchpad_scroll_agree() {
        assert_eq!(scroll_steps(MouseScrollDelta::LineDelta(0.0, 1.0)), 1.0);
        let pixels = PhysicalPosition::new(0.0, PIXELS_PER_SCROLL_STEP as f64);
        assert_eq!(scroll_steps(MouseScrollDelta::PixelDelta(pixels)), 1.0);
    }

    #[test]
    fn drag_reports_movement_only_while_held() {
        let mut drag = PanDrag::default();
        assert_eq!(drag.cursor_moved(PhysicalPosition::new(10.0, 10.0)), None);
        drag.held = true;
        assert_eq!(
            drag.cursor_moved(PhysicalPosition::new(15.0, 7.0)),
            Some((5.0, -3.0))
        );
        drag.held = false;
        assert_eq!(drag.cursor_moved(PhysicalPosition::new(30.0, 30.0)), None);
    }

    #[test]
    fn drag_does_not_jump_after_the_cursor_returns() {
        let mut drag = PanDrag {
            held: true,
            ..Default::default()
        };
        // First position after entering the window: nothing to compare with yet.
        assert_eq!(drag.cursor_moved(PhysicalPosition::new(500.0, 500.0)), None);
    }
}
