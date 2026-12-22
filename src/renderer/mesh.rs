//! Shapes on the GPU, and how the pipeline reads their vertices.

use wgpu::util::DeviceExt;

use crate::asset::{MeshData, Vertex};

/// Where each field sits inside one vertex.
/// Location 0 = position, 1 = color, 2 = uv (matches the shader).
const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];

/// Tells the pipeline how to step through the vertex buffer.
pub fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

/// A shape stored in GPU memory, ready to be drawn.
pub struct Mesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
}

impl Mesh {
    /// Copies the vertices and indices into GPU memory.
    pub fn from_data(device: &wgpu::Device, data: &MeshData) -> Self {
        Self {
            vertex_buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh vertices"),
                contents: bytemuck::cast_slice(&data.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            index_buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh indices"),
                contents: bytemuck::cast_slice(&data.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            index_count: data.indices.len() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_is_eight_tightly_packed_floats() {
        // 3 position + 3 color + 2 uv floats, 4 bytes each, no padding.
        assert_eq!(size_of::<Vertex>(), 32);
        assert_eq!(vertex_layout().array_stride, 32);
    }

    #[test]
    fn vertex_attributes_match_shader_locations() {
        let [position, color, uv] = ATTRIBUTES;
        assert_eq!((position.shader_location, position.offset), (0, 0));
        assert_eq!((color.shader_location, color.offset), (1, 12));
        assert_eq!((uv.shader_location, uv.offset), (2, 24));
    }
}
