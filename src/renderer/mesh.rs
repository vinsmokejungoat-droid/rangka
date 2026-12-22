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
    /// Color as red, green, blue, each from 0.0 to 1.0. Multiplied with the
    /// texture, so white shows the texture as it is.
    pub color: [f32; 3],
    /// Texture coordinate (UV): which point of the image lands on this corner.
    /// (0, 0) is the image's top-left corner, (1, 1) its bottom-right.
    pub uv: [f32; 2],
}

impl Vertex {
    /// Describes where each field sits inside one vertex.
    /// Location 0 = position, 1 = color, 2 = uv (matches the shader).
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];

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
const fn v(position: [f32; 3], color: [f32; 3], uv: [f32; 2]) -> Vertex {
    Vertex {
        position,
        color,
        uv,
    }
}

// The four corners of the image, named as seen on a face from outside.
const BOTTOM_LEFT: [f32; 2] = [0.0, 1.0];
const BOTTOM_RIGHT: [f32; 2] = [1.0, 1.0];
const TOP_RIGHT: [f32; 2] = [1.0, 0.0];
const TOP_LEFT: [f32; 2] = [0.0, 0.0];

const RED: [f32; 3] = [0.9, 0.2, 0.2];
const CYAN: [f32; 3] = [0.2, 0.8, 0.8];
const GREEN: [f32; 3] = [0.3, 0.8, 0.3];
const MAGENTA: [f32; 3] = [0.8, 0.3, 0.8];
const BLUE: [f32; 3] = [0.2, 0.4, 0.9];
const YELLOW: [f32; 3] = [0.9, 0.8, 0.2];

/// A 1 x 1 x 1 meter cube centered on the origin, one color per face, with
/// the whole texture stretched over each face.
///
/// A cube has 8 corners, but each corner touches 3 faces with different
/// colors and UVs, so every face gets its own 4 vertices: 6 x 4 = 24 vertices.
/// Each face lists its corners counter-clockwise as seen from outside the
/// cube (bottom-left, bottom-right, top-right, top-left); the GPU uses that
/// order to tell the front of a triangle from its back.
pub const CUBE_VERTICES: [Vertex; 24] = [
    // +X (right)
    v([0.5, -0.5, 0.5], RED, BOTTOM_LEFT),
    v([0.5, -0.5, -0.5], RED, BOTTOM_RIGHT),
    v([0.5, 0.5, -0.5], RED, TOP_RIGHT),
    v([0.5, 0.5, 0.5], RED, TOP_LEFT),
    // -X (left)
    v([-0.5, -0.5, -0.5], CYAN, BOTTOM_LEFT),
    v([-0.5, -0.5, 0.5], CYAN, BOTTOM_RIGHT),
    v([-0.5, 0.5, 0.5], CYAN, TOP_RIGHT),
    v([-0.5, 0.5, -0.5], CYAN, TOP_LEFT),
    // +Y (top)
    v([-0.5, 0.5, 0.5], GREEN, BOTTOM_LEFT),
    v([0.5, 0.5, 0.5], GREEN, BOTTOM_RIGHT),
    v([0.5, 0.5, -0.5], GREEN, TOP_RIGHT),
    v([-0.5, 0.5, -0.5], GREEN, TOP_LEFT),
    // -Y (bottom)
    v([-0.5, -0.5, -0.5], MAGENTA, BOTTOM_LEFT),
    v([0.5, -0.5, -0.5], MAGENTA, BOTTOM_RIGHT),
    v([0.5, -0.5, 0.5], MAGENTA, TOP_RIGHT),
    v([-0.5, -0.5, 0.5], MAGENTA, TOP_LEFT),
    // +Z (front)
    v([-0.5, -0.5, 0.5], BLUE, BOTTOM_LEFT),
    v([0.5, -0.5, 0.5], BLUE, BOTTOM_RIGHT),
    v([0.5, 0.5, 0.5], BLUE, TOP_RIGHT),
    v([-0.5, 0.5, 0.5], BLUE, TOP_LEFT),
    // -Z (back)
    v([0.5, -0.5, -0.5], YELLOW, BOTTOM_LEFT),
    v([-0.5, -0.5, -0.5], YELLOW, BOTTOM_RIGHT),
    v([-0.5, 0.5, -0.5], YELLOW, TOP_RIGHT),
    v([0.5, 0.5, -0.5], YELLOW, TOP_LEFT),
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
    fn vertex_is_eight_tightly_packed_floats() {
        // 3 position + 3 color + 2 uv floats, 4 bytes each, no padding.
        assert_eq!(size_of::<Vertex>(), 32);
        assert_eq!(Vertex::layout().array_stride, 32);
    }

    #[test]
    fn vertex_attributes_match_shader_locations() {
        let [position, color, uv] = Vertex::ATTRIBUTES;
        assert_eq!((position.shader_location, position.offset), (0, 0));
        assert_eq!((color.shader_location, color.offset), (1, 12));
        assert_eq!((uv.shader_location, uv.offset), (2, 24));
    }

    #[test]
    fn textures_are_upright_and_not_mirrored() {
        // On every face, moving right in the image (u grows) and up in the
        // image (v shrinks) must match right and up as seen from outside.
        // Then right x up points out of the cube, like a face's front.
        for face in CUBE_VERTICES.chunks(4) {
            let corner = |uv: [f32; 2]| {
                let vertex = face.iter().find(|vertex| vertex.uv == uv).unwrap();
                Vec3::from(vertex.position)
            };
            let right = corner(BOTTOM_RIGHT) - corner(BOTTOM_LEFT);
            let up = corner(TOP_LEFT) - corner(BOTTOM_LEFT);
            let center = (corner(BOTTOM_LEFT) + corner(TOP_RIGHT)) / 2.0;
            assert!(right.cross(up).dot(center) > 0.0, "face {face:?}");
        }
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
