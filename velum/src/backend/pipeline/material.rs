// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::{PipelineDescriptor, RenderResult, bindings::ResolvedLayouts
, context::Context, bindings::{self, BindingUse, BindingSchema}, RenderError};
use super::{ComputePipelineDescriptor, interface};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct AttachmentSignature
{
    pub colors:  Vec<Option<wgpu::TextureFormat>>,
    pub depth:   Option<wgpu::TextureFormat>,
    pub samples: u32,
}
thread_local! { static ATTACHMENTS: std::cell::RefCell<Option<AttachmentSignature>> = const { std::cell::RefCell::new(None) }; }
/// External render passes can declare their attachments with this guard as well.
pub struct AttachmentScope
{
    previous: Option<AttachmentSignature>,
    _thread:  std::marker::PhantomData<std::rc::Rc<()>>,
}
impl AttachmentScope
{
    pub fn new(signature: AttachmentSignature) -> Self
    {
        Self
        {
            previous: ATTACHMENTS.replace(Some(signature)),
            _thread:  std::marker::PhantomData,
        }
    }
}
impl Drop for AttachmentScope
{
    fn drop(&mut self)
    {
        ATTACHMENTS.replace(self.previous.take());
    }
}
pub(crate) fn validate_current_attachments(description: &PipelineDescriptor) -> RenderResult<()>
{
    ATTACHMENTS.with_borrow(|attachments|
        {
            let Some(signature) = attachments else
            {
                return Ok(());
            };
            let formats: Vec<_> = description
                .targets
                .iter()
                .map(|t| t
                    .as_ref()
                    .map(|t| t.format))
                .collect();
            if formats                           != signature.colors
                || description
                    .depth_stencil
                    .as_ref()
                    .map(|d| d.format)           != signature.depth
                || description.multisample.count != signature.samples
            {
                return Err(crate::backend::RenderError::new(
                        "pipeline attachments",
                        "color/depth formats or sample count differ from the pass",
                    ));
            }
            Ok(())
        })
}

pub(super) fn build_gpu_pipeline(
    description: &PipelineDescriptor,
    layouts: &ResolvedLayouts,
) -> RenderResult<wgpu::RenderPipeline>
{
    let context = layouts.context();
    let device  = context.device();

    let buffers: Vec<_> = description
        .vertex_layouts
        .iter()
        .map(|layout|
        {
            layout
                .as_ref()
                .map(|layout| wgpu::VertexBufferLayout
                {
                    array_stride: layout.stride,
                    step_mode:    layout.step_mode,
                    attributes:   &layout.attributes,
                })
        })
        .collect();
    let vertex_constants: Vec<_> = description
        .vertex
        .constants
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect();
    let fragment_constants: Vec<_> = description
        .fragment
        .as_ref()
        .map(|f|
        {
            f
                .constants
                .iter()
                .map(|(name, value)| (name.as_str(), *value))
                .collect()
        })
        .unwrap_or_default();
    let vertex_module   = description.vertex.shader.module();
    let fragment_module = description.fragment.as_ref().map(|fragment| fragment.shader.module());
    let pipeline = crate::backend::checked(&device, &description.label, ||
        {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor
                {
                    label:  Some(&description.label),
                    layout: Some(&layouts.pipeline),
                    vertex: wgpu::VertexState
                    {
                        module:      &vertex_module,
                        entry_point: Some(&description.vertex.entry_point),
                        buffers:     &buffers,
                        compilation_options: wgpu::PipelineCompilationOptions
                        {
                            constants: &vertex_constants,
                            ..Default::default()
                        },
                    },
                    fragment: description
                        .fragment
                        .as_ref()
                        .map(|fragment| wgpu::FragmentState
                        {
                            module:      fragment_module.as_ref().unwrap(),
                            entry_point: Some(&fragment.entry_point),
                            targets:     &description.targets,
                            compilation_options: wgpu::PipelineCompilationOptions
                            {
                                constants: &fragment_constants,
                                ..Default::default()
                            },
                        }),
                    primitive:      description.primitive,
                    depth_stencil:  description.depth_stencil.clone(),
                    multisample:    description.multisample,
                    multiview_mask: None,
                    cache:          None,
                })
        })?;
    Ok(pipeline)
}

