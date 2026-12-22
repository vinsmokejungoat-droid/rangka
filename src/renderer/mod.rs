//! GPU rendering with wgpu.
//!
//! For now the renderer draws the same textured cube several times, once for
//! every model matrix it is given, with a depth buffer.

mod depth;
mod error;
mod mesh;
mod texture;

use std::sync::Arc;

use glam::Mat4;
use wgpu::util::DeviceExt;
use winit::dpi::PhysicalSize;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use crate::asset::ImageData;
use depth::{DEPTH_FORMAT, create_depth_view};
pub use error::RendererError;
use mesh::{CUBE_INDICES, CUBE_VERTICES, Vertex};
use texture::{Texture, create_sampler};

/// Viewport background: medium gray like Blender, `#3A3A3A` in the editor
/// design (docs/EDITOR_DESIGN.md).
///
/// Hex colors are sRGB, but the GPU wants linear values here and converts them
/// back to sRGB when it writes to the screen. `#3A3A3A` = 58/255 = 0.227 in
/// sRGB, which is about 0.042 in linear (see `srgb_to_linear`).
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.042,
    g: 0.042,
    b: 0.042,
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
    /// Distance of each pixel from the camera. Same size as the surface.
    depth_view: wgpu::TextureView,
    /// The "recipe" for drawing: shaders, vertex layout and output format.
    pipeline: wgpu::RenderPipeline,
    /// The cube's corners, stored in GPU memory.
    vertex_buffer: wgpu::Buffer,
    /// Which corners form each triangle, stored in GPU memory.
    index_buffer: wgpu::Buffer,
    index_count: u32,
    /// Holds the camera matrix (a uniform: the same value for every vertex).
    camera_buffer: wgpu::Buffer,
    /// Connects `camera_buffer` to `@group(0) @binding(0)` in the shader.
    camera_bind_group: wgpu::BindGroup,
    /// Shape of the per-object slot, `@group(1)` in the shader.
    model_layout: wgpu::BindGroupLayout,
    /// One model uniform per object drawn. Grows when more objects arrive.
    objects: Vec<ObjectUniform>,
    /// The image on every face of the cube, `@group(2)` in the shader.
    cube_texture: Texture,
}

/// GPU data for one drawn object: its model matrix and the bind group that
/// plugs it into `@group(1) @binding(0)`.
struct ObjectUniform {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl Renderer {
    /// Connects to the GPU and prepares the window for drawing.
    /// `cube_texture` is the image shown on the cube's faces.
    ///
    /// Every `?` below returns a failure right away as a `RendererError`. For
    /// wgpu errors, `#[from]` does the conversion.
    pub fn new(
        window: Arc<Window>,
        display: OwnedDisplayHandle,
        cube_texture: &ImageData,
    ) -> Result<Self, RendererError> {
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
            .ok_or(RendererError::SurfaceNotSupported)?;
        // Prefer an sRGB format, so the GPU turns our linear colors into the
        // sRGB the monitor expects. The default is simply the first in the list.
        if let Some(srgb) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|format| format.is_srgb())
        {
            config.format = srgb;
        }
        println!("Surface format: {:?}", config.format);
        // Fifo waits for the monitor refresh (vsync). It is supported everywhere
        // and avoids drawing more frames than the screen can show.
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);

        // 6. Depth buffer, same size as the surface.
        let depth_view = create_depth_view(&device, config.width, config.height);

        // 7. Camera uniform: a small buffer holding one 4x4 matrix. It starts
        //    as the identity and gets the real matrix at the start of every frame.
        //    COPY_DST lets us overwrite it with `queue.write_buffer`.
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera uniform"),
            contents: bytemuck::bytes_of(&Mat4::IDENTITY),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // The layout describes the slot ("binding 0 holds a uniform buffer,
        // read by the vertex shader"); the bind group fills it with our buffer.
        let camera_layout = create_uniform_layout(&device, "camera bind group layout");
        let camera_bind_group =
            create_uniform_bind_group(&device, &camera_layout, &camera_buffer, "camera");

        // 8. Per-object slot. The buffers themselves are made in `render`,
        //    once we know how many objects there are.
        let model_layout = create_uniform_layout(&device, "model bind group layout");

        // 9. Texture slot, and the cube's image uploaded into it.
        let texture_layout = Texture::create_layout(&device);
        let sampler = create_sampler(&device);
        let cube_texture = Texture::from_image(
            &device,
            &queue,
            &texture_layout,
            &sampler,
            cube_texture,
            "cube texture",
        )?;

