// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context::Context;
use super::*;
use std::path::Path;
use image::GenericImageView;
pub fn load(context: &Context, path: impl AsRef<Path>) -> Result<Texture, TextureError>
{
    load_with(context, path, LoadOptions::default())
}

pub fn load_with(context: &Context, path: impl AsRef<Path>, options: LoadOptions) -> Result<Texture, TextureError>
{
    let image      = image::open(path)?;
    let rgba_image = image.to_rgba8();

    let (width, height) = image.dimensions();
    let image_byte      = rgba_image.as_raw();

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
                depth_or_array_layers: 1,
            },
            sample_count:    1,
            mip_level_count: options.mipmaps.level_count(width, height)?,
            usage:           wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats:    &[],
        });

    crate::velum_operation!(texture_creations);
    context
        .queue()
        .write_texture(
        wgpu::TexelCopyTextureInfo
        {
            texture:   &dst_tex,
            mip_level: 0,
            origin:    wgpu::Origin3d::ZERO,
            aspect:    wgpu::TextureAspect::All,
        },
        image_byte,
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
        },
    );
    crate::backend::report::record_texture_write(context, image_byte.len() as u64);
    Ok(Texture::from_raw(context, dst_tex))
}
