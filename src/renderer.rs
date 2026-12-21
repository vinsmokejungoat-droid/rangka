//! GPU rendering with wgpu.
//!
//! For now the renderer only clears the whole window to one color.

use std::error::Error;
use std::sync::Arc;

use winit::dpi::PhysicalSize;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

/// Background color used to clear the screen every frame.
/// Values are in linear color space, from 0.0 to 1.0.
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.02,
    g: 0.05,
    b: 0.12,
    a: 1.0,
};

/// Owns every GPU object needed to draw into one window.
pub struct Renderer {
    instance: wgpu::Instance,
    window: Arc<Window>,
    /// The part of the window that the GPU draws into.
    surface: wgpu::Surface<'static>,
    /// Our connection to the GPU, used to create resources.
    device: wgpu::Device,
    /// Sends finished work (command buffers) to the GPU.
    queue: wgpu::Queue,
    /// Size, pixel format and present mode of the surface.
    config: wgpu::SurfaceConfiguration,
}

impl Renderer {
    /// Connects to the GPU and prepares the window for drawing.
    pub fn new(window: Arc<Window>, display: OwnedDisplayHandle) -> Result<Self, Box<dyn Error>> {
        // 1. Instance: the entry point of wgpu. It picks a backend
        //    (DX12, Vulkan, Metal or GL) that works on this machine.
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(display),
        ));

        // 2. Surface: the window area the GPU will draw into.
        //    It keeps its own `Arc` clone, so the window lives as long as the surface.
        let surface = instance.create_surface(Arc::clone(&window))?;

        // 3. Adapter: one physical GPU that can draw to our surface.
        //    `request_adapter` is async; `block_on` waits for it to finish.
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;

        let info = adapter.get_info();
        println!("GPU: {} ({:?})", info.name, info.backend);

        // 4. Device and queue: our logical connection to the adapter.
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("rangka device"),
                ..Default::default()
            }))?;

        // 5. Surface configuration: size, pixel format and present mode.
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the GPU adapter cannot draw to this window")?;
        // Fifo waits for the monitor refresh (vsync). It is supported everywhere
        // and avoids drawing more frames than the screen can show.
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);

        Ok(Self {
            instance,
            window,
            surface,
            device,
            queue,
            config,
        })
    }

    /// Updates the surface to match a new window size.
    /// A zero size (minimized window) is ignored, because wgpu rejects it.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if is_minimized(size) {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Draws one frame and shows it on the screen.
    pub fn render(&mut self) {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Still usable: draw this frame, then reconfigure for the next one.
                self.draw_and_present(frame);
                self.surface.configure(&self.device, &self.config);
                return;
            }
            // Nothing to draw into right now; try again on the next frame.
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.recreate_surface();
                return;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                eprintln!("Validation error while getting the next frame.");
                return;
            }
        };

        self.draw_and_present(frame);
    }

    /// Records the drawing commands for one frame, sends them to the GPU
    /// and presents the result.
    fn draw_and_present(&self, frame: wgpu::SurfaceTexture) {
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // A command encoder records GPU commands, like writing a shopping list
        // before going to the store.
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame encoder"),
            });

        // A render pass with `LoadOp::Clear` fills the target with one color.
        // The pass borrows `encoder`, so it lives in its own block and is
        // dropped before `encoder.finish()`.
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(CLEAR_COLOR),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }

        self.queue.submit(Some(encoder.finish()));
        self.window.pre_present_notify();
        self.queue.present(frame);
    }

    /// Creates a new surface after the old one was lost (for example when
    /// the GPU driver restarts).
    fn recreate_surface(&mut self) {
        match self.instance.create_surface(Arc::clone(&self.window)) {
            Ok(surface) => {
                self.surface = surface;
                self.surface.configure(&self.device, &self.config);
            }
            Err(error) => eprintln!("Failed to recreate the surface: {error}"),
        }
    }
}

/// A minimized window reports a size of zero. A zero-sized surface is
/// invalid, so the renderer must skip resizing and drawing in that case.
pub fn is_minimized(size: PhysicalSize<u32>) -> bool {
    size.width == 0 || size.height == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_size_means_minimized() {
        assert!(is_minimized(PhysicalSize::new(0, 0)));
        assert!(is_minimized(PhysicalSize::new(800, 0)));
        assert!(!is_minimized(PhysicalSize::new(800, 600)));
    }
}
