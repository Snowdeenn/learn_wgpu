// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Pipelines compute autonomes, construction et dispatch.
//!
//! Le layout et les bindings doivent correspondre au shader. L’opération compute
//! encode les dispatchs dans une passe ; elle ne soumet pas la queue.

pub use super::descriptor::ComputePipelineDescriptor;
use super::interface;
use crate::{backend::{
    RenderError, RenderResult, bindings::{self, BindingSchema, BindingUse, ResolvedLayouts}, context::Context, pass::ComputePass,
}, profile_scope};
use std::sync::Arc;

pub trait ComputePipelineContext
{
    fn pipeline(&self) -> &wgpu::ComputePipeline;
    fn bind_groups(&self) -> &[Option<wgpu::BindGroup>];
}

pub fn bind(context: &impl ComputePipelineContext, pass: &mut wgpu::ComputePass<'_>)
{
    pass.set_pipeline(context.pipeline());
    for (slot, group) in context.bind_groups().iter().enumerate()
    {
        if let Some(group) = group
        {
            pass.set_bind_group(slot as u32, group, &[]);
        }
    }
}

pub struct ComputePipelineBuilder<'a>
{
    layout:      &'a wgpu::PipelineLayout,
    shader:      &'a wgpu::ShaderModule,
    entry_point: &'a str,
    label:       Option<&'a str>,
}

impl<'a> ComputePipelineBuilder<'a>
{
    pub fn from_layout(layout: &'a wgpu::PipelineLayout, shader: &'a wgpu::ShaderModule) -> Self
    {
        Self
        {
            layout,
            shader,
            entry_point: "cs_main",
            label:       None,
        }
    }

    pub fn with_label(mut self, label: &'a str) -> Self
    {
        self.label = Some(label);
        self
    }

    pub fn with_entry_point(mut self, entry_point: &'a str) -> Self
    {
        self.entry_point = entry_point;
        self
    }

    pub fn build(self, context: &crate::backend::context::Context) -> wgpu::ComputePipeline
    {
        #[cfg(feature="profiling-metrics")]
        let _metrics=crate::profiling::mask_foreign(context);
        #[cfg(feature="profiling-metrics")]
        let metric_start=crate::profiling::metrics::builtin::start();
        let pipeline=context
            .device()
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor
            {
                label:               self.label,
                layout:              Some(self.layout),
                module:              self.shader,
                entry_point:         Some(self.entry_point),
                compilation_options: Default::default(),
                cache:               None,
            });
        #[cfg(feature="profiling-metrics")]
        crate::profiling::metrics::builtin::elapsed(metric_start, |b| b.compute_creation);
        crate::velum_operation!(compute_pipelines);
        pipeline
    }
}

#[macro_export]
macro_rules! define_compute_pipeline_context {
    ($name:ident) => {
        paste::paste! {
            pub struct [<$name ComputePipelineContext>] {
                pub pipeline: wgpu::ComputePipeline,
                pub bind_groups: Vec<Option<wgpu::BindGroup>>,
            }

            impl $crate::backend::pipeline::compute::ComputePipelineContext for [<$name ComputePipelineContext>] {
                fn pipeline(&self) -> &wgpu::ComputePipeline { &self.pipeline }
                fn bind_groups(&self) -> &[Option<wgpu::BindGroup>] { &self.bind_groups }
            }
        }
    };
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

pub fn create_compute(context: &Context, description: ComputePipelineDescriptor,) -> RenderResult<ComputePipeline>
{
    let _scope = profile_scope!("pipeline.compute");
    if !context.same_device(description.shader.shader.context())
    {
        return Err(RenderError::new(
                "compute pipeline",
                "shader belongs to a different device",
            ));
    }

    let interface = interface::from_compute(&description.shader)?;

    let schema = interface::resolve_schema(&interface, &description.schema)?;

    let layouts = schema.try_layouts(context)?;

    let pipeline = build_gpu_compute_pipeline(&description, &layouts)?;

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
    #[cfg(feature="profiling-metrics")]
    let _metrics =crate::profiling::mask_foreign(layouts.context());
    let device   = layouts.context().device();
    let shader   = &description.shader;

    let constants: Vec<_> = shader
        .constants
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect();

    #[cfg(feature="profiling-metrics")]
    let metric_start=crate::profiling::metrics::builtin::start();
    let pipeline=crate::backend::checked(device, "compute pipeline", ||
        {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor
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
                })
        })?;
    #[cfg(feature="profiling-metrics")]
    crate::profiling::metrics::builtin::elapsed(metric_start, |b| b.compute_creation);
    crate::velum_operation!(compute_pipelines);
    Ok(pipeline)
}

pub fn dispatch(
    pipeline: &ComputePipeline,
    bindings: &[BindingUse],
    workgroups: [u32; 3],
    pass: &mut ComputePass<'_>,
) -> RenderResult<()>
{
    #[cfg(feature="profiling-metrics")]
    let _guard =crate::profiling::enter_optional_context(pass.metric_context);
    let limits = pipeline.context().device().limits();

    if workgroups
        .iter()
        .any(|&count| count > limits.max_compute_workgroups_per_dimension)
    {
        return Err(RenderError::new(
                "compute dispatch",
                "workgroup count exceeds device limits",
            ));
    }

    let groups = bindings::resolve(pipeline.layouts(), bindings)?;

    dispatch_resolved(
        pipeline.as_raw(),
        groups
            .iter()
            .map(|g| (g.index, &g.group, g.offsets.as_slice())),
        workgroups,
        pass,
    );

    pass.retain(groups);

    Ok(())
}

pub fn dispatch_resolved<'a>(
    pipeline: &wgpu::ComputePipeline,
    groups: impl IntoIterator<Item = (u32, &'a wgpu::BindGroup, &'a [u32])>,
    workgroups: [u32; 3],
    pass: &mut ComputePass<'_>,
)
{
    pass.set_pipeline(pipeline);

    for (slot, group, offsets) in groups
    {
        pass.set_bind_group(slot, group, offsets);
    }

    pass.dispatch_workgroups(workgroups[0], workgroups[1], workgroups[2]);
}
