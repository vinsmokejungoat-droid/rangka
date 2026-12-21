//! Vertex format and built-in shapes.

/// One corner of a shape, as the GPU reads it from the vertex buffer.
///
/// `#[repr(C)]` keeps the fields in this exact order in memory, with no
/// reordering by the compiler, so the GPU can read them byte by byte.
/// `Pod` and `Zeroable` (from bytemuck) promise the struct is plain data,
/// so it is safe to view it as a `&[u8]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    /// Position in meters. Y points up.
    pub position: [f32; 3],
    /// Color as red, green, blue, each from 0.0 to 1.0.
    pub color: [f32; 3],
}

impl Vertex {
    /// Describes where each field sits inside one vertex.
    /// Location 0 = position, location 1 = color (matches the shader).
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 2] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];

    /// Tells the pipeline how to step through the vertex buffer.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// Shorter way to write one vertex in the tables below.
const fn v(position: [f32; 3], color: [f32; 3]) -> Vertex {
    Vertex { position, color }
}

const RED: [f32; 3] = [0.9, 0.2, 0.2];
const CYAN: [f32; 3] = [0.2, 0.8, 0.8];
const GREEN: [f32; 3] = [0.3, 0.8, 0.3];
const MAGENTA: [f32; 3] = [0.8, 0.3, 0.8];
const BLUE: [f32; 3] = [0.2, 0.4, 0.9];
const YELLOW: [f32; 3] = [0.9, 0.8, 0.2];

/// A 1 x 1 x 1 meter cube centered on the origin, one color per face.
///
/// A cube has 8 corners, but each corner touches 3 faces with different
/// colors, so every face gets its own 4 vertices: 6 faces x 4 = 24 vertices.
/// Each face lists its corners counter-clockwise as seen from outside the
/// cube; the GPU uses that order to tell the front of a triangle from its back.
pub const CUBE_VERTICES: [Vertex; 24] = [
    // +X (right)
    v([0.5, -0.5, 0.5], RED),
    v([0.5, -0.5, -0.5], RED),
    v([0.5, 0.5, -0.5], RED),
    v([0.5, 0.5, 0.5], RED),
    // -X (left)
    v([-0.5, -0.5, -0.5], CYAN),
    v([-0.5, -0.5, 0.5], CYAN),
    v([-0.5, 0.5, 0.5], CYAN),
    v([-0.5, 0.5, -0.5], CYAN),
    // +Y (top)
    v([-0.5, 0.5, 0.5], GREEN),
    v([0.5, 0.5, 0.5], GREEN),
    v([0.5, 0.5, -0.5], GREEN),
    v([-0.5, 0.5, -0.5], GREEN),
    // -Y (bottom)
    v([-0.5, -0.5, -0.5], MAGENTA),
    v([0.5, -0.5, -0.5], MAGENTA),
    v([0.5, -0.5, 0.5], MAGENTA),
    v([-0.5, -0.5, 0.5], MAGENTA),
    // +Z (front)
    v([-0.5, -0.5, 0.5], BLUE),
    v([0.5, -0.5, 0.5], BLUE),
    v([0.5, 0.5, 0.5], BLUE),
    v([-0.5, 0.5, 0.5], BLUE),
    // -Z (back)
    v([0.5, -0.5, -0.5], YELLOW),
    v([-0.5, -0.5, -0.5], YELLOW),
    v([-0.5, 0.5, -0.5], YELLOW),
    v([0.5, 0.5, -0.5], YELLOW),
];

/// Which vertices form each triangle: 6 faces x 2 triangles x 3 corners = 36.
/// A face with corners 0, 1, 2, 3 is split into triangles (0, 1, 2) and (0, 2, 3).
#[rustfmt::skip]
pub const CUBE_INDICES: [u16; 36] = [
    0, 1, 2,    0, 2, 3,    // +X
    4, 5, 6,    4, 6, 7,    // -X
    8, 9, 10,   8, 10, 11,  // +Y
    12, 13, 14, 12, 14, 15, // -Y
    16, 17, 18, 16, 18, 19, // +Z
    20, 21, 22, 20, 22, 23, // -Z
];

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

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
    fn every_index_points_to_a_vertex() {
        for index in CUBE_INDICES {
            assert!((index as usize) < CUBE_VERTICES.len());
        }
    }

    #[test]
    fn cube_is_one_meter_wide() {
        for vertex in CUBE_VERTICES {
            for coordinate in vertex.position {
                assert_eq!(coordinate.abs(), 0.5);
            }
        }
    }

    #[test]
    fn every_triangle_faces_outward() {
        // Counter-clockwise corners give a normal (cross product) that points
        // away from the cube's center. Back-face culling relies on this.
        for triangle in CUBE_INDICES.chunks(3) {
            let [a, b, c] =
                [0, 1, 2].map(|i| Vec3::from(CUBE_VERTICES[triangle[i] as usize].position));
            let normal = (b - a).cross(c - a);
            let center = (a + b + c) / 3.0;
            assert!(
                normal.dot(center) > 0.0,
                "triangle {triangle:?} faces inward"
            );
        }
    }
}
