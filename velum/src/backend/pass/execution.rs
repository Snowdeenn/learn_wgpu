use super::{ComputeOperation, PassContext, PassError, RenderOperation};
use crate::{
    api::scene::RenderData,
    backend::{RenderError, encoder::CommandEncoder, pipeline::{AttachmentScope, AttachmentSignature}},
    profile_scope,
};

pub enum ResolvedPass<'a>
{
    Render(wgpu::RenderPassDescriptor<'a>, &'a mut dyn RenderOperation),
    Compute(Option<&'a str>, &'a mut dyn ComputeOperation),
}

pub fn execute(pass: ResolvedPass<'_>, encoder: &mut CommandEncoder, data: &mut RenderData,) -> Result<(), PassError>
{
    let result = match pass
    {
        ResolvedPass::Render(descriptor, operation) =>
            execute_render_pass(&descriptor, operation, encoder, data),
        ResolvedPass::Compute(label, operation) =>
            execute_compute_pass(label, operation, encoder, data),
    };
    if let Err(error) = &result
    {
        crate::backend::report::diagnostic("pass", error.to_string());
    }
    result
}

pub fn execute_one(
    context: &mut PassContext,
    encoder: &mut CommandEncoder,
    surface_view: &wgpu::TextureView,
    data: &mut RenderData,
) -> Result<(), PassError>
{
    match context
    {
        PassContext::Render { label, attachement, operation } =>
        {
            let resolved = super::attachement::resolve(attachement, surface_view, |target|
                {
                    Ok(target.texture().view().clone())
                })?;
            let colors = resolved.color_descriptors();
            execute(
                ResolvedPass::Render(resolved.descriptor(*label, &colors), operation.as_mut()),
                encoder,
                data,
            )
        }
        PassContext::Compute { label, operation } =>
            execute(ResolvedPass::Compute(*label, operation.as_mut()), encoder, data),
    }
}

/// Encodes one render pass with resolved attachments.
pub fn execute_render_pass(
    pass_desc: &wgpu::RenderPassDescriptor<'_>,
    operation: &mut dyn RenderOperation,
    encoder: &mut CommandEncoder,
    data: &mut RenderData,
) -> Result<(), PassError>
{
    #[cfg(feature = "profiling-metrics")]
    let _guard = crate::profiling::enter_encoder_context(encoder);
    let _scope = profile_scope!("pass.render");
    for color in pass_desc.color_attachments.iter().flatten()
    {
        let texture = color.view.texture();
        if texture.format().is_depth_stencil_format()
            || !texture.usage().contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        {
            return Err(RenderError::new("render pass", "invalid color attachment").into());
        }
    }
    let depth_view = pass_desc
        .depth_stencil_attachment
        .as_ref()
        .map(|attachment| attachment.view);

    if let Some(view) = depth_view
    {
        let texture = view.texture();
        if !texture.format().is_depth_stencil_format()
            || !texture.usage().contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        {
            return Err(RenderError::new("render pass", "invalid depth attachment").into());
        }
    }
    let reference_view = pass_desc
        .color_attachments
        .iter()
        .flatten()
        .next()
        .map(|attachment| attachment.view)
        .or(depth_view)
        .ok_or_else(|| RenderError::new("render pass", "aucun attachment"))?;

    if pass_desc
        .color_attachments
        .iter()
        .flatten()
        .map(|color| color.view)
        .chain(depth_view)
        .any(|view|
        {
            view.texture().sample_count()
            != reference_view.texture().sample_count()
            || view.texture().size()
            != reference_view.texture().size()
        })
    {
        return Err(RenderError::new("render pass", "attachment sizes or sample counts differ").into());
    }

    let _attachments = AttachmentScope::new(AttachmentSignature
        {
            colors: pass_desc
                .color_attachments
                .iter()
                .map(|slot|
                {
                    slot
                        .as_ref()
                        .map(|attachment| attachment.view.texture().format())
                })
                .collect(),
            depth:   depth_view.map(|view| view.texture().format()),
            samples: reference_view.texture().sample_count(),
        });

    let mut pass = encoder.begin_render_pass(pass_desc);
    operation.execute(&mut pass, data)?;
    Ok(())
}

pub fn execute_compute_pass(
    label: Option<&str>,
    operation: &mut dyn ComputeOperation,
    encoder: &mut CommandEncoder,
    data: &mut RenderData,
) -> Result<(), PassError>
{
    #[cfg(feature = "profiling-metrics")]
    let _guard = crate::profiling::enter_encoder_context(encoder);
    let _scope = profile_scope!("pass.compute");

    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor
        {
            label:            label,
            timestamp_writes: None,
        });
    operation.execute(&mut pass, data)?;
    Ok(())
}
