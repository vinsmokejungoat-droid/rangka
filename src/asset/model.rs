//! Reading 3D models from `.glb` files (binary glTF 2.0).
//!
//! A glTF file is a small scene: nodes form a tree, like elements in an HTML
//! page. Each node has a position, rotation and scale relative to its parent,
//! and may show a mesh. A mesh is split into primitives, one per material.

use std::path::Path;

use glam::{Mat4, Vec3};

use super::{AssetError, MeshData, Vertex, read_file};

/// What is wrong with a model file.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("the file is not a valid glTF model")]
    Gltf(#[from] gltf::Error),

    #[error("the shape data is missing or incomplete (only self-contained .glb files work)")]
    MissingData,

    #[error("the model contains no triangles")]
    NoTriangles,
}

/// Reads a `.glb` file. Returns one mesh per glTF primitive, all placed
/// relative to the model's own origin.
pub fn load_model(path: &Path) -> Result<Vec<MeshData>, AssetError> {
    decode_model(&read_file(path)?).map_err(|cause| AssetError::Model {
        path: path.to_path_buf(),
        cause,
    })
}

/// Decodes the bytes of a `.glb` file that are already in memory.
fn decode_model(bytes: &[u8]) -> Result<Vec<MeshData>, ModelError> {
    let file = gltf::Gltf::from_slice(bytes)?;
    // A .glb keeps all its numbers in one binary block, the "blob".
    let blob = file.blob.as_deref().unwrap_or_default();
    // Without this check a cut-off file would crash the reader below.
    if file.buffers().any(|buffer| {
        !matches!(buffer.source(), gltf::buffer::Source::Bin) || buffer.length() > blob.len()
    }) {
        return Err(ModelError::MissingData);
    }

    let mut meshes = Vec::new();
    // A file can hold several scenes; show the default one, else the first.
    if let Some(scene) = file.default_scene().or_else(|| file.scenes().next()) {
        for node in scene.nodes() {
            add_node(&node, Mat4::IDENTITY, blob, &mut meshes);
        }
    }
    if meshes.is_empty() {
        return Err(ModelError::NoTriangles);
    }
    Ok(meshes)
}

/// Adds the meshes of `node` and, by calling itself, of everything below it.
fn add_node(node: &gltf::Node, parent: Mat4, blob: &[u8], meshes: &mut Vec<MeshData>) {
    // Parent first, then this node: a child moves along with its parent.
    let transform = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
    if let Some(mesh) = node.mesh() {
        meshes.extend(
            mesh.primitives()
                .filter_map(|primitive| read_primitive(&primitive, transform, blob)),
        );
    }
    for child in node.children() {
        add_node(&child, transform, blob, meshes);
    }
}

