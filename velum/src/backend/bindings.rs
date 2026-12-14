// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Schémas de bindings et résolution des ressources de matériaux.
//!
//! Un schéma décrit les groupes attendus par le shader. Les ensembles fournissent
//! les ressources concrètes ; respecter le contexte et les usages déclarés.

use super::{
    BufferRegion, RenderError, RenderResult,
};
use crate::backend::{
    context::ContextId,
    target::{self, RenderTargetId},
};
use crate::SharedResource;
use super::context::Context;
use std::sync::{Arc, RwLock};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};

pub type BindingEntry = wgpu::BindGroupLayoutEntry;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BindingSchema
{
    pub groups: Vec<GroupSchema>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupSchema
{
    pub index:   u32,
    pub entries: Vec<BindingEntry>,
}

impl BindingSchema
{
    pub fn normalized(&self) -> RenderResult<Self>
    {
        let mut result = self.clone();
        result
            .groups
            .sort_by_key(|g| g.index);
        let mut groups = BTreeSet::new();
        for group in &mut result.groups
        {
            if !groups.insert(group.index)
            {
                return Err(RenderError::new("binding schema", "duplicate group"));
            }
            group
                .entries
                .sort_by_key(|e| e.binding);
            let mut bindings = BTreeSet::new();
            for entry in &group.entries
            {
                if !bindings.insert(entry.binding)
                    || entry.visibility.is_empty()
                {
                    return Err(RenderError::new(
                            format!("group {} binding {}", group.index, entry.binding),
                            "duplicate binding or empty visibility",
                        ));
                }
            }
        }
        Ok(result)
    }
    pub fn try_layouts(&self, context: Option<ContextId>) -> RenderResult<ResolvedLayouts>
    {
        self.try_layouts_in(super::gpu(context)?.as_ref())
    }
    pub fn try_layouts_in(&self, gpu: &Context) -> RenderResult<ResolvedLayouts>
    {
        let schema     = self.normalized()?;
        let limits     = gpu.device.limits();
        let mut groups = vec![];
        for group in &schema.groups
        {
            if group.index >= limits.max_bind_groups
                || group.entries.len() > limits.max_bindings_per_bind_group as usize
            {
                return Err(RenderError::new(
                        "binding schema",
                        "device group limit exceeded",
                    ));
            }
            for entry in &group.entries
            {
                if entry.binding >= limits.max_bindings_per_bind_group
                {
                    return Err(RenderError::new(
                            "binding schema",
                            "device binding limit exceeded",
                        ));
                }
            }
            groups.resize_with(group.index as usize + 1, || None);
            groups[group.index as usize] =
                Some(super::checked(&gpu.device, "binding layout", ||
                    {
                        gpu
                            .device
                            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor
                            {
                                label:   Some("Velum explicit group"),
                                entries: &group.entries,
                            })
                    })?);
        }
        let refs: Vec<_> = groups.iter().map(Option::as_ref).collect();
        let pipeline = super::checked(&gpu.device, "pipeline layout", ||
            {
                gpu
                    .device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor
                    {
                        label:              Some("Velum explicit layout"),
                        bind_group_layouts: &refs,
                        immediate_size:     0,
                    })
            })?;
        Ok(ResolvedLayouts
            {
                schema,
                groups,
                pipeline,
            })
    }
    pub(crate) fn entry(&self, group: u32, binding: u32) -> RenderResult<&BindingEntry>
    {
        self
            .groups
            .iter()
            .find(|g| g.index == group)
            .and_then(|g| g
                .entries
                .iter()
                .find(|e| e.binding == binding))
            .ok_or_else(||
            {
                RenderError::new(
                    format!("group {group} binding {binding}"),
                    "not declared in schema",
                )
            })
    }
}
impl GroupSchema
{
    /// Resolve an unregistered set using this group's explicit layout.

    /// The resolved group retains its resources independently of the source set.

    pub fn try_resolve(&self, set: &BindingSet) -> RenderResult<ResolvedGroup>
    {
        if set.group() != self.index
        {
            return Err(RenderError::new("binding group", "set group differs from schema"));
        }
        validate_set(set)?;
        let layouts = BindingSchema
        {
            groups: vec![self.clone()]
        }
            .try_layouts_in(set.context())?;
        let mut groups = resolve_sets_in(set.context(), &layouts, [(set, &[][..], false)])?;
        Ok(groups.remove(0))
    }
}

