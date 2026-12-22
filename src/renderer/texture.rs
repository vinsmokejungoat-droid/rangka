//! Images on the GPU, and how shaders read them.

use super::RendererError;
use super::mipmap::{MipmapGenerator, mip_level_count};
use crate::asset::ImageData;

/// Color images are stored as sRGB, like every PNG or JPEG. With an `Srgb`
/// format the GPU converts each pixel to linear when the shader reads it, so
/// the shader can do math on real light values.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// An image in GPU memory plus the bind group that plugs it into the shader.
pub struct Texture {
    /// Keeps the GPU memory alive while the bind group uses it.
    _texture: wgpu::Texture,
    pub bind_group: wgpu::BindGroup,
}

/// Turns images into textures. Holds what all textures have in common.
pub struct TextureUploader {
    /// Shape of the texture slot, `@group(2)` in the shader.
    pub layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    mipmaps: MipmapGenerator,
}

impl TextureUploader {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            layout: create_texture_layout(device),
            sampler: create_sampler(device),
            mipmaps: MipmapGenerator::new(device),
        }
    }

    /// Copies `image` to the GPU, with all its mipmaps.
    ///
    /// Fails if the image is larger than the GPU connection allows. Without
    /// this check wgpu would stop the whole program.
    pub fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &ImageData,
    ) -> Result<Texture, RendererError> {
        check_size(
            image.width,
            image.height,
            device.limits().max_texture_dimension_2d,
        )?;

        let size = wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("color texture"),
            size,
            mip_level_count: mip_level_count(image.width, image.height),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            // Shaders read it, we copy the image into it, and the mipmap
            // generator draws into its smaller levels.
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        // Level 0 is the image itself; the other levels are made from it.
        queue.write_texture(
            texture.as_image_copy(),
            &image.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                // 4 bytes per pixel: red, green, blue, alpha.
                bytes_per_row: Some(4 * image.width),
                rows_per_image: None,
            },
            size,
        );
        self.mipmaps.generate(device, queue, &texture);

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("color texture"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });

        Ok(Texture {
            _texture: texture,
            bind_group,
        })
    }
}

/// Layout of a texture bind group: the image at binding 0 and the sampler
/// at binding 1, both read by the fragment shader.
pub fn create_texture_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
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

/// Checks that neither side of an image is longer than `max` pixels.
fn check_size(width: u32, height: u32, max: u32) -> Result<(), RendererError> {
    if width > max || height > max {
        return Err(RendererError::TextureTooLarge { width, height, max });
    }
    Ok(())
}

/// The rules for reading a texture. One sampler can be shared by many textures.
fn create_sampler(device: &wgpu::Device) -> wgpu::Sampler {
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
        // Fade between two mipmap levels, so the switch is not visible.
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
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