/// Reads one primitive and moves it to its place in the model. Returns
/// `None` if there is nothing to draw as separate triangles.
fn read_primitive(primitive: &gltf::Primitive, transform: Mat4, blob: &[u8]) -> Option<MeshData> {
    if primitive.mode() != gltf::mesh::Mode::Triangles {
        eprintln!("Skipped a model part that is not made of separate triangles.");
        return None;
    }
    let reader = primitive.reader(|_| Some(blob));
    let positions = reader.read_positions()?;

    // Colors and UVs are optional in glTF. `Option::map` runs only on `Some`,
    // so a missing list becomes an empty one.
    let colors: Vec<[f32; 3]> = reader
        .read_colors(0)
        .map(|colors| colors.into_rgb_f32().collect())
        .unwrap_or_default();
    let uvs: Vec<[f32; 2]> = reader
        .read_tex_coords(0)
        .map(|uvs| uvs.into_f32().collect())
        .unwrap_or_default();

    // The material's base color tints the whole primitive.
    let [r, g, b, _] = primitive
        .material()
        .pbr_metallic_roughness()
        .base_color_factor();
    let base_color = Vec3::new(r, g, b);

    let vertices: Vec<Vertex> = positions
        .enumerate()
        .map(|(i, position)| {
            let color = colors.get(i).copied().map_or(Vec3::ONE, Vec3::from);
            Vertex {
                position: transform.transform_point3(position.into()).into(),
                color: (color * base_color).into(),
                uv: uvs.get(i).copied().unwrap_or_default(),
            }
        })
        .collect();

    // Without indices, every 3 vertices in a row form a triangle.
    let mut indices: Vec<u32> = match reader.read_indices() {
        Some(indices) => indices.into_u32().collect(),
        None => (0..vertices.len() as u32).collect(),
    };
    if indices.len() < 3 {
        return None;
    }
    // A mirrored node (negative scale) turns its triangles inside out. Swap
    // two corners of each one, so culling still hides the right side.
    if transform.determinant() < 0.0 {
        for triangle in indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
    }
    Some(MeshData { vertices, indices })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::asset_path;

    /// Builds a .glb with one triangle (corners at the origin, +X and +Y),
    /// shown by one node with the given extra JSON.
    fn triangle_glb(node: &str, buffer_length: usize) -> Vec<u8> {
        let corners: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let blob: &[u8] = bytemuck::cast_slice(&corners);
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],
            "nodes":[{{"mesh":0{node}}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"material":0}}]}}],
            "materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[1,0.5,0,1]}}}}],
            "buffers":[{{"byteLength":{buffer_length}}}],
            "bufferViews":[{{"buffer":0,"byteLength":36}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":3,
            "type":"VEC3","min":[0,0,0],"max":[1,1,0]}}]}}"#
        );
        while json.len() % 4 != 0 {
            json.push(' ');
        }
        let mut glb = Vec::new();
        glb.extend(b"glTF");
        glb.extend(2u32.to_le_bytes());
        glb.extend((28 + json.len() as u32 + blob.len() as u32).to_le_bytes());
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(json.as_bytes());
        glb.extend((blob.len() as u32).to_le_bytes());
        glb.extend(b"BIN\0");
        glb.extend(blob);
        glb
    }

    #[test]
    fn node_transform_and_base_color_are_applied() {
        let meshes = decode_model(&triangle_glb(r#","translation":[5,0,0]"#, 36)).unwrap();
        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].vertices[1].position, [6.0, 0.0, 0.0]);
        assert_eq!(meshes[0].vertices[1].color, [1.0, 0.5, 0.0]);
        // No indices in the file: they are filled in.
        assert_eq!(meshes[0].indices, [0, 1, 2]);
    }

    #[test]
    fn mirrored_nodes_keep_their_front_side() {
        let meshes = decode_model(&triangle_glb(r#","scale":[-1,1,1]"#, 36)).unwrap();
        assert_eq!(meshes[0].indices, [0, 2, 1]);
    }

    #[test]
    fn broken_files_are_errors_not_crashes() {
        assert!(matches!(
            decode_model(b"not a model"),
            Err(ModelError::Gltf(_))
        ));
        // The file promises more data than it contains.
        assert!(matches!(
            decode_model(&triangle_glb("", 9999)),
            Err(ModelError::MissingData)
        ));
    }

    #[test]
    fn tree_model_stands_on_the_ground() {
        let meshes = load_model(&asset_path("models/tree.glb")).unwrap();
        assert_eq!(meshes.len(), 2, "trunk and leaves");
        let heights = || {
            meshes
                .iter()
                .flat_map(|mesh| &mesh.vertices)
                .map(|vertex| vertex.position[1])
        };
        assert_eq!(heights().fold(f32::INFINITY, f32::min), 0.0);
        // The leaves' node lifts them by 0.55 m: 1.85 + 0.55 = 2.4.
        assert!((heights().fold(0.0, f32::max) - 2.4).abs() < 1e-5);
        for mesh in &meshes {
            assert!(
                mesh.indices
                    .iter()
                    .all(|&index| (index as usize) < mesh.vertices.len())
            );
        }
    }
}
