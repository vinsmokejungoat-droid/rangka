//! Reading 3D models from `.glb` files (binary glTF 2.0).
//!
//! A glTF file is a small scene: nodes form a tree, like elements in an HTML
//! page. Each node has a position, rotation and scale relative to its parent,
//! and may show a mesh. A mesh is split into primitives, one per material.
//! A material says how a surface looks; for now we use its base color and
//! base color image.

use std::collections::HashMap;
use std::path::Path;

use glam::{Mat4, Vec3};

use super::image_data::decode_image;
use super::{AssetError, ImageData, MeshData, Vertex, read_file};

/// A loaded model: its parts and the images on them.
#[derive(Debug, Default)]
pub struct Model {
    pub parts: Vec<ModelPart>,
    /// Every image is stored once, even if several parts use it.
    pub images: Vec<ImageData>,
}

/// One piece of a model that has a single material.
#[derive(Debug)]
pub struct ModelPart {
    /// Placed relative to the model's own origin.
    pub mesh: MeshData,
    /// Position of this part's image in `Model::images`, if it has one.
    pub image: Option<usize>,
}

/// What is wrong with a model file.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("the file is not a valid glTF model")]
    Gltf(#[from] gltf::Error),

    #[error("some of its data is missing (only self-contained .glb files work)")]
    MissingData,

    #[error("an image inside the model could not be decoded")]
    Image(#[from] image::ImageError),

    #[error("the model contains no triangles")]
    NoTriangles,
}

/// Reads a `.glb` file. Every glTF primitive becomes one `ModelPart`.
pub fn load_model(path: &Path) -> Result<Model, AssetError> {
    decode_model(&read_file(path)?).map_err(|cause| AssetError::Model {
        path: path.to_path_buf(),
        cause,
    })
}

/// Decodes the bytes of a `.glb` file that are already in memory.
fn decode_model(bytes: &[u8]) -> Result<Model, ModelError> {
    let file = gltf::Gltf::from_slice(bytes)?;
    // A .glb keeps all its numbers in one binary block, the "blob".
    let blob = file.blob.as_deref().unwrap_or_default();
    // Without this check a cut-off file would crash the reader below.
    if file.buffers().any(|buffer| {
        !matches!(buffer.source(), gltf::buffer::Source::Bin) || buffer.length() > blob.len()
    }) {
        return Err(ModelError::MissingData);
    }

    let mut loader = Loader {
        blob,
        model: Model::default(),
        image_positions: HashMap::new(),
    };
    // A file can hold several scenes; show the default one, else the first.
    if let Some(scene) = file.default_scene().or_else(|| file.scenes().next()) {
        for node in scene.nodes() {
            loader.add_node(&node, Mat4::IDENTITY)?;
        }
    }
    if loader.model.parts.is_empty() {
        return Err(ModelError::NoTriangles);
    }
    Ok(loader.model)
}

/// Collects the parts and images while walking through the nodes.
///
/// `'a` is a lifetime: it says the loader only borrows the file's bytes, so
/// it may not outlive them.
struct Loader<'a> {
    blob: &'a [u8],
    model: Model,
    /// glTF image number -> position in `model.images`, for images we have
    /// already decoded.
    image_positions: HashMap<usize, usize>,
}

impl Loader<'_> {
    /// Adds the meshes of `node` and, by calling itself, of everything below it.
    fn add_node(&mut self, node: &gltf::Node, parent: Mat4) -> Result<(), ModelError> {
        // Parent first, then this node: a child moves along with its parent.
        let transform = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                let Some(mesh) = read_primitive(&primitive, transform, self.blob) else {
                    continue;
                };
                let image = match base_color_texture(&primitive) {
                    Some(info) => Some(self.add_image(&info.texture().source())?),
                    None => None,
                };
                self.model.parts.push(ModelPart { mesh, image });
            }
        }
        for child in node.children() {
            self.add_node(&child, transform)?;
        }
        Ok(())
    }

    /// Decodes an image stored inside the file, unless we already have it.
    /// Returns its position in `model.images`.
    fn add_image(&mut self, image: &gltf::Image) -> Result<usize, ModelError> {
        if let Some(&position) = self.image_positions.get(&image.index()) {
            return Ok(position);
        }
        // A "view" is a slice of the blob; here it holds a whole PNG or JPEG.
        let gltf::image::Source::View { view, .. } = image.source() else {
            return Err(ModelError::MissingData);
        };
        let bytes = self
            .blob
            .get(view.offset()..view.offset() + view.length())
            .ok_or(ModelError::MissingData)?;
        self.model.images.push(decode_image(bytes)?);
        let position = self.model.images.len() - 1;
        self.image_positions.insert(image.index(), position);
        Ok(position)
    }
}

