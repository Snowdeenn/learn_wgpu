// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::{PipelineDescriptor, RenderResult, bindings::ResolvedLayouts};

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
    #[cfg(feature="profiling-metrics")]
    let _metrics =crate::profiling::mask_foreign(layouts.context());
    let context  = layouts.context();
    let device   = context.device();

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
    #[cfg(feature="profiling-metrics")]
    let metric_start=crate::profiling::metrics::builtin::start();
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
    #[cfg(feature="profiling-metrics")]
    crate::profiling::metrics::builtin::elapsed(metric_start, |b| b.render_creation);
    crate::velum_operation!(render_pipelines);
    Ok(pipeline)
}
