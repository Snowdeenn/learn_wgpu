// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::num::NonZeroU32;

use super::{BindingEntry, GroupSchema};

/// Helpers keep locations explicit without repeating the full wgpu entry structure.
pub fn buffer_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BufferBindingType,
    min_size: u64,
    dynamic: bool,
) -> BindingEntry
{
    BindingEntry
    {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer
        {
            ty,
            has_dynamic_offset: dynamic,
            min_binding_size:   wgpu::BufferSize::new(min_size),
        },
        count: None,
    }
}
pub fn array_entry(mut entry: BindingEntry, count: NonZeroU32) -> BindingEntry
{
    entry.count = Some(count);
    entry
}

/// Filterable float texture and filtering sampler at bindings 0 and 1.
pub fn sampled_texture_group(index: u32, dimension: wgpu::TextureViewDimension) -> GroupSchema
{
    GroupSchema
    {
        index,
        entries: vec![
            BindingEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: dimension,
                    multisampled: false,
                },
                count: None,
            },
            BindingEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    }
}