        // 10. Pipeline, plus the cube's vertices and indices in GPU memory.
        let pipeline = create_mesh_pipeline(
            &device,
            config.format,
            &[&camera_layout, &model_layout, &texture_layout],
        );
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube vertices"),
            contents: bytemuck::cast_slice(&CUBE_VERTICES),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube indices"),
            contents: bytemuck::cast_slice(&CUBE_INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });

        Ok(Self {
            instance,
            window,
            surface,
            device,
            queue,
            config,
            depth_view,
            pipeline,
            vertex_buffer,
            index_buffer,
            index_count: CUBE_INDICES.len() as u32,
            camera_buffer,
            camera_bind_group,
            model_layout,
            objects: Vec::new(),
            cube_texture,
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

        // The depth buffer must always match the surface size.
        self.depth_view = create_depth_view(&self.device, size.width, size.height);
    }

    /// Width divided by height of the area we draw into. The camera needs it
    /// to keep shapes in proportion.
    pub fn aspect_ratio(&self) -> f32 {
        self.config.width as f32 / self.config.height.max(1) as f32
    }

    /// Height of the area we draw into, in pixels.
    pub fn height(&self) -> u32 {
        self.config.height
    }

    /// Draws one frame and shows it on the screen.
    ///
    /// `view_projection` comes from the camera. Every matrix in
    /// `model_matrices` draws one cube, placed and turned by that matrix.
    /// The renderer does not know what kind of camera made the matrix.
    pub fn render(&mut self, view_projection: Mat4, model_matrices: &[Mat4]) {
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&view_projection));
        self.upload_model_matrices(model_matrices);
        let object_count = model_matrices.len();

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Still usable: draw this frame, then reconfigure for the next one.
                self.draw_and_present(frame, object_count);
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

        self.draw_and_present(frame, object_count);
    }

    /// Copies each model matrix into its own uniform buffer, creating new
    /// buffers the first time we see more objects than before.
    fn upload_model_matrices(&mut self, model_matrices: &[Mat4]) {
        while self.objects.len() < model_matrices.len() {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("model uniform"),
                size: size_of::<Mat4>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group =
                create_uniform_bind_group(&self.device, &self.model_layout, &buffer, "model");
            self.objects.push(ObjectUniform { buffer, bind_group });
        }

        // `zip` walks both lists side by side, like a loop over two arrays
        // with the same index.
        for (object, matrix) in self.objects.iter().zip(model_matrices) {
            self.queue
                .write_buffer(&object.buffer, 0, bytemuck::bytes_of(matrix));
        }
    }

    /// Records the drawing commands for one frame, sends them to the GPU
    /// and presents the result.
    fn draw_and_present(&self, frame: wgpu::SurfaceTexture, object_count: usize) {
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

        // The render pass first clears the color to the background and the
        // depth to 1.0 (farthest), then runs our draw commands on top.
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
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        // Not needed after this pass, so the GPU may throw it away.
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            // Shared by every object: pipeline, camera, texture and the cube mesh.
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_bind_group(2, &self.cube_texture.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);

            // Per object: swap in its model matrix, then draw the 36 indices.
            for object in &self.objects[..object_count] {
                pass.set_bind_group(1, &object.bind_group, &[]);
                pass.draw_indexed(0..self.index_count, 0, 0..1);
            }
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

/// Layout for a bind group holding one uniform buffer at binding 0, read by
/// the vertex shader. Used for both the camera and the per-object matrices.
fn create_uniform_layout(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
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
    })
}

/// Plugs `buffer` into binding 0 of a bind group with the given layout.
fn create_uniform_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// Builds the render pipeline that draws textured meshes.
///
/// `bind_group_layouts[n]` describes `@group(n)` in the shader:
/// 0 = camera, 1 = object, 2 = texture.
fn create_mesh_pipeline(
    device: &wgpu::Device,
    target_format: wgpu::TextureFormat,
    bind_group_layouts: &[&wgpu::BindGroupLayout],
) -> wgpu::RenderPipeline {
    // The WGSL file is embedded into the program at compile time.
    let shader = device.create_shader_module(wgpu::include_wgsl!("../../shaders/mesh.wgsl"));

    // The layout lists extra resources the shaders use (textures, uniforms).
    // wgpu wants `Option`s here (a group may be left empty), so wrap each one.
    let bind_group_layouts: Vec<_> = bind_group_layouts.iter().copied().map(Some).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("mesh pipeline layout"),
        bind_group_layouts: &bind_group_layouts,
        ..Default::default()
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("mesh pipeline"),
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
        primitive: wgpu::PrimitiveState {
            // Triangles whose corners appear counter-clockwise on screen face
            // the camera. The others face away and are skipped entirely
            // ("back-face culling"), which halves the work for closed shapes.
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        // Depth test: keep a pixel only if it is closer than what is already
        // there, then remember its distance.
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Converts one sRGB channel (0..=255, as in a hex color) to linear (0.0..=1.0).
/// This is the standard sRGB curve; wgpu applies the inverse on screen.
#[cfg(test)]
fn srgb_to_linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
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

    #[test]
    fn clear_color_is_the_design_gray() {
        // #3A3A3A from docs/EDITOR_DESIGN.md, converted to linear.
        let expected = srgb_to_linear(0x3A);
        for channel in [CLEAR_COLOR.r, CLEAR_COLOR.g, CLEAR_COLOR.b] {
            assert!(
                (channel - expected).abs() < 0.001,
                "{channel} vs {expected}"
            );
        }
    }
}
