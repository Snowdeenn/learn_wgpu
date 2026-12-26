// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::collections::BTreeMap;

use crate::backend::{texture, RenderError, RenderResult};
use crate::profile_scope;
use super::{BindingResource, BindingSet, BindingUse, ResolvedLayouts};
use super::{builder::build_group, validation::{validate_resource, validate_set}};

pub struct ResolvedGroup
{
    pub index:   u32,
    pub group:   wgpu::BindGroup,
    pub offsets: Vec<u32>,
    // Retain resource snapshots through encoding, even after the set changes.
    pub(crate) _resources: Vec<BindingResource>,
}
pub(crate) fn resolve(layouts: &ResolvedLayouts, uses: &[BindingUse],) -> RenderResult<Vec<ResolvedGroup>>
{
    resolve_sets(layouts, uses
        .iter()
        .map(|usage|
        (&usage.set, usage.dynamic_offsets.as_slice(), usage.replace)))
}


pub(super) fn resolve_sets<'a>(
    layouts: &ResolvedLayouts,
    sets: impl IntoIterator<Item = (&'a BindingSet, &'a [u32], bool)>
) -> RenderResult<Vec<ResolvedGroup>>
{
    #[cfg(feature="profiling-metrics")]
    let _metrics=crate::profiling::mask_foreign(layouts.context());
    #[cfg(feature="profiling-metrics")]
    let metric_start =crate::profiling::metrics::builtin::start();
    let _scope       = profile_scope!("bindings.resolve");
    let gpu          = &layouts.context;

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
            validate_resource(gpu, entry, resource, offset)?;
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
    #[cfg(feature="profiling-metrics")]
    crate::profiling::metrics::builtin::elapsed(metric_start, |b| b.binding_resolution);
    Ok(result)
}

/// Resolve a set against an existing layout, retaining all bound resources.
pub fn resolve_group(set: &BindingSet, layout: &wgpu::BindGroupLayout) -> RenderResult<ResolvedGroup>
{
    #[cfg(feature="profiling-metrics")]
    let _metrics=crate::profiling::mask_foreign(set.context());
    #[cfg(feature="profiling-metrics")]
    let metric_start=crate::profiling::metrics::builtin::start();
    validate_set(set)?;
    let snapshot = set.entries();
    let bindings: Vec<_> = snapshot.iter().map(|(binding, _)| *binding).collect();
    let resources = snapshot.iter().map(|(_, resource)| resolve_target(resource)).collect::<RenderResult<Vec<_>>>()?;
    let group     = build_group(set.context(), layout, &bindings, &resources)?;
    #[cfg(feature="profiling-metrics")]
    crate::profiling::metrics::builtin::elapsed(metric_start, |b| b.binding_resolution);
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
    let target = match resource
    {
        BindingResource::Target(target) => target.clone(),
        _                               => return Ok(resource.clone()),
    };
    Ok(BindingResource::Texture(texture::view(&target.texture(), &Default::default())))
}