/// The image that gives a primitive its color, if its material has one.
fn base_color_texture<'a>(primitive: &gltf::Primitive<'a>) -> Option<gltf::texture::Info<'a>> {
    primitive
        .material()
        .pbr_metallic_roughness()
        .base_color_texture()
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
    // A mesh can have several sets of UVs; the material says which to use.
    let uv_set = base_color_texture(primitive).map_or(0, |info| info.tex_coord());
    let uvs: Vec<[f32; 2]> = reader
        .read_tex_coords(uv_set)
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
        let model = decode_model(&triangle_glb(r#","translation":[5,0,0]"#, 36)).unwrap();
        assert_eq!(model.parts.len(), 1);
        let mesh = &model.parts[0].mesh;
        assert_eq!(mesh.vertices[1].position, [6.0, 0.0, 0.0]);
        assert_eq!(mesh.vertices[1].color, [1.0, 0.5, 0.0]);
        // No indices in the file: they are filled in.
        assert_eq!(mesh.indices, [0, 1, 2]);
        assert!(model.parts[0].image.is_none());
    }

    #[test]
    fn mirrored_nodes_keep_their_front_side() {
        let model = decode_model(&triangle_glb(r#","scale":[-1,1,1]"#, 36)).unwrap();
        assert_eq!(model.parts[0].mesh.indices, [0, 2, 1]);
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
        let model = load_model(&asset_path("models/tree.glb")).unwrap();
        assert_eq!(model.parts.len(), 2, "trunk and leaves");
        let heights = || {
            model
                .parts
                .iter()
                .flat_map(|part| &part.mesh.vertices)
                .map(|vertex| vertex.position[1])
        };
        assert_eq!(heights().fold(f32::INFINITY, f32::min), 0.0);
        // The leaves' node lifts them by 0.55 m: 1.85 + 0.55 = 2.4.
        assert!((heights().fold(0.0, f32::max) - 2.4).abs() < 1e-5);
        for ModelPart { mesh, .. } in &model.parts {
            assert!(
                mesh.indices
                    .iter()
                    .all(|&index| (index as usize) < mesh.vertices.len())
            );
        }
    }

    #[test]
    fn crate_model_brings_its_own_image() {
        let model = load_model(&asset_path("models/crate.glb")).unwrap();
        assert_eq!(model.parts.len(), 1);
        assert_eq!(model.parts[0].image, Some(0));
        assert_eq!((model.images[0].width, model.images[0].height), (256, 256));
        // The UVs are read too: together they cover the whole image.
        let uvs: Vec<_> = model.parts[0].mesh.vertices.iter().map(|v| v.uv).collect();
        assert!(uvs.contains(&[0.0, 0.0]) && uvs.contains(&[1.0, 1.0]));
    }

    #[test]
    fn character_parts_share_one_image_and_fit_together() {
        let model = load_model(&asset_path("models/character.glb")).unwrap();
        assert_eq!(model.parts.len(), 7);
        assert_eq!(model.images.len(), 1);
        assert!(model.parts.iter().all(|part| part.image == Some(0)));

        // Every part hangs under the body node. If parent transforms were
        // ignored, the feet would not touch the ground.
        let mut lowest = f32::INFINITY;
        let mut highest = f32::NEG_INFINITY;
        for vertex in model.parts.iter().flat_map(|part| &part.mesh.vertices) {
            lowest = lowest.min(vertex.position[1]);
            highest = highest.max(vertex.position[1]);
        }
        assert!(lowest.abs() < 1e-5, "feet at {lowest} m");
        assert!((1.6..1.9).contains(&highest), "{highest} m tall");
    }

    #[test]
    fn an_image_used_twice_is_stored_once() {
        let bytes = std::fs::read(asset_path("models/crate.glb")).unwrap();
        let file = gltf::Gltf::from_slice(&bytes).unwrap();
        let mut loader = Loader {
            blob: file.blob.as_deref().unwrap(),
            model: Model::default(),
            image_positions: HashMap::new(),
        };
        for node in file.nodes().chain(file.nodes()) {
            loader.add_node(&node, Mat4::IDENTITY).unwrap();
        }
        assert_eq!(loader.model.parts.len(), 2);
        assert_eq!(loader.model.images.len(), 1);
    }
}
