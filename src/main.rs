use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::error::EventLoopError;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const WINDOW_TITLE: &str = "Rangka";
const INITIAL_WIDTH: f64 = 1280.0;
const INITIAL_HEIGHT: f64 = 720.0;
const MIN_WIDTH: f64 = 320.0;
const MIN_HEIGHT: f64 = 240.0;

/// Holds everything the application owns while it runs.
#[derive(Default)]
struct App {
    /// The window does not exist until the OS tells us the app is resumed,
    /// so it starts as `None`.
    window: Option<Window>,
}

impl ApplicationHandler for App {
    /// Called when the app is ready to show something. This is the
    /// recommended place to create the window (required on Android).
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // `resumed` can be called more than once; only create one window.
        if self.window.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title(WINDOW_TITLE)
            .with_inner_size(LogicalSize::new(INITIAL_WIDTH, INITIAL_HEIGHT))
            .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT));

        match event_loop.create_window(attributes) {
            Ok(window) => self.window = Some(window),
            Err(error) => {
                eprintln!("Failed to create window: {error}");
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
                }
            }
            WindowEvent::Resized(size) => {
                if is_minimized(size) {
                    println!("Window minimized.");
                } else {
                    println!("Window resized to {}x{}.", size.width, size.height);
                }
            }
            // Ignore every other event for now.
            _ => {}
        }
    }
}

/// Returns `true` when the key event should close the app.
/// Uses the physical key so it works on any keyboard layout.
fn is_exit_key(key: PhysicalKey, state: ElementState) -> bool {
    key == PhysicalKey::Code(KeyCode::Escape) && state == ElementState::Pressed
}

/// A minimized window reports a size of zero. Later, the renderer must
/// skip drawing in this case, because a zero-sized surface is invalid.
fn is_minimized(size: PhysicalSize<u32>) -> bool {
    size.width == 0 || size.height == 0
}

fn main() -> Result<(), EventLoopError> {
    let event_loop = EventLoop::new()?;

    // `Wait` sleeps until the next event arrives, so an idle window uses
    // almost no CPU. A game loop will switch to `Poll` once we render.
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = App::default();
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
    fn zero_size_means_minimized() {
        assert!(is_minimized(PhysicalSize::new(0, 0)));
        assert!(is_minimized(PhysicalSize::new(800, 0)));
        assert!(!is_minimized(PhysicalSize::new(800, 600)));
    }
}
