// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context::Context;
use super::*;
use std::path::Path;
#[derive(Clone)]
pub struct TextureArray
{
    texture: Texture,
    layers:  u32,
}

pub fn load_array(context: &Context, paths: &[impl AsRef<Path>],) -> Result<TextureArray, TextureError>
{
    load_array_with(context, paths, LoadOptions::default())
}

pub fn load_array_with(
    context: &Context,
    paths: &[impl AsRef<Path>],
    options: LoadOptions,
) -> Result<TextureArray, TextureError>
{
    if paths.is_empty()
    {
        return Err(TextureError::EmptyArray);
    }

    let images = paths
        .iter()
        .map(|path| image::open(path)
            .map(|image| image.to_rgba8()))
        .collect::<Result<Vec<_>, _>>()?;

    let (width, height) = images[0].dimensions();

    if let Some((layer, image)) = images
        .iter()
        .enumerate()
        .find(|(_, image)| image.dimensions() != (width, height))
    {
        return Err(TextureError::DimensionMismatch
            {
                layer,
                expected: (width, height),
                actual:   image.dimensions(),
            });
    }

    let layers = u32::try_from(images.len())
        .map_err(|_| TextureError::LayerCountTooBig
        {
            limit: context.device().limits().max_texture_array_layers,
            count: u32::MAX
        })?;
    let limits = context.device().limits();

    if layers > limits.max_texture_array_layers
    {
        return Err(TextureError::LayerCountTooBig
            {
                limit: limits.max_texture_array_layers,
                count: layers
            });
    }

    options.validate(width, height, context.device().limits().max_texture_dimension_2d)?;

    #[cfg(feature="profiling-metrics")]
    let _metrics=crate::profiling::mask_foreign(context);
    let dst_tex = context
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label:     options.label,
            dimension: wgpu::TextureDimension::D2,
            format: match options.color_space
            {
                ColorSpace::Srgb   => wgpu::TextureFormat::Rgba8UnormSrgb,
                ColorSpace::Linear => wgpu::TextureFormat::Rgba8Unorm,
            },
            size: wgpu::Extent3d
            {
                width,
                height,
                depth_or_array_layers: layers
            },
            sample_count:    1,
            mip_level_count: options.mipmaps.level_count(width, height)?,
            usage:           wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats:    &[]
        });
    crate::velum_operation!(texture_creations);
    for (layer, image) in images.iter().enumerate()
    {
        context
            .queue()
            .write_texture(
            wgpu::TexelCopyTextureInfoBase
            {
                texture:   &dst_tex,
                mip_level: 0,
                origin: wgpu::Origin3d
                {
                    x: 0,
                    y: 0,
                    z: layer as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            image.as_raw(),
            wgpu::TexelCopyBufferLayout
            {
                offset:         0,
                bytes_per_row:  Some(4 * width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d
            {
                width,
                height,
                depth_or_array_layers: 1,
                // Une couche par écriture.
            },
        );
        crate::backend::report::record_texture_write(context, image.as_raw().len() as u64);
    }

    Ok(TextureArray
        {
            texture: Texture::from_raw(context, dst_tex),
            layers
        })
}

pub fn array_view(array: &TextureArray) -> TextureView
{
    view(
        &array.texture,
        &wgpu::TextureViewDescriptor
        {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        },
    )
}

impl TextureArray
{
    pub fn texture(&self) -> &Texture
    {
        &self.texture
    }
    pub fn layers(&self) -> u32
    {
        self.layers
    }
}

impl TextureArray
{
    pub fn from_texture(texture: Texture) -> Result<Self, TextureError>
    {
        if texture.as_raw().dimension()        != wgpu::TextureDimension::D2
            || texture.as_raw().sample_count() != 1
        {
            return Err(TextureError::InvalidArrayTexture);
        }
        let layers = texture.as_raw().depth_or_array_layers();
        Ok(Self
            {
                texture,
                layers
            })
    }
}
