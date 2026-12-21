// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{RenderError, RenderResult, context::Context, pass::{ComputePass, RenderPass}};
pub mod retention;
use retention::FrameRetention;
pub struct CommandEncoder
{
    encoder:   wgpu::CommandEncoder,
    retention: FrameRetention,
    context:   Context,
}

impl CommandEncoder
{
    pub fn new(context: &Context, label: Option<&'static str>) -> Self
    {
        let encoder = context
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor
            {
                label,
            });
        Self
        {
            encoder,
            retention: FrameRetention::new(),
            context:   context.clone()
        }
    }
    pub fn context(&self) -> &Context
    {
        &self.context
    }

    pub fn encoder_mut(&mut self) -> &mut wgpu::CommandEncoder
    {
        &mut self.encoder
    }

    pub fn retention_mut(&mut self) -> &mut FrameRetention
    {
        &mut self.retention
    }

    pub fn finish(self) -> EncodedCommands
    {
        EncodedCommands
        {
            commands:  self.encoder.finish(),
            retention: self.retention,
            context:   self.context,
        }
    }
    pub fn begin_render_pass<'a>(&'a mut self, descriptor: &wgpu::RenderPassDescriptor<'_>,) -> RenderPass<'a>
    {
        RenderPass
        {
            raw:       self.encoder.begin_render_pass(descriptor),
            retention: &mut self.retention,
        }
    }
    pub fn begin_compute_pass<'a>(&'a mut self, desc: &wgpu::ComputePassDescriptor<'_>) -> ComputePass<'a>
    {
        ComputePass
        {
            raw:       self.encoder.begin_compute_pass(desc),
            retention: &mut self.retention,
        }
    }
}

pub struct EncodedCommands
{
    commands:  wgpu::CommandBuffer,
    retention: FrameRetention,
    context:   Context,
}

pub fn submit(encoded: EncodedCommands) -> wgpu::SubmissionIndex
{
    let EncodedCommands
    {
        commands,
        retention,
        context,
    } = encoded;

    let index = context.queue().submit([commands]);

    drop(retention);

    index
}
pub fn submit_all(
    context: &Context,
    encoded: impl IntoIterator<Item = CommandEncoder>,
) -> RenderResult<wgpu::SubmissionIndex>
{
    let mut commands = Vec::new();
    let mut retentions = Vec::new();
    for (index, encoder) in encoded.into_iter().enumerate()
    {
        if !encoder.context.same_device(context)
        {
            return Err(RenderError::new("command submitting", format!("Command at index {index} GPU is not compatible with {context:?}")));
        }
        let encoded = encoder.finish();
        commands.push(encoded.commands);
        retentions.push(encoded.retention);
    }
    // Keep every allocation alive until the whole batch has been submitted.
    let index = context.queue().submit(commands);
    drop(retentions);
    Ok(index)
}
