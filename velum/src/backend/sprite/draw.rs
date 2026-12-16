// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{Batch, Sprite, SpriteInstance};
use crate::backend::{
    self,
    instances::{InstanceError, cache},
    texture::{TextureAsset, TextureResource},
    bindings::{self, BindingResource, ResolvedGroup},
};

fn resolve_bindings<T: SpriteInstance>(
    allocator: &crate::backend::buffer::BufferAllocator,
    texture: &TextureAsset,
    inst: &T
) -> Result<ResolvedGroup, InstanceError>
{
    if !texture.context().same_device(allocator.context())
    {
        return Err(InstanceError::DeviceMismatch);
    }
    let resource = match (inst.sprite(), texture.resource())
    {
        (Sprite::Separate { .. }, TextureResource::Separate(resource)) => resource,
        (Sprite::Array { layer, .. }, TextureResource::Array(resource))
        | (
            Sprite::Animated {
                current_layer: layer,
                ..
            },
            TextureResource::Array(resource),
        ) =>
        {
            if *layer >= resource.texture.as_raw().depth_or_array_layers()
            {
                return Err(InstanceError::InvalidTextureLayer);
            }
            resource
        }
        (Sprite::Atlas { region, .. }, TextureResource::Atlas { resource, atlas }) =>
        {
            if !region.texture().same_texture(atlas.texture())
            {
                return Err(InstanceError::MissingAtlasRegion);
            }
            resource
        }
        _ => return Err(InstanceError::TextureKindMismatch),
    };
    let dimension = match texture.resource()
    {
        TextureResource::Array(_) => wgpu::TextureViewDimension::D2Array,
        _                         => wgpu::TextureViewDimension::D2,
    };
    let set = bindings::create(resource.view.context(), 2, vec![
            (0, BindingResource::Texture(resource.view.clone())),
            (1, BindingResource::Sampler(resource.sampler.clone())),
        ])?;
    Ok(bindings::sampled_texture_group(2, dimension).try_resolve(&set)?)
}

pub fn draw<T: SpriteInstance>(
    allocator: &crate::backend::buffer::BufferAllocator,
    instances: &mut [T],
    batch: &Batch,
    pass: &mut crate::backend::pass::RenderPass<'_>,
) -> Result<(), InstanceError>
{
    let slice = instances
        .get(batch.range.start as usize..batch.range.end as usize)
        .ok_or(InstanceError::InvalidRange)?;
    let Some(inst) = slice.first() else
    {
        return Ok(());
    };
    let texture_bindings = resolve_bindings(allocator, &batch.resource, inst)?;
    pass.set_bind_group(texture_bindings.index, &texture_bindings.group, &texture_bindings.offsets);
    pass.retain(texture_bindings._resources);
    crate::backend::metrics::batch();
    for range in cache::chunk_ranges(batch.range.clone())
    {
        let count = range.end - range.start;
        let group = cache::prepare(allocator, instances, range)?;
        pass.set_bind_group(0, &group, &[]);
        crate::backend::metrics::draw();
        crate::backend::report::record_instances(count as u64);
        pass.draw_indexed(batch.indices.clone(), 0, 0..count);
    }
    Ok(())
}

#[allow(dead_code, reason = "Public drawing API")]
pub fn draw_all<T: SpriteInstance>(
    allocator: &crate::backend::buffer::BufferAllocator,
    instances: &mut [T],
    pass: &mut crate::backend::pass::RenderPass<'_>,
) -> Result<(), InstanceError>
{
    let end = u32::try_from(instances.len())
        .map_err(|_| InstanceError::BatchTooLarge)?;
    for batch in backend::batch(instances, 0..end)
    {
        draw(allocator, instances, &batch, pass)?;
    }
    Ok(())
}
