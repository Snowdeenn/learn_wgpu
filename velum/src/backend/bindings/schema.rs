// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::collections::BTreeSet;

use crate::backend::{context::Context, RenderError, RenderResult};
use super::{BindingSet, ResolvedGroup, ResolvedLayouts};
use super::{resolution::resolve_sets, validation::validate_set};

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

    pub fn try_layouts(&self, gpu: &Context) -> RenderResult<ResolvedLayouts>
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
                Some(crate::backend::checked(&gpu.device, "binding layout", ||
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
        let pipeline = crate::backend::checked(&gpu.device, "pipeline layout", ||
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
                context: gpu.clone(),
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
            .try_layouts(set.context())?;
        let mut groups = resolve_sets(&layouts, [(set, &[][..], false)])?;
        Ok(groups.remove(0))
    }
}