#[derive(Debug)]
pub struct ResolvedLayouts
{
    pub schema:   BindingSchema,
    pub groups:   Vec<Option<wgpu::BindGroupLayout>>,
    pub pipeline: wgpu::PipelineLayout,
}

#[derive(Clone)]
pub enum BindingResource
{
    /// `size` is the binding window. Dynamic offsets must stay within `region`.

    Buffer
    {
        region: BufferRegion,
        size:   u64,
    },
    Sampler(wgpu::Sampler),
    /// Resolved every preparation; target revision/resize never leaves a stale view.

    Target(SharedResource<RenderTargetId>),
    /// A target managed by the caller; refreshed on every resolution.

    TargetReference(RenderTargetId),
    Texture(crate::backend::texture::TextureView),
    TextureArray(Vec<crate::backend::texture::TextureView>),
    SamplerArray(Vec<wgpu::Sampler>),
    BufferArray(Vec<BufferRegion>),
}
impl BindingResource
{
    pub fn buffer(region: BufferRegion) -> Self
    {
        let size = region.len();
        Self::Buffer
        {
            region,
            size
        }
    }
    pub fn uniform<T: bytemuck::Pod + Send + Sync + 'static>(context: &Context, value: &T,) -> RenderResult<Self>
    {
        let allocator = crate::backend::buffer::BufferAllocator::new(context);
        let buffer = crate::backend::buffer::uniform::<T>(&allocator, 1)
            .map_err(|e| RenderError::new("material parameter", e.to_string()))?;

        crate::backend::buffer::try_write(&buffer, 0, std::slice::from_ref(value))
            .map_err(|e| RenderError::new("material parameter", e.to_string()))?;

        Ok(Self::buffer(BufferRegion::from_buffer(&buffer)?))
    }
}
/// A shared owner of binding resources, independent of any registry.
#[derive(Clone)]
pub struct BindingSet
{
    inner: Arc<BindingSetInner>,
}
struct BindingSetInner
{
    context: Context,
    group:   u32,
    entries: RwLock<Vec<(u32, BindingResource)>>,
}
impl PartialEq for BindingSet
{
    fn eq(&self, other: &Self) -> bool
    {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}
impl Eq for BindingSet
{
}
impl BindingSet
{
    pub fn context(&self) -> &Context
    {
        &self.inner.context
    }
    pub fn group(&self) -> u32
    {
        self.inner.group
    }
    /// A consistent snapshot; no resource lock is held during GPU work.

    pub fn entries(&self) -> Vec<(u32, BindingResource)>
    {
        self.inner.entries.read().unwrap().clone()
    }
    pub fn same_set(&self, other: &Self) -> bool
    {
        self == other
    }
    /// Validates before publishing. Existing clones observe the replacement.

    pub fn replace_entries(&self, entries: Vec<(u32, BindingResource)>) -> RenderResult<()>
    {
        let validated = create(self.context(), self.group(), entries)?;
        *self.inner.entries.write().unwrap() = validated.entries();
        Ok(())
    }
}
pub fn create(context: &Context, group: u32, entries: Vec<(u32, BindingResource)>) -> RenderResult<BindingSet>
{
    let set = BindingSet
    {
        inner: Arc::new(BindingSetInner
            {
                context: context.clone(),
                group,
                entries: RwLock::new(entries),
            })
    };
    validate_set(&set)?;
    Ok(set)
}

#[derive(Clone)]
pub struct BindingUse
{
    pub set: BindingSet,
    /// Dynamic offsets in increasing binding order within this set.

    pub dynamic_offsets: Vec<u32>,
    /// Explicit object substitutions. Ordinary contributions reject collisions.

