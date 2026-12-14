// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::collections::BTreeSet;

use crate::backend::{context::Context, target, RenderError, RenderResult};
use super::{BindingEntry, BindingResource, BindingSet, ResolvedLayouts};

pub(super) fn validate_set(set: &BindingSet) -> RenderResult<()>
{
    let gpu = set.context();
    if set.group() >= gpu.device.limits().max_bind_groups
    {
        return Err(RenderError::new(
                "binding set",
                "group exceeds device limits",
            ));
    }
    let mut seen = BTreeSet::new();
    for (binding, resource) in &set.entries()
    {
        if !seen.insert(*binding)
            || *binding >= gpu.device.limits().max_bindings_per_bind_group
        {
            return Err(RenderError::new(
                    "binding set",
                    "duplicate binding or device limit exceeded",
                ));
        }
        match resource
        {
            BindingResource::Buffer { region, size } =>
            {
                region.validate_device(&gpu, wgpu::BufferUsages::empty())?;
                if *size == 0
                    || *size > region.len()
                {
                    return Err(RenderError::new(
                            "binding set",
                            "buffer window outside allocation",
                        ));
                }
            }
            BindingResource::Target(owner) =>
            {
                let target = target::get(owner.id())
                    .ok_or_else(|| RenderError::new("binding set", "missing target"))?;
                if !target.texture().context().same_device(set.context())
                {
                    return Err(RenderError::new(
                            "binding set",
                            "target belongs to a different context",
                        ));
                }
            }
            BindingResource::TargetReference(id) =>
            {
                let target = target::get(*id)
                    .ok_or_else(|| RenderError::new("binding set", "missing target"))?;
                if !target.texture().context().same_device(set.context())
                {
                    return Err(RenderError::new(
                            "binding set",
                            "target belongs to a different context",
                        ));
                }
            }
            BindingResource::Texture(view) => validate_texture_device(&gpu, view)?,
            BindingResource::TextureArray(views) =>
            {
                if views.is_empty()
                {
                    return Err(RenderError::new("binding set", "empty texture array"));
                }
                for view in views
                {
                    validate_texture_device(&gpu, view)?;
                }
            }
            BindingResource::BufferArray(regions) =>
            {
                if regions.is_empty()
                {
                    return Err(RenderError::new("binding set", "empty buffer array"));
                }
                for region in regions
                {
                    region.validate_device(&gpu, wgpu::BufferUsages::empty())?;
                }
            }
            BindingResource::SamplerArray(values) if values.is_empty() =>
            {
                return Err(RenderError::new("binding set", "empty sampler array"));
            }
            _ =>
            {
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_resource(
    context: &Context,
    entry: &BindingEntry,
    resource: &BindingResource,
    offset: u32,
) -> RenderResult<()>
{
    let device = context.device();
    let fail   = |message| RenderError::new(format!("binding {}", entry.binding), message);
    if let Some(count) = entry.count
    {
        let len = match resource
        {
            BindingResource::TextureArray(v) => v.len(),
            BindingResource::SamplerArray(v) => v.len(),
            BindingResource::BufferArray(v)  => v.len(),
            _                                => return Err(fail("expected binding array")),
        };
        if len != count.get() as usize
        {
            return Err(fail("array count mismatch"));
        }
    }
    else if matches!(
        resource,
        BindingResource::TextureArray(_)
            | BindingResource::SamplerArray(_)
            | BindingResource::BufferArray(_)
    )
    {
        return Err(fail("unexpected binding array"));
    }
    match (entry.ty, resource)
    {
        (
            wgpu::BindingType::Buffer {
                ty,
                min_binding_size,
                ..
            },
            BindingResource::Buffer { region, size },
        ) =>
        {
            let limits = device.limits();
            let (usage, alignment, max_size) = match ty
            {
                wgpu::BufferBindingType::Uniform => (
                    wgpu::BufferUsages::UNIFORM,
                    limits.min_uniform_buffer_offset_alignment,
                    limits.max_uniform_buffer_binding_size,
                ),
                wgpu::BufferBindingType::Storage { .. } => (
                    wgpu::BufferUsages::STORAGE,
                    limits.min_storage_buffer_offset_alignment,
                    limits.max_storage_buffer_binding_size,
                ),
            };
            region.validate_device(context, usage)?;
            if *size == 0
                || *size > max_size
                || *size < min_binding_size.map_or(0, |s| s.get())
                || size
                    .checked_add(offset as u64)
                    .is_none_or(|end| end > region.len())
                || region.bytes.start % alignment as u64 != 0
                || offset as u64      % alignment as u64      != 0
            {
                return Err(fail(
                        "buffer size, alignment or dynamic range violates allocation",
                    ));
            }
        }
        (
            wgpu::BindingType::Buffer {
                ty,
                min_binding_size,
                ..
            },
            BindingResource::BufferArray(regions),
        ) =>
        {
            for region in regions
            {
                let one = BindingEntry
                {
                    count: None,
                    ty: wgpu::BindingType::Buffer
                    {
                        ty,
                        min_binding_size,
                        has_dynamic_offset: false,
                    },
                    ..*entry
                };
                validate_resource(
                    context,
                    &one,
                    &BindingResource::buffer(region.clone()),
                    0,
                )?;
            }
        }
        (
            wgpu::BindingType::Texture { .. } | wgpu::BindingType::StorageTexture { .. },
            BindingResource::Target(owner),
        ) =>
        {
            let target = target::get(owner.id()).ok_or_else(|| fail("missing target"))?;
            if !target.texture().context().same_device(context)
            {
                return Err(fail("target belongs to a different context"));
            }
        }
        (
            wgpu::BindingType::Texture { .. } | wgpu::BindingType::StorageTexture { .. },
            BindingResource::TargetReference(id),
        ) =>
        {
            let target = target::get(*id).ok_or_else(|| fail("missing target"))?;
            if !target.texture().context().same_device(context)
            {
                return Err(fail("target belongs to a different context"));
            }
        }
        (wgpu::BindingType::Texture { .. } | wgpu::BindingType::StorageTexture { .. }, BindingResource::Texture(view)) => validate_texture_device(context, view)?,
        (wgpu::BindingType::Texture { .. } | wgpu::BindingType::StorageTexture { .. }, BindingResource::TextureArray(views)) =>
        {
            for view in views
            {
                validate_texture_device(context, view)?;
            }
        }
        (
            wgpu::BindingType::Sampler(_),
            BindingResource::Sampler(_) | BindingResource::SamplerArray(_),
        ) =>
        {
        }
        _ => return Err(fail("resource kind differs from schema")),
    }
    Ok(())
}

fn validate_texture_device(
    context: &crate::backend::context::Context,
    view: &crate::backend::texture::TextureView
) -> RenderResult<()>
{
    if !context.same_device(view.context())
    {
        return Err(RenderError::new("texture binding", "texture belongs to a different device"));
    }
    Ok(())
}

/// Checks supplied resources without requiring unfilled schema entries.
pub(crate) fn validate_contributions<'a>(
    context: &Context,
    layouts: &ResolvedLayouts,
    owners: impl IntoIterator<Item = &'a BindingSet>,
) -> RenderResult<()>
{
    let gpu      = context;
    let mut seen = BTreeSet::new();
    for owner in owners
    {
        let set = owner;
        if !set.context().same_device(gpu)
        {
            return Err(RenderError::new("bindings", "GPU context mismatch"));
        }
        for (binding, resource) in &set.entries()
        {
            let entry = layouts.schema.entry(set.group(), *binding)?;
            validate_resource(gpu, entry, resource, 0)?;
            if !seen.insert((set.group(), *binding))
            {
                return Err(RenderError::new(
                        "bindings",
                        "conflicting binding contributions",
                    ));
            }
        }
    }
    Ok(())
}
