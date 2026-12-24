// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::{backend::{RenderResult, context::Context}, profile_scope};
use super::BindingResource;

pub(super) fn build_group(
    gpu: &Context,
    layout: &wgpu::BindGroupLayout,
    bindings: &[u32],
    resources: &[BindingResource]
) -> RenderResult<wgpu::BindGroup>
{
    #[cfg(feature="profiling-metrics")]
    let _metrics =crate::profiling::mask_foreign(gpu);
    let _scope   = profile_scope!("bindings.build_group");
    let texture_arrays: Vec<Vec<&wgpu::TextureView>> = resources
        .iter()
        .map(|r| match r
        {
            BindingResource::TextureArray(a) => a.iter().map(|view| view.as_raw()).collect(),
            _                                => vec![],
        })
        .collect();
    let sampler_arrays: Vec<Vec<&wgpu::Sampler>> = resources
        .iter()
        .map(|r| match r
        {
            BindingResource::SamplerArray(a) => a.iter().collect(),
            _                                => vec![],
        })
        .collect();
    let buffer_arrays: Vec<Vec<wgpu::BufferBinding<'_>>> = resources
        .iter()
        .map(|r| match r
        {
            BindingResource::BufferArray(a) => a
                .iter()
                .map(|r| wgpu::BufferBinding
                {
                    buffer: &r.buffer,
                    offset: r.bytes.start,
                    size:   wgpu::BufferSize::new(r.len()),
                })
                .collect(),
            _ => vec![],
        })
        .collect();
    let entries: Vec<_> = bindings
        .iter()
        .zip(resources)
        .enumerate()
        .map(|(i, (entry, resource))| wgpu::BindGroupEntry
        {
            binding: *entry,
            resource: match resource
            {
                BindingResource::Buffer { region, size } =>
                {
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding
                        {
                            buffer: &region.buffer,
                            offset: region.bytes.start,
                            size:   wgpu::BufferSize::new(*size),
                        })
                }
                BindingResource::Texture(view)    => wgpu::BindingResource::TextureView(view.as_raw()),
                BindingResource::Sampler(sampler) => wgpu::BindingResource::Sampler(sampler),
                BindingResource::TextureArray(_) =>
                {
                    wgpu::BindingResource::TextureViewArray(&texture_arrays[i])
                }
                BindingResource::SamplerArray(_) =>
                {
                    wgpu::BindingResource::SamplerArray(&sampler_arrays[i])
                }
                BindingResource::BufferArray(_) =>
                {
                    wgpu::BindingResource::BufferArray(&buffer_arrays[i])
                }
                BindingResource::Target(_) => unreachable!(),
            },
        })
        .collect();
    let group=crate::backend::checked(&gpu.device, "binding group", ||
        {
            gpu
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor
                {
                    label:   Some("Velum resolved resources"),
                    layout,
                    entries: &entries,
                })
        })?;
    crate::velum_operation!(bind_groups);
    Ok(group)
}
