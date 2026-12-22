//! Images on the GPU, and how shaders read them.

use wgpu::util::DeviceExt;

use super::RendererError;
use crate::asset::ImageData;

/// Color images are stored as sRGB, like every PNG or JPEG. With an `Srgb`
/// format the GPU converts each pixel to linear when the shader reads it, so
/// the shader can do math on real light values.
const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// An image in GPU memory plus the bind group that plugs it into the shader.
pub struct Texture {
    /// Keeps the GPU memory alive while the bind group uses it.
    _texture: wgpu::Texture,
    pub bind_group: wgpu::BindGroup,
}

impl Texture {
    /// Uploads `image` to the GPU and connects it, together with `sampler`,
    /// to a bind group shaped like `layout` (see `create_layout`).
    ///
    /// Fails if the image is larger than the GPU connection allows. Without
    /// this check wgpu would stop the whole program.
    pub fn from_image(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        image: &ImageData,
        label: &str,
    ) -> Result<Self, RendererError> {
        check_size(
            image.width,
            image.height,
            device.limits().max_texture_dimension_2d,
        )?;

        // Creates the texture and copies the pixels into it in one call.
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: image.width,
                    height: image.height,
                    depth_or_array_layers: 1,
                },
                // Only the full-size image for now; smaller copies (mipmaps)
                // come in a later step.
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: COLOR_FORMAT,
                // Shaders may read it. (Copying into it is added automatically.)
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &image.pixels,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });

        Ok(Self {
            _texture: texture,
            bind_group,
        })
    }

    /// Layout of a texture bind group: the image at binding 0 and the sampler
    /// at binding 1, both read by the fragment shader.
    pub fn create_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        })
    }
}

/// Checks that neither side of an image is longer than `max` pixels.
fn check_size(width: u32, height: u32, max: u32) -> Result<(), RendererError> {
    if width > max || height > max {
        return Err(RendererError::TextureTooLarge { width, height, max });
    }
    Ok(())
}

/// The rules for reading a texture. One sampler can be shared by many textures.
pub fn create_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("texture sampler"),
        // UVs outside 0..1 wrap around, so a texture can tile (repeat).
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        // Blend the 4 nearest pixels when a texture is shown bigger (mag) or
        // smaller (min) than its real size. `Nearest` would give the blocky
        // pixel-art look instead, like `image-rendering: pixelated` in CSS.
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_up_to_the_limit_are_accepted() {
        assert!(check_size(8192, 8192, 8192).is_ok());
    }

    #[test]
    fn one_side_too_long_is_an_error_with_both_sizes() {
        for (width, height) in [(9000, 16), (16, 9000)] {
            let message = check_size(width, height, 8192).unwrap_err().to_string();
            assert!(message.contains(&format!("{width}x{height}")));
            assert!(message.contains("8192x8192"));
        }
    }
}