/// Compute uses the same explicit schemas and resource resolution as graphics.
#[derive(Clone)]
pub struct ComputePipeline
{
    inner: Arc<ComputePipelineInner>,
}

struct ComputePipelineInner
{
    description: ComputePipelineDescriptor,
    layouts:     ResolvedLayouts,
    pipeline:    wgpu::ComputePipeline,
}

impl ComputePipeline
{
    pub fn context(&self) -> &Context
    {
        self.inner.layouts.context()
    }

    pub fn description(&self) -> &ComputePipelineDescriptor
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

    pub fn as_raw(&self) -> &wgpu::ComputePipeline
    {
        &self.inner.pipeline
    }
}

// impl crate::backend::pipeline::compute::ComputePipelineContext for ComputeContext
// {
//     fn pipeline(&self) -> &wgpu::ComputePipeline
//     {
//         &self.pipeline
//     }
//     fn bind_groups(&self) -> &[Option<wgpu::BindGroup>]
//     {
//         &[]
//     }
// }
pub fn create_compute(context: &Context, description: ComputePipelineDescriptor,) -> RenderResult<ComputePipeline>
{
    if !context.same_device(description.shader.shader.context())
    {
        return Err(RenderError::new(
                "compute pipeline",
                "shader belongs to a different device",
            ));
    }

    let interface = interface::from_compute(
        &description.shader,
    )?;

    let schema = interface::resolve_schema(
        &interface,
        &description.schema,
    )?;

    let layouts = schema.try_layouts(context)?;

    let pipeline = build_gpu_compute_pipeline(
        &description,
        &layouts,
    )?;

    Ok(ComputePipeline
        {
            inner: Arc::new(ComputePipelineInner
                {
                    description,
                    layouts,
                    pipeline,
                }),
        })
}

fn build_gpu_compute_pipeline(
    description: &ComputePipelineDescriptor,
    layouts: &ResolvedLayouts,
) -> RenderResult<wgpu::ComputePipeline>
{
    let device = layouts.context().device();
    let shader = &description.shader;

    let constants: Vec<_> = shader
        .constants
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect();

    crate::backend::checked(device, "compute pipeline", ||
        {
            device.create_compute_pipeline(
                &wgpu::ComputePipelineDescriptor
                {
                    label:       Some(&description.label),
                    layout:      Some(layouts.pipeline()),
                    module:      &shader.shader.module(),
                    entry_point: Some(&shader.entry_point),

                    compilation_options: wgpu::PipelineCompilationOptions
                    {
                        constants: &constants,
                        ..Default::default()
                    },

                    cache: None,
                },
            )
        })
}

pub fn dispatch(
    pipeline: &ComputePipeline,
    bindings: &[BindingUse],
    workgroups: [u32; 3],
    pass: &mut wgpu::ComputePass<'_>,
) -> RenderResult<()>
{
    let limits = pipeline.context().device().limits();

    if workgroups
        .iter()
        .any(|&count|
        {
            count > limits.max_compute_workgroups_per_dimension
        })
    {
        return Err(RenderError::new(
                "compute dispatch",
                "workgroup count exceeds device limits",
            ));
    }

    let groups = bindings::resolve(
        pipeline.layouts(),
        bindings,
    )?;

    dispatch_resolved(
        pipeline.as_raw(),
        groups
            .iter()
            .map(|g|
            {
                (g.index, &g.group, g.offsets.as_slice())
            }),
        workgroups,
        pass,
    );

    crate::backend::retain(groups);

    Ok(())
}

pub fn dispatch_resolved<'a>(
    pipeline: &wgpu::ComputePipeline,
    groups: impl IntoIterator<
        Item = (u32, &'a wgpu::BindGroup, &'a [u32])
    >,
    workgroups: [u32; 3],
    pass: &mut wgpu::ComputePass<'_>,
)
{
    pass.set_pipeline(pipeline);

    for (slot, group, offsets) in groups
    {
        pass.set_bind_group(slot, group, offsets);
    }

    pass.dispatch_workgroups(
        workgroups[0],
        workgroups[1],
        workgroups[2],
    );
    crate::backend::report::record_dispatch();
}
