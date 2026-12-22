//! Loading files from disk into plain data the engine can use.
//!
//! This module only works on the CPU: it reads and decodes files. Sending the
//! result to the GPU is the renderer's job. Keeping the two apart means the
//! asset code can be tested without a GPU, and the renderer never touches files.

mod error;
mod image_data;
mod mesh_data;
mod model;

use std::path::{Path, PathBuf};

pub use error::AssetError;
pub use image_data::{ImageData, load_image};
pub use mesh_data::{MeshData, Vertex};
pub use model::{ModelError, load_model};

/// Full path of a file inside the project's `assets/` folder.
///
/// For now this points at the source folder, found at compile time through
/// `CARGO_MANIFEST_DIR` (the folder holding `Cargo.toml`), so `cargo run`
/// works from any directory. A proper asset system comes in Stage 6.
///
/// `relative` always uses `/`, on every operating system. Each part is added
/// on its own, so Windows gets `\` between all of them.
pub fn asset_path(relative: &str) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    for part in relative.split('/') {
        path.push(part);
    }
    path
}

/// Reads a whole file. A failure names the file.
fn read_file(path: &Path) -> Result<Vec<u8>, AssetError> {
    // `map_err` turns one error type into another, like `.catch(e => { throw
    // new AssetError(..., { cause: e }) })` in JavaScript.
    std::fs::read(path).map_err(|cause| AssetError::Read {
        path: path.to_path_buf(),
        cause,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_path_points_into_the_assets_folder() {
        let path = asset_path("textures/checker.png");
        // Walk the path from the end: file name first, then its folders.
        let parts: Vec<_> = path.iter().rev().take(3).collect();
        assert_eq!(parts, ["checker.png", "textures", "assets"]);
        assert!(path.is_file(), "{} is missing", path.display());
    }
}
