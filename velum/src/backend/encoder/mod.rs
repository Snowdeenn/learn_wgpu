// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{RenderError, RenderResult, context::Context, pass::{ComputePass, RenderPass}};
use crate::profile_scope;
#[cfg(feature = "profiling")]
use crate::profiling::{
    EncoderId, EncoderProfiling, ProfilingContext, create_encoder_profiling,
    create_standalone_encoder_profiling,
};
pub mod retention;
use retention::FrameRetention;
pub struct CommandEncoder
{
    encoder:   wgpu::CommandEncoder,
    retention: FrameRetention,
    context:   Context,
    #[cfg(feature = "profiling")]
    profiling: Option<EncoderProfiling>,
}

impl CommandEncoder
{
    pub fn new(context: &Context, label: Option<&'static str>) -> Self
    {
        #[cfg(feature = "profiling")]
        let profiling = create_standalone_encoder_profiling(context)
            .unwrap_or_else(|error|
            {
                super::report::diagnostic("profiling", format!("Encoder profiling could not start: {error:?}"));
                None
            });

        Self::create(
            context,
            label,
            #[cfg(feature = "profiling")]
            profiling,
        )
    }

    pub(super) fn new_for_frame(
        context: &Context,
        label: Option<&'static str>,
        #[cfg(feature = "profiling")]
        profiling_context: Option<ProfilingContext>,
    ) -> Self
    {
        Self::create(
            context,
            label,
            #[cfg(feature = "profiling")]
            profiling_context.map(create_encoder_profiling),
        )
    }

    fn create(
        context: &Context,
        label: Option<&'static str>,
        #[cfg(feature = "profiling")]
        profiling: Option<EncoderProfiling>,
    ) -> Self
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
            context:   context.clone(),
            #[cfg(feature = "profiling")]
            profiling,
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

    #[cfg(feature = "profiling")]
    pub fn profiling_context(&self) -> Option<ProfilingContext>
    {
        self
            .profiling
            .as_ref()
            .map(EncoderProfiling::context)
    }

    #[cfg(feature = "profiling")]
    pub fn profiling_id(&self) -> Option<EncoderId>
    {
        self
            .profiling
            .as_ref()
            .map(EncoderProfiling::id)
    }

    pub fn retention_mut(&mut self) -> &mut FrameRetention
    {
        &mut self.retention
    }

    pub fn finish(self) -> EncodedCommands
    {
        let commands =
        {
            #[cfg(feature = "profiling")]
            let _context = crate::profiling::enter_encoder_context(&self);
            let _scope = profile_scope!("encoder.finish");
            self.encoder.finish()
        };

        EncodedCommands
        {
            commands,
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

    let index =
    {
        let _scope = profile_scope!("queue.submit");
        context.queue().submit([commands])
    };


    drop(retention);

    index
}
pub fn submit_all(
    context: &Context,
    encoded: impl IntoIterator<Item = CommandEncoder>,
) -> RenderResult<wgpu::SubmissionIndex>
{
    let mut commands   = Vec::new();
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
    let index =
    {
        let _scope = profile_scope!("queue.submit_all");
        context.queue().submit(commands)
    };
    drop(retentions);
    Ok(index)
}
