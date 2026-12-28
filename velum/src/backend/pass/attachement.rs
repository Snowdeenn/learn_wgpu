use crate::backend::{pass::PassTarget, target::RenderTarget};

pub struct ColorAttachement<T = RenderTarget>
{
    pub target: PassTarget<T>,
    pub ops:    wgpu::Operations<wgpu::Color>,
}
pub struct DepthAttachement<T = RenderTarget>
{
    pub target: T,
    pub ops:    wgpu::Operations<f32>,
}
pub struct RenderAttachement<T = RenderTarget>
{
    pub colors: Vec<Option<ColorAttachement<T>>>,
    pub depth:  Option<DepthAttachement<T>>,
}

/// Owns the views borrowed by the wgpu pass descriptor.
pub(crate) struct ResolvedAttachments
{
    colors: Vec<Option<(wgpu::TextureView, wgpu::Operations<wgpu::Color>)>>,
    depth:  Option<(wgpu::TextureView, wgpu::Operations<f32>)>,
}

pub(crate) fn resolve<T>(
    attachments: &RenderAttachement<T>,
    surface: &wgpu::TextureView,
    mut texture: impl FnMut(&T) -> Result<wgpu::TextureView, super::PassError>,
) -> Result<ResolvedAttachments, super::PassError>
{
    let colors = attachments
        .colors
        .iter()
        .map(|slot|
        {
            slot
                .as_ref()
                .map(|color|
                {
                    let view = match &color.target
                    {
                        PassTarget::Surface           => surface.clone(),
                        PassTarget::Offscreen(target) => texture(target)?,
                    };
                    Ok((view, color.ops))
                })
                .transpose()
        })
        .collect::<Result<_, super::PassError>>()?;
    let depth = attachments
        .depth
        .as_ref()
        .map(|depth| texture(&depth.target).map(|view| (view, depth.ops)))
        .transpose()?;
    Ok(ResolvedAttachments
        {
            colors,
            depth
        })
}

impl ResolvedAttachments
{
    pub(crate) fn color_descriptors(&self) -> Vec<Option<wgpu::RenderPassColorAttachment<'_>>>
    {
        self
            .colors
            .iter()
            .map(|slot|
            {
                slot
                    .as_ref()
                    .map(|(view, ops)| wgpu::RenderPassColorAttachment
                    {
                        view,
                        ops:            *ops,
                        resolve_target: None,
                        depth_slice:    None,
                    })
            })
            .collect()
    }

    pub(crate) fn descriptor<'a>(
        &'a self,
        label: Option<&'a str>,
        colors: &'a [Option<wgpu::RenderPassColorAttachment<'a>>],
    ) -> wgpu::RenderPassDescriptor<'a>
    {
        wgpu::RenderPassDescriptor
        {
            label,
            color_attachments: colors,
            depth_stencil_attachment: self
                .depth
                .as_ref()
                .map(|(view, ops)|
                {
                    wgpu::RenderPassDepthStencilAttachment
                    {
                        view,
                        depth_ops:   Some(*ops),
                        stencil_ops: None,
                    }
                }),
            ..Default::default()
        }
    }
}

/// Maximum number of color slots supported by wgpu's native render pass.
pub(crate) const COLOR_SLOTS: usize = 8;

impl RenderAttachement<wgpu::TextureView>
{
    pub(crate) fn descriptor<'a>(
        &'a self,
        label: Option<&'a str>,
        surface: &'a wgpu::TextureView,
        slots: &'a mut [Option<wgpu::RenderPassColorAttachment<'a>>; COLOR_SLOTS],
    ) -> wgpu::RenderPassDescriptor<'a>
    {
        for (slot, color) in slots.iter_mut().zip(&self.colors)
        {
            *slot = color
                .as_ref()
                .map(|color| wgpu::RenderPassColorAttachment
                {
                    view: match &color.target
                    {
                        PassTarget::Surface         => surface,
                        PassTarget::Offscreen(view) => view,
                    },
                    ops:            color.ops,
                    resolve_target: None,
                    depth_slice:    None,
                });
        }
        wgpu::RenderPassDescriptor
        {
            label,
            color_attachments: &slots[..self.colors.len()],
            depth_stencil_attachment: self
                .depth
                .as_ref()
                .map(|depth| wgpu::RenderPassDepthStencilAttachment
                {
                    view:        &depth.target,
                    depth_ops:   Some(depth.ops),
                    stencil_ops: None,
                }),
            ..Default::default()
        }
    }
}
