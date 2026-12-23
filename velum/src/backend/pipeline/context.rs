// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{io, interface, PipelineDescriptor, material::build_gpu_pipeline};
use crate::{backend::{
    BindingSet, BindingUse, RenderError, RenderResult, bindings::{self, BindingSchema, ResolvedLayouts}, context::Context, pipeline::vertex
}, profile_scope};
use std::sync::Arc;

/// One immutable graphics program, its validated layouts and shared resources.
#[derive(Clone)]
pub struct RenderPipeline
{
    inner: Arc<RenderPipelineInner>,
}

struct RenderPipelineInner
{
    description: PipelineDescriptor,
    layouts:     ResolvedLayouts,
    pipeline:    wgpu::RenderPipeline,
}

impl RenderPipeline
{
    pub fn context(&self) -> &Context
    {
        self.inner.layouts.context()
    }

    pub fn description(&self) -> &PipelineDescriptor
    {
        &self.inner.description
    }

    pub fn layouts(&self) -> &ResolvedLayouts
    {
        &self.inner.layouts
    }

    pub fn schema(&self) -> &BindingSchema
    {
        self.inner.layouts.schema()
    }

    pub fn as_raw(&self) -> &wgpu::RenderPipeline
    {
        &self.inner.pipeline
    }
}
impl std::fmt::Debug for RenderPipeline
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        f
            .debug_struct("RenderPipeline")
            .field("description", self.description())
            .finish_non_exhaustive()
    }
}

pub fn create_render(context: &Context, description: PipelineDescriptor,) -> RenderResult<RenderPipeline>
{
    let _scope = profile_scope!("pipeline.create_render");
    let limits = context.device().limits();
    validate_description(context, &description)?;
    vertex::validate_vertex_layouts(&description.vertex, &description.vertex_layouts, &limits)?;
    io::validate_stage_interfaces(&description.vertex, description.fragment.as_ref())?;
    io::validate_fragment_outputs(
        description.fragment.as_ref(),
        &description.targets,
        description.depth_stencil.as_ref(),
        &limits,
    )?;

    let interface = interface::from_render(&description.vertex, description.fragment.as_ref())?;
    let schema    = interface::resolve_schema(&interface, &description.schema)?;
    let layouts   = schema.try_layouts(context)?;
    let pipeline  = build_gpu_pipeline(&description, &layouts)?;

    Ok(RenderPipeline
        {
            inner: Arc::new(RenderPipelineInner
                {
                    description,
                    layouts,
                    pipeline,
                }),
        })
}

fn validate_description(context: &Context, description: &PipelineDescriptor,) -> RenderResult<()>
{
    if !context.same_device(description.vertex.shader.context())
    {
        return Err(RenderError::new(
                "render pipeline",
                "vertex shader belongs to a different device",
            ));
    }

    if let Some(fragment) = &description.fragment
    {
        if !context.same_device(fragment.shader.context())
        {
            return Err(RenderError::new(
                    "render pipeline",
                    "fragment shader belongs to a different device",
                ));
        }
    }

    Ok(())
}

/// Binds a render pipeline using the supplied binding contributions.
/// All bindings declared in the pipeline schema must be satisfied.
/// Geometry is bound separately by the caller.
pub fn bind(
    pipeline: &RenderPipeline,
    bindings: &[BindingUse],
    pass: &mut crate::backend::pass::RenderPass<'_>,
) -> RenderResult<()>
{
    let groups = bindings::resolve(
        pipeline.layouts(),
        bindings,
    )?;

    encode_bindings(pipeline, groups, pass)
}

/// Complete direct binding with the same conflict and resource validation as objects.
fn encode_bindings(
    context: &RenderPipeline,
    groups: Vec<bindings::ResolvedGroup>,
    pass: &mut crate::backend::pass::RenderPass<'_>,
) -> RenderResult<()>
{
    super::validate_current_attachments(context.description())?;

    bind_resolved(
        context.as_raw(),
        groups
            .iter()
            .map(|g| (g.index, &g.group, g.offsets.as_slice())),
        std::iter::empty(),
        None,
        pass,
    );
    pass.retain(groups);
    Ok(())
}

/// Common low-level encoding primitive for prepared objects and custom operations.
pub fn bind_resolved<'a>(
    pipeline: &wgpu::RenderPipeline,
    groups: impl IntoIterator<Item = (u32, &'a wgpu::BindGroup, &'a [u32])>,
    vertices: impl IntoIterator<Item = (u32, wgpu::BufferSlice<'a>)>,
    indices: Option<(wgpu::BufferSlice<'a>, wgpu::IndexFormat)>,
    pass: &mut crate::backend::pass::RenderPass<'_>,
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
    (shader: $shader:expr, format: $format:expr, bindings: [], $($field:ident: $value:expr),* $(,)?) => {{
        let description = $crate::backend::pipeline::PipelineDescriptor {
            $($field: $value,)*
            ..$crate::backend::pipeline::PipelineDescriptor::new($shader, $format)
        };
        $crate::try_pipeline_context!(description)
    }};
    (description: $description:expr, bindings: [] $(,)?) => {
        $crate::try_pipeline_context!($description)
    };
    ($description:expr $(,)?) => {{
        let description = $description;
        let context = description.vertex.shader.context().clone();
        $crate::backend::pipeline::create_render(&context, description)
    }};
}
#[macro_export]
macro_rules! pipeline_context {
    ($($tokens:tt)*) => { $crate::try_pipeline_context!($($tokens)*).expect("Invalid pipeline context") };
}