    pub replace: bool,
}
impl From<BindingSet> for BindingUse
{
    fn from(set: BindingSet) -> Self
    {
        Self
        {
            set,
            dynamic_offsets: vec![],
            replace:         false,
        }
    }
}
impl BindingUse
{
    pub fn overriding(set: BindingSet) -> Self
    {
        Self
        {
            replace: true,
            ..set.into()
        }
    }
    pub fn with_offsets(mut self, offsets: Vec<u32>) -> Self
    {
        self.dynamic_offsets = offsets;
        self
    }
}

fn validate_set(set: &BindingSet) -> RenderResult<()>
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
pub struct ResolvedGroup
{
    pub index:   u32,
    pub group:   wgpu::BindGroup,
    pub offsets: Vec<u32>,
    // Retain resource snapshots through encoding, even after the set changes.
    pub(crate) _resources: Vec<BindingResource>,
}
pub(crate) fn resolve(
    context: Option<ContextId>,
    layouts: &ResolvedLayouts,
    uses: &[BindingUse],
) -> RenderResult<Vec<ResolvedGroup>>
{
    resolve_sets(context, layouts, uses
        .iter()
        .map(|usage|
        (&usage.set, usage.dynamic_offsets.as_slice(), usage.replace)))
}

fn resolve_sets<'a>(
    context: Option<ContextId>,
    layouts: &ResolvedLayouts,
    sets: impl IntoIterator<Item = (&'a BindingSet, &'a [u32], bool)>,
) -> RenderResult<Vec<ResolvedGroup>>
{
    resolve_sets_in(super::gpu(context)?.as_ref(), layouts, sets)
}
fn resolve_sets_in<'a>(
    gpu: &Context,
    layouts: &ResolvedLayouts,
    sets: impl IntoIterator<Item = (&'a BindingSet, &'a [u32], bool)>
) -> RenderResult<Vec<ResolvedGroup>>
{
    let mut merged: BTreeMap<(u32, u32), (BindingResource, u32)> = BTreeMap::new();
    for (set, dynamic_offsets, replace) in sets
    {
        if !set.context().same_device(gpu)
        {
            return Err(RenderError::new("binding set", "GPU context mismatch"));
        }
        let snapshot = set.entries();
        let mut entries: Vec<_> = snapshot.iter().collect();
        entries.sort_by_key(|e| e.0);
        let mut offsets = dynamic_offsets.iter();
        for (binding, resource) in entries
        {
            let entry = layouts.schema.entry(set.group(), *binding)?;
            let dynamic = matches!(
                entry.ty,
                wgpu::BindingType::Buffer {
                    has_dynamic_offset: true,
                    ..
                }
            );
            let offset = if dynamic
            {
                *offsets
                    .next()
                    .ok_or_else(|| RenderError::new("binding set", "missing dynamic offset"))?
            }
            else
            {
                0
            };
            if merged.contains_key(&(set.group(), *binding))
                && !replace
            {
                return Err(RenderError::new(
                        format!("group {} binding {}", set.group(), binding),
                        "conflicting binding contributions",
                    ));
            }
            validate_resource(gpu, &gpu.device, entry, resource, offset)?;
            merged.insert((set.group(), *binding), (resource.clone(), offset));
        }
        if offsets.next().is_some()
        {
            return Err(RenderError::new("binding set", "extra dynamic offsets"));
        }
    }
    let mut result = vec![];
    for schema in &layouts.schema.groups
    {
        let mut resources = vec![];
        let mut retained  = vec![];
        let mut offsets   = vec![];
        for entry in &schema.entries
        {
            let (resource, offset) =
                merged
                    .remove(&(schema.index, entry.binding))
                    .ok_or_else(||
                {
                    RenderError::new(
                        format!("group {} binding {}", schema.index, entry.binding),
                        "missing binding",
                    )
                })?;
            if matches!(
                entry.ty,
                wgpu::BindingType::Buffer {
                    has_dynamic_offset: true,
                    ..
                }
            )
            {
                offsets.push(offset);
            }
            retained.push(resource.clone());
            resources.push(resolve_target(&resource)?);
        }
        let bindings: Vec<_> = schema.entries.iter().map(|entry| entry.binding).collect();
        let group = build_group(gpu, layouts.groups[schema.index as usize].as_ref().unwrap(), &bindings, &resources)?;
        retained.extend(resources);
        // Use the original resources so target owners are retained as well.
        result.push(ResolvedGroup
            {
                index: schema.index,
                group,
                offsets,
                _resources: retained,
            });
    }
    Ok(result)
}

