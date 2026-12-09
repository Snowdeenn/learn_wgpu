// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{PipelineDescriptor, material::build_gpu_pipeline};
use crate::backend::{
    BindingSetId, BindingUse, RenderError, RenderResult,
    bindings::{self, ResolvedLayouts},
    storage::{self, ResourceId},
};
use crate::{OwnedResource, SharedResource};

/// One immutable graphics program, its validated layouts and shared resources.
pub struct PipelineContext
{
    pub(crate) description: PipelineDescriptor,
    pub(crate) layouts:     ResolvedLayouts,
    pub(crate) pipeline:    wgpu::RenderPipeline,
    pub(crate) bindings:    Vec<SharedResource<BindingSetId>>,
}
impl std::fmt::Debug for PipelineContext
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        f
            .debug_struct("PipelineContext")
            .field("description", &self.description)
            .finish_non_exhaustive()
    }
}
impl PipelineContext
{
    pub fn description(&self) -> &PipelineDescriptor
    {
        &self.description
    }
    pub fn pipeline(&self) -> &wgpu::RenderPipeline
    {
        &self.pipeline
    }
    pub fn bindings(&self) -> &[SharedResource<BindingSetId>]
    {
        &self.bindings
    }
    pub(crate) fn default_uses(&self) -> RenderResult<Vec<BindingUse>>
    {
        self
            .bindings
            .iter()
            .map(|owner|
            {
                let set = bindings::get(owner.id())
                    .ok_or_else(|| RenderError::new("pipeline bindings", "missing binding set"))?;
                let dynamic_count = set
                    .entries
                    .iter()
                    .filter(|(binding, _)|
                    {
                        self
                            .layouts
                            .schema
                            .entry(set.group, *binding)
                            .is_ok_and(|entry|
                            {
                                matches!(
                                    entry.ty,
                                    wgpu::BindingType::Buffer {
                                        has_dynamic_offset: true,
                                        ..
                                    }
                                )
                            })
                    })
                    .count();
                Ok(BindingUse::with_offsets(
                        owner.id().into(),
                        vec![0; dynamic_count],
                    ))
            })
            .collect()
    }
}
pub type PipelineId = ResourceId<PipelineContext>;
storage::stored!(PipelineContext);
pub use storage::{get, remove};

pub fn try_register(
    description: PipelineDescriptor,
    bindings: Vec<SharedResource<BindingSetId>>,
) -> RenderResult<OwnedResource<PipelineId>>
{
    let layouts = description.schema.try_layouts(description.gpu_context)?;
    crate::backend::bindings::validate_contributions(description.gpu_context, &layouts, &bindings)?;
    let pipeline = build_gpu_pipeline(&description, &layouts)?;
    Ok(storage::insert(PipelineContext
            {
                description,
                layouts,
                pipeline,
                bindings,
            }))
}

/// Binds the pipeline and its default groups. Groups with no supplied resources
/// remain open for a custom operation. A partially supplied group is an error;
/// use bind_with to complete it. Geometry is bound by the caller.
pub fn bind(context: &PipelineContext, pass: &mut wgpu::RenderPass<'_>) -> RenderResult<()>
{
    let uses         = context.default_uses()?;
    let mut supplied = std::collections::BTreeSet::new();
    for usage in &uses
    {
        let set = bindings::get(usage.set)
            .ok_or_else(|| RenderError::new("pipeline bindings", "missing binding set"))?;
        if !set.entries.is_empty()
        {
            supplied.insert(set.group);
        }
    }
    let layouts = ResolvedLayouts
    {
        schema: crate::backend::BindingSchema
        {
            groups: context
                .layouts
                .schema
                .groups
                .iter()
                .filter(|group| supplied.contains(&group.index))
                .cloned()
                .collect(),
        },
        groups:   context.layouts.groups.clone(),
        pipeline: context.layouts.pipeline.clone(),
    };
    let groups = bindings::resolve(context.description.gpu_context, &layouts, &uses)?;
    encode_bindings(context, groups, pass)
}

/// Complete direct binding with the same conflict and resource validation as objects.
pub fn bind_with(context: &PipelineContext, common: &[BindingUse], pass: &mut wgpu::RenderPass<'_>,) -> RenderResult<()>
{
    let mut uses = context.default_uses()?;
    uses.extend_from_slice(common);
    let groups = bindings::resolve(context.description.gpu_context, &context.layouts, &uses)?;
    encode_bindings(context, groups, pass)
}
fn encode_bindings(
    context: &PipelineContext,
    groups: Vec<bindings::ResolvedGroup>,
    pass: &mut wgpu::RenderPass<'_>,
) -> RenderResult<()>
{
    super::validate_current_attachments(&context.description)?;
    crate::backend::retain(
        groups
            .iter()
            .flat_map(|group| group._resources.iter().cloned())
            .collect::<Vec<_>>(),
    );
    bind_resolved(
        &context.pipeline,
        groups
            .iter()
            .map(|g| (g.index, &g.group, g.offsets.as_slice())),
        std::iter::empty(),
        None,
        pass,
    );
    Ok(())
}

/// Common low-level encoding primitive for prepared objects and custom operations.
pub fn bind_resolved<'a>(
    pipeline: &wgpu::RenderPipeline,
    groups: impl IntoIterator<Item = (u32, &'a wgpu::BindGroup, &'a [u32])>,
    vertices: impl IntoIterator<Item = (u32, wgpu::BufferSlice<'a>)>,
    indices: Option<(wgpu::BufferSlice<'a>, wgpu::IndexFormat)>,
    pass: &mut wgpu::RenderPass<'_>,
)
{
    pass.set_pipeline(pipeline);
    for (slot, group, offsets) in groups
    {
        pass.set_bind_group(slot, group, offsets);
    }
    for (slot, buffer) in vertices
    {
        pass.set_vertex_buffer(slot, buffer);
    }
    if let Some((buffer, format)) = indices
    {
        pass.set_index_buffer(buffer, format);
    }
}

#[macro_export]
macro_rules! try_pipeline_context {
    (shader: $shader:expr, format: $format:expr, bindings: [$($binding:expr),* $(,)?], $($field:ident: $value:expr),* $(,)?) => {{
        let description = $crate::backend::pipeline::PipelineDescriptor {
            $($field: $value,)*
            ..$crate::backend::pipeline::PipelineDescriptor::new($shader, $format)
        };
        $crate::backend::pipeline::try_register(description, vec![$($binding),*])
    }};
    (description: $description:expr, bindings: [$($binding:expr),* $(,)?] $(,)?) => {
        $crate::backend::pipeline::try_register($description, vec![$($binding),*])
    };
    ($description:expr $(,)?) => {
        $crate::backend::pipeline::try_register($description, vec![])
    };
}
#[macro_export]
macro_rules! pipeline_context {
    ($($tokens:tt)*) => { $crate::try_pipeline_context!($($tokens)*).expect("Invalid pipeline context") };
}
