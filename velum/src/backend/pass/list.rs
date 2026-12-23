// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use new_collection::{Arena, Id};

use crate::{api::scene::RenderData, backend::encoder::CommandEncoder, profile_scope};

use super::{PassContext, PassError, PassTarget, RenderPassBuilder};

/// A persistent, explicitly ordered list. No dependency graph or implicit passes.
pub struct PassList
{
    passes: Arena<PassContext>,
    order:  Vec<Id<PassContext>>,
}

impl PassList
{
    pub fn ids(&self) -> &[Id<PassContext>]
    {
        &self.order
    }
    pub fn get(&self, id: Id<PassContext>) -> Option<&PassContext>
    {
        self.passes.get(id)
    }
    pub fn new() -> Self
    {
        PassList
        {
            passes: Arena::new(),
            order:  Vec::new(),
        }
    }

    #[inline]
    pub fn insert(&mut self, pass: PassContext) -> Id<PassContext>
    {
        let id = self.passes.insert(pass);
        self.order.push(id);

        id
    }

    #[inline]
    pub fn get_mut(&mut self, id: Id<PassContext>) -> Option<&mut PassContext>
    {
        self.passes.get_mut(id)
    }
}

/// Resource creation, resizing and execution belong to the render thread.
/// On error, discard the frame's encoder rather than submitting a partial frame.
pub fn execute(
    passes: &mut PassList,
    encoder: &mut CommandEncoder,
    surface_view: &wgpu::TextureView,
    frame: &mut RenderData,
) -> Result<(), PassError>
{
    for context_id in &passes.order
    {
        let context = passes.passes.get_mut(*context_id).unwrap();
        execute_one(context, encoder, surface_view, frame)?;
    }
    Ok(())
}

pub fn execute_one(
    context: &mut PassContext,
    encoder: &mut CommandEncoder,
    surface_view: &wgpu::TextureView,
    frame: &mut RenderData,
) -> Result<(), PassError>
{
    let _scope = profile_scope!("pass.execute");
    let result = encode_one(context, encoder, surface_view, frame);
    if let Err(error) = &result
    {
        crate::backend::report::diagnostic("pass", error.to_string());
    }
    result
}

fn encode_one(
    context: &mut PassContext,
    encoder: &mut CommandEncoder,
    surface_view: &wgpu::TextureView,
    frame: &mut RenderData,
) -> Result<(), PassError>
{
    match context
    {
        PassContext::Render {
            label,
            target,
            load,
            store,
            depth,
            operation,
            active,
        } =>
        {
            if !*active
            {
                return Ok(());
            }
            let _scope = profile_scope!("pass.render");
            let view = match &*target
            {
                PassTarget::Surface => surface_view.clone(),
                PassTarget::Offscreen(target) =>
                {
                    let target_texture = target.texture();
                    let texture        = target_texture.as_raw();
                    if !texture
                        .usage()
                        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
                        || texture.format().is_depth_stencil_format()
                    {
                        return Err(PassError::InvalidColorTarget(target.clone()));
                    }
                    target_texture.view().clone()
                }
            };

            let depth_target = depth.as_ref();

            let depth_texture = depth_target.map(|target| target.texture());
            if let Some(depth_texture) = &depth_texture
            {
                let texture = depth_texture.as_raw();
                if texture.format()           != crate::backend::depth::FORMAT
                    || !texture
                        .usage()
                        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
                    || texture.size()         != view.texture().size()
                    || texture.sample_count() != view.texture().sample_count()
                {
                    return Err(PassError::InvalidDepthTarget(depth_target.unwrap().clone()));
                }
            }

            let mut builder = RenderPassBuilder::new()
                .with_color_attachment(&view, |attachment|
                {
                    attachment.with_load_op(*load).with_store_op(*store)
                });

            if let Some(label) = *label
            {
                builder = builder.with_label(label);
            }

            if let Some(depth_texture) = &depth_texture
            {
                builder =
                    builder.with_depth_stencil_descriptor(wgpu::RenderPassDepthStencilAttachment
                    {
                        view: depth_texture.view(),
                        depth_ops: Some(wgpu::Operations
                            {
                                load:  wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Store,
                            }),
                        stencil_ops: None,
                    });
            }

            let _attachments = crate::backend::pipeline::AttachmentScope::new(
                crate::backend::pipeline::AttachmentSignature
                {
                    colors: vec![Some(view.texture().format())],
                    depth: depth_texture
                        .as_ref()
                        .map(|texture| texture.as_raw().format()),
                    samples: view.texture().sample_count(),
                },
            );
            let mut pass = builder.begin(encoder);
            operation.execute(&mut pass, frame)?;
        }
        PassContext::Compute { label, operation, active } =>
        {
            if !*active
            {
                return Ok(());
            }
            let _scope = profile_scope!("pass.compute");

            let timestamps = crate::backend::gpu_profiler::reserve(label.unwrap_or("Compute operation"));
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor
                {
                    label: *label,
                    timestamp_writes: timestamps
                        .as_ref()
                        .map(|pair| pair.compute_writes()),
                });
            crate::backend::report::compute_pass();
            operation.execute(&mut pass, frame)?;
        }
    }
    Ok(())
}
