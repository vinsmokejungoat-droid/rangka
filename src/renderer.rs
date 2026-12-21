//! GPU rendering with wgpu.
//!
//! For now the renderer clears the window and draws one colored triangle.

use std::error::Error;
use std::sync::Arc;

use wgpu::util::DeviceExt;
use winit::dpi::PhysicalSize;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use crate::camera::aspect_corrected_projection;

/// One corner of a shape, as the GPU reads it from the vertex buffer.
///
/// `#[repr(C)]` keeps the fields in this exact order in memory, with no
/// reordering by the compiler, so the GPU can read them byte by byte.
/// `Pod` and `Zeroable` (from bytemuck) promise the struct is plain data,
/// so it is safe to view it as a `&[u8]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    /// Position in clip space: X and Y go from -1.0 to 1.0, Y points up.
    position: [f32; 3],
    /// Color as red, green, blue, each from 0.0 to 1.0.
    color: [f32; 3],
}

impl Vertex {
    /// Describes where each field sits inside one vertex.
    /// Location 0 = position, location 1 = color (matches the shader).
    const ATTRIBUTES: [wgpu::VertexAttribute; 2] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];

    /// Tells the pipeline how to step through the vertex buffer.
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// The three corners of our triangle, in counter-clockwise order.
const TRIANGLE: [Vertex; 3] = [
    Vertex {
        position: [0.0, 0.5, 0.0],
        color: [1.0, 0.0, 0.0],
    },
    Vertex {
        position: [-0.5, -0.5, 0.0],
        color: [0.0, 1.0, 0.0],
    },
    Vertex {
        position: [0.5, -0.5, 0.0],
        color: [0.0, 0.0, 1.0],
    },
];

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
    /// The "recipe" for drawing: shaders, vertex layout and output format.
    pipeline: wgpu::RenderPipeline,
    /// The triangle's vertices, stored in GPU memory.
    vertex_buffer: wgpu::Buffer,
    vertex_count: u32,
    /// Holds the camera matrix (a uniform: the same value for every vertex).
    camera_buffer: wgpu::Buffer,
    /// Connects `camera_buffer` to `@group(0) @binding(0)` in the shader.
    camera_bind_group: wgpu::BindGroup,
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

        // 6. Camera uniform: a small buffer holding one 4x4 matrix.
        //    COPY_DST lets us overwrite it later with `queue.write_buffer`.
        let projection = aspect_corrected_projection(config.width, config.height);
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera uniform"),
            contents: bytemuck::bytes_of(&projection),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // The layout describes the slot ("binding 0 holds a uniform buffer,
        // read by the vertex shader"); the bind group fills it with our buffer.
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("camera bind group layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera bind group"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        // 7. Pipeline and vertex buffer for the triangle.
        let pipeline = create_triangle_pipeline(&device, config.format, &camera_bind_group_layout);
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("triangle vertices"),
            contents: bytemuck::cast_slice(&TRIANGLE),
            usage: wgpu::BufferUsages::VERTEX,
        });

        Ok(Self {
            instance,
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            vertex_buffer,
            vertex_count: TRIANGLE.len() as u32,
            camera_buffer,
            camera_bind_group,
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

        // The window shape changed, so the projection must change too.
        let projection = aspect_corrected_projection(size.width, size.height);
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&projection));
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

        // A render pass with `LoadOp::Clear` first fills the target with one
        // color, then runs our draw commands on top.
        // The pass borrows `encoder`, so it lives in its own block and is
        // dropped before `encoder.finish()`.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main pass"),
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

            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            // Draw vertices 0, 1, 2 as one instance.
            pass.draw(0..self.vertex_count, 0..1);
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

/// Builds the render pipeline that draws colored triangles.
fn create_triangle_pipeline(
    device: &wgpu::Device,
    target_format: wgpu::TextureFormat,
    camera_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    // The WGSL file is embedded into the program at compile time.
    let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/triangle.wgsl"));

    // The layout lists extra resources the shaders use (textures, uniforms).
    // Group 0 is the camera; its position in this list is its group number.
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("triangle pipeline layout"),
        bind_group_layouts: &[Some(camera_layout)],
        ..Default::default()
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("triangle pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(Vertex::layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        // Default: every 3 vertices form one triangle, no face culling yet.
        primitive: wgpu::PrimitiveState::default(),
        // No depth buffer until stage 3.
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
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

    #[test]
    fn vertex_is_six_tightly_packed_floats() {
        // 3 floats position + 3 floats color, 4 bytes each, no padding.
        assert_eq!(size_of::<Vertex>(), 24);
        assert_eq!(Vertex::layout().array_stride, 24);
    }

    #[test]
    fn vertex_attributes_match_shader_locations() {
        let [position, color] = Vertex::ATTRIBUTES;
        assert_eq!((position.shader_location, position.offset), (0, 0));
        assert_eq!((color.shader_location, color.offset), (1, 12));
    }

    #[test]
    fn triangle_fits_on_screen() {
        for vertex in TRIANGLE {
            let [x, y, _] = vertex.position;
            assert!((-1.0..=1.0).contains(&x) && (-1.0..=1.0).contains(&y));
        }
    }
}