pub(crate) fn validate_resource(
    context: &Context,
    device: &wgpu::Device,
    entry: &BindingEntry,
    resource: &BindingResource,
    offset: u32,
) -> RenderResult<()>
{
    let fail = |message| RenderError::new(format!("binding {}", entry.binding), message);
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
                    device,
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

/// Checks supplied resources without requiring unfilled schema entries.
pub(crate) fn validate_contributions<'a>(
    context: Option<ContextId>,
    layouts: &ResolvedLayouts,
    owners: impl IntoIterator<Item = &'a BindingSet>,
) -> RenderResult<()>
{
    let gpu_owner = super::gpu(context)?;
    let gpu       = gpu_owner.as_ref();
    let mut seen  = BTreeSet::new();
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
            validate_resource(gpu, &gpu.device, entry, resource, 0)?;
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

/// Resolve a set against an existing layout, retaining all bound resources.
pub fn resolve_group(set: &BindingSet, layout: &wgpu::BindGroupLayout) -> RenderResult<ResolvedGroup>
{
    validate_set(set)?;
    let snapshot = set.entries();
    let bindings: Vec<_> = snapshot.iter().map(|(binding, _)| *binding).collect();
    let resources = snapshot.iter().map(|(_, resource)| resolve_target(resource)).collect::<RenderResult<Vec<_>>>()?;
    let group     = build_group(set.context(), layout, &bindings, &resources)?;
    Ok(ResolvedGroup
        {
            index: set.group(),
            group,
            offsets:    vec![],
            _resources: snapshot.into_iter().map(|(_, resource)| resource).chain(resources).collect()
        })
}
fn resolve_target(resource: &BindingResource) -> RenderResult<BindingResource>
{
    let id = match resource
    {
        BindingResource::Target(owner) => owner.id(),
        BindingResource::TargetReference(id) => *id,
        _ => return Ok(resource.clone()),
    };
    let target = target::get(id).ok_or_else(|| RenderError::new("binding target", "missing target"))?;
    Ok(BindingResource::Texture(crate::backend::texture::view(target.texture(), &Default::default())))
}
fn build_group(
    gpu: &Context,
    layout: &wgpu::BindGroupLayout,
    bindings: &[u32],
    resources: &[BindingResource]
) -> RenderResult<wgpu::BindGroup>
{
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
                BindingResource::Target(_) | BindingResource::TargetReference(_) => unreachable!(),
            },
        })
        .collect();
    super::checked(&gpu.device, "binding group", ||
        {
            gpu
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor
                {
                    label:   Some("Velum resolved resources"),
                    layout,
                    entries: &entries,
                })
        })
}

#[cfg(test)]
mod ownership_tests
{
    use super::*;

    fn context() -> Context
    {
        let (device, queue) = wgpu::Device::noop(&Default::default());
        super::super::context::from_raw(device, queue)
    }

    #[test]
    fn clones_own_resources_and_updates_are_transactional()
    {
        let gpu       = context();
        let allocator = super::super::buffer::BufferAllocator::new(&gpu);
        let buffer    = super::super::buffer::uniform::<[f32; 4]>(&allocator, 1).unwrap();
        let region    = BufferRegion::from_buffer(&buffer).unwrap();
        let set       = create(&gpu, 0, vec![(0, BindingResource::buffer(region.clone()))]).unwrap();
        let retained  = set.clone();
        drop(set);
        drop(buffer);
        drop(allocator);
        drop(gpu);
        let schema = GroupSchema
        {
            index: 0,
            entries: vec![buffer_entry(0,
            wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Uniform, 16, false)]
        };
        assert!(schema.try_resolve(&retained).is_ok());
        assert!(retained.replace_entries(vec![(0, BindingResource::buffer(region.clone())),
            (0, BindingResource::buffer(region.clone()))]).is_err());
        assert_eq!(retained.entries().len(), 1);
        let observer = retained.clone();
        retained.replace_entries(vec![]).unwrap();
        assert!(observer.entries().is_empty());
        assert!(schema.try_resolve(&observer).is_err());
    }

    #[test]
    fn sets_validate_devices_without_registered_contexts()
    {
        let gpu      = context();
        let other    = context();
        let alias    = super::super::context::from_raw(gpu.device().clone(), gpu.queue().clone());
        let resource = BindingResource::uniform(&gpu, &[1.0_f32; 4]).unwrap();
        assert!(create(&other, 0, vec![(0, resource.clone())]).is_err());
        assert!(create(&alias, 0, vec![(0, resource)]).is_ok());
    }
}
