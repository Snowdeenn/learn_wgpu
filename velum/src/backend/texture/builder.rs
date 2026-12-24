// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context;
pub struct TextureBuilder<'a>
{
    pub desc: wgpu::TextureDescriptor<'a>,
}

impl<'a> TextureBuilder<'a>
{
    pub const DEFAULT_MIP_LEVEL_COUNT: u32                 = 1;
    pub const DEFAULT_SAMPLE_COUNT:    u32                 = 1;
    pub const DEFAULT_TEXTURE_FORMAT:  wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
    pub const DEFAULT_USAGE: wgpu::TextureUsages =
        wgpu::TextureUsages::TEXTURE_BINDING.union(wgpu::TextureUsages::COPY_DST);
    pub const DEFAULT_VIEW_FORMATS: &'a [wgpu::TextureFormat] = &[wgpu::TextureFormat::Rgba8Unorm];
    pub const DEFAULT_SIZE: wgpu::Extent3d = wgpu::Extent3d
    {
        width:                 1,
        height:                1,
        depth_or_array_layers: 1,
    };
    pub const DEFAULT_DIMENSION: wgpu::TextureDimension = wgpu::TextureDimension::D2;
    pub const DEFAULT_TEXTURE: wgpu::TextureDescriptor<'a> = wgpu::TextureDescriptor
    {
        label:           None,
        mip_level_count: Self::DEFAULT_MIP_LEVEL_COUNT,
        sample_count:    Self::DEFAULT_SAMPLE_COUNT,
        format:          Self::DEFAULT_TEXTURE_FORMAT,
        usage:           Self::DEFAULT_USAGE,
        view_formats:    Self::DEFAULT_VIEW_FORMATS,
        size:            Self::DEFAULT_SIZE,
        dimension:       Self::DEFAULT_DIMENSION,
    };

    pub fn new() -> Self
    {
        Self::default()
    }

    pub fn with_label(mut self, label: &'a str) -> Self
    {
        self.desc.label = Some(label);
        self
    }

    pub fn with_mip_level_count(mut self, count: u32) -> Self
    {
        self.desc.mip_level_count = count;
        self
    }

    pub fn with_sample_count(mut self, count: u32) -> Self
    {
        self.desc.sample_count = count;
        self
    }

    pub fn with_format(mut self, format: wgpu::TextureFormat) -> Self
    {
        self.desc.format = format;
        self
    }

    pub fn with_usage(mut self, usage: wgpu::TextureUsages) -> Self
    {
        self.desc.usage = usage;
        self
    }

    pub fn with_view_formats(mut self, formats: &'a [wgpu::TextureFormat]) -> Self
    {
        self.desc.view_formats = formats;
        self
    }

    pub fn with_size(mut self, size: wgpu::Extent3d) -> Self
    {
        self.desc.size = size;
        self
    }

    pub fn with_dimension(mut self, dimension: wgpu::TextureDimension) -> Self
    {
        self.desc.dimension = dimension;
        self
    }

    pub fn build(self, context: &context::Context) -> wgpu::Texture
    {
        #[cfg(feature="profiling-metrics")]
        let _metrics =crate::profiling::mask_foreign(context);
        let texture  =context.device().create_texture(&self.desc);
        crate::velum_operation!(texture_creations);
        texture
    }
}

impl<'a> Default for TextureBuilder<'a>
{
    fn default() -> Self
    {
        TextureBuilder
        {
            desc: Self::DEFAULT_TEXTURE,
        }
    }
}
