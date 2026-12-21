mod camera;
mod renderer;
mod scene;

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::error::EventLoopError;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use renderer::{Renderer, is_minimized};
use scene::Spinner;

const WINDOW_TITLE: &str = "Rangka";
/// Size used when the app leaves fullscreen. Logical units, so it looks the
/// same on any display scale. Small enough for a 1280x800 logical laptop screen.
const WINDOWED_WIDTH: f64 = 960.0;
const WINDOWED_HEIGHT: f64 = 540.0;
const MIN_WIDTH: f64 = 320.0;
const MIN_HEIGHT: f64 = 240.0;

/// Holds everything the application owns while it runs.
#[derive(Default)]
struct App {
    /// The window does not exist until the OS tells us the app is resumed,
    /// so it starts as `None`. It is shared (`Arc`) with the renderer.
    window: Option<Arc<Window>>,
    /// Created right after the window, because it needs the window to draw into.
    renderer: Option<Renderer>,
    /// The objects in the scene.
    spinners: Vec<Spinner>,
    /// When the previous frame was drawn; `None` before the first frame.
    last_frame: Option<Instant>,
    /// While minimized there is nothing to draw, so the frame loop pauses.
    minimized: bool,
}

impl ApplicationHandler for App {
    /// Called when the app is ready to show something. This is the
    /// recommended place to create the window (required on Android).
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // `resumed` can be called more than once; only create one window.
        if self.window.is_some() {
            return;
        }

        // Start in borderless fullscreen on the current monitor. `None` means
        // "whatever monitor the window is on", so it adapts to any screen size.
        let attributes = Window::default_attributes()
            .with_title(WINDOW_TITLE)
            .with_inner_size(LogicalSize::new(WINDOWED_WIDTH, WINDOWED_HEIGHT))
            .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
            .with_fullscreen(Some(Fullscreen::Borderless(None)));

        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                eprintln!("Failed to create window: {error}");
                event_loop.exit();
                return;
            }
        };

        match Renderer::new(Arc::clone(&window), event_loop.owned_display_handle()) {
            Ok(renderer) => self.renderer = Some(renderer),
            Err(error) => {
                eprintln!("Failed to start the renderer: {error}");
                event_loop.exit();
                return;
            }
        }

        self.window = Some(window);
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
                } else if is_fullscreen_toggle_key(event.physical_key, event.state, event.repeat)
                    && let Some(window) = &self.window
                {
                    toggle_fullscreen(window);
                }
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

        // Draw: one model matrix per object.
        let model_matrices: Vec<_> = self.spinners.iter().map(Spinner::model_matrix).collect();
        if let Some(renderer) = &mut self.renderer {
            renderer.render(&model_matrices);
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

/// Returns `true` when the key event should close the app.
/// Uses the physical key so it works on any keyboard layout.
fn is_exit_key(key: PhysicalKey, state: ElementState) -> bool {
    key == PhysicalKey::Code(KeyCode::Escape) && state == ElementState::Pressed
}

/// Returns `true` when the key event should switch fullscreen on or off.
/// Holding the key down sends repeated events; only the first press counts.
fn is_fullscreen_toggle_key(key: PhysicalKey, state: ElementState, repeat: bool) -> bool {
    key == PhysicalKey::Code(KeyCode::F11) && state == ElementState::Pressed && !repeat
}

/// Switches between borderless fullscreen and a normal window.
fn toggle_fullscreen(window: &Window) {
    if window.fullscreen().is_some() {
        window.set_fullscreen(None);
    } else {
        window.set_fullscreen(Some(Fullscreen::Borderless(None)));
    }
}

fn main() -> Result<(), EventLoopError> {
    let event_loop = EventLoop::new()?;

    // `Wait` sleeps until the next event arrives. The frame loop still runs
    // every frame, because each frame requests the next redraw itself.
    event_loop.set_control_flow(ControlFlow::Wait);

    // `..Default::default()` fills every field not listed with its default.
    let mut app = App {
        spinners: scene::demo_spinners(),
        ..Default::default()
    };
    event_loop.run_app(&mut app)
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
    fn f11_press_toggles_fullscreen() {
        let f11 = PhysicalKey::Code(KeyCode::F11);
        assert!(is_fullscreen_toggle_key(f11, ElementState::Pressed, false));
    }

    #[test]
    fn f11_held_down_toggles_only_once() {
        let f11 = PhysicalKey::Code(KeyCode::F11);
        assert!(!is_fullscreen_toggle_key(f11, ElementState::Pressed, true));
        assert!(!is_fullscreen_toggle_key(
            f11,
            ElementState::Released,
            false
        ));
    }
}
