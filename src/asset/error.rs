//! Everything that can go wrong while loading an asset.

use std::path::PathBuf;

use super::ModelError;

/// Why an asset could not be loaded.
///
/// Unlike `RendererError`, these variants carry extra data (the file path),
/// so the message can say *which* file failed. `.path.display()` in the
/// message reads that field (a path is not always valid text, so it needs
/// `display()` to be printed). `#[source]` marks the cause.
#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("could not read {}", .path.display())]
    Read {
        path: PathBuf,
        #[source]
        cause: std::io::Error,
    },

    #[error("could not decode the image {}", .path.display())]
    Decode {
        path: PathBuf,
        #[source]
        cause: image::ImageError,
    },

    #[error("could not load the model {}", .path.display())]
    Model {
        path: PathBuf,
        #[source]
        cause: ModelError,
    },
}
