//! Reading PNG and JPEG images into raw pixels.

use std::path::Path;

use super::{AssetError, read_file};

/// A decoded image: every pixel as 4 bytes (red, green, blue, alpha), row by
/// row from the top-left corner. Like `ImageData` from a browser canvas.
#[derive(Debug)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes.
    pub pixels: Vec<u8>,
}

impl ImageData {
    /// A single white pixel. Colors are multiplied with the texture, so this
    /// one changes nothing: use it for shapes that have no image.
    pub fn white() -> Self {
        Self {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        }
    }
}

/// Reads an image file from disk and decodes it.
pub fn load_image(path: &Path) -> Result<ImageData, AssetError> {
    decode_image(&read_file(path)?).map_err(|cause| AssetError::Decode {
        path: path.to_path_buf(),
        cause,
    })
}

/// Decodes PNG or JPEG bytes that are already in memory. The format is
/// guessed from the first bytes of the file, not from its name.
pub fn decode_image(bytes: &[u8]) -> Result<ImageData, image::ImageError> {
    // Whatever the file stores (gray, RGB, 16-bit...), convert it to 8-bit
    // RGBA, the one layout the renderer expects.
    let rgba = image::load_from_memory(bytes)?.into_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(ImageData {
        width,
        height,
        pixels: rgba.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io::Cursor;

    use super::*;
    use crate::asset::asset_path;

    /// Encodes a tiny 2 x 1 image (red, blue) as PNG bytes.
    fn tiny_png() -> Vec<u8> {
        let image = image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255])
            .expect("2 x 1 x 4 bytes");
        let mut bytes = Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("PNG encoding works in memory");
        bytes.into_inner()
    }

    #[test]
    fn decoding_keeps_size_and_pixels() {
        let image = decode_image(&tiny_png()).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.pixels, [255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn garbage_is_a_decode_error() {
        assert!(decode_image(b"definitely not a picture").is_err());
    }

    #[test]
    fn missing_file_names_the_path() {
        let path = asset_path("textures/does-not-exist.png");
        let error = load_image(&path).unwrap_err();
        assert!(matches!(error, AssetError::Read { .. }));
        assert!(error.to_string().contains("does-not-exist.png"));
        // The operating system's own message is kept as the cause.
        assert!(error.source().is_some());
    }

    #[test]
    fn checker_texture_loads() {
        let image = load_image(&asset_path("textures/checker.png")).unwrap();
        assert_eq!((image.width, image.height), (256, 256));
        assert_eq!(image.pixels.len(), 256 * 256 * 4);
    }
}
