// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{
    RenderError, RenderResult,
    context::Context,
    pass::{ComputePass, RenderPass},
};
use crate::profile_scope;
#[cfg(feature = "profiling-gpu")]
use crate::profiling::gpu;
#[cfg(feature = "profiling")]
use crate::profiling::{
    EncoderId, EncoderProfiling, ProfilingContext, create_encoder_profiling, create_standalone_encoder_profiling,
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
                label
            });
        #[cfg(feature = "profiling-gpu")]
        let profiling = profiling.map(|mut e|
            {
                gpu::attach(context, &mut e);
                e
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
    #[cfg(any(feature = "profiling-gpu",feature="profiling-metrics"))]
    /// Create a sibling while the source frame is open. It may be submitted after frame closure.

    pub fn for_frame(source: &Self, label: Option<&'static str>) -> Self
    {
        Self::new_for_frame(&source.context, label, source.profiling_context())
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
        self.profiling.as_ref().map(EncoderProfiling::context)
    }

    #[cfg(feature = "profiling")]
    pub fn profiling_id(&self) -> Option<EncoderId>
    {
        self.profiling.as_ref().map(EncoderProfiling::id)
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
            let _scope   = profile_scope!("encoder.finish");
            let encoder  = self.encoder;
            #[cfg(feature = "profiling-gpu")]
            let encoder =
            {
                let mut encoder = encoder;
                if let Some(r) = self.profiling.as_ref().and_then(|e| e.gpu.as_ref())
                {
                    gpu::resolve(r, &mut encoder);
                }
                encoder
            };
            encoder.finish()
        };

        EncodedCommands
        {
            commands,
            retention: self.retention,
            context:   self.context,
            #[cfg(feature = "profiling-gpu")]
            profiling: self.profiling,
        }
    }
    pub fn begin_render_pass<'a>(&'a mut self, descriptor: &wgpu::RenderPassDescriptor<'_>) -> RenderPass<'a>
    {
        #[cfg(feature="profiling-metrics")]
        let _context=crate::profiling::enter_encoder_context(self);
        #[cfg(feature = "profiling-gpu")]
        let mut recording = self.profiling.as_mut().and_then(|e| e.gpu.as_mut());
        #[cfg(feature = "profiling-gpu")]
        let (raw, parent) =
        {
            let writes = gpu::pass_writes(
                recording.as_deref_mut(),
                self.context.device(),
                descriptor.timestamp_writes.is_some(),
                descriptor.label,
                gpu::GpuScopeKind::RenderPass,
            );
            if let Some(w) = writes
            {
                let desc = wgpu::RenderPassDescriptor
                {
                    timestamp_writes: Some(wgpu::RenderPassTimestampWrites
                        {
                            query_set:                     w.set,
                            beginning_of_pass_write_index: Some(w.pair.start),
                            end_of_pass_write_index:       Some(w.pair.end),
                        }),
                    ..descriptor.clone()
                };
                (self.encoder.begin_render_pass(&desc), Some(w.id))
            }
            else
            {
                (self.encoder.begin_render_pass(descriptor), None)
            }
        };
        let pass=RenderPass
        {
            #[cfg(not(feature = "profiling-gpu"))]
            raw: self.encoder.begin_render_pass(descriptor),
            #[cfg(feature = "profiling-gpu")]
            raw,
            #[cfg(feature = "profiling-gpu")]
            profiling: gpu::PassRecording
            {
                recording,
                device: self.context.device(),
                parent,
            },
            #[cfg(feature="profiling-metrics")]
            metric_context: crate::profiling::current_context(),
            retention: &mut self.retention,
        };
        crate::backend::report::render_pass();
        pass
    }
    pub fn begin_compute_pass<'a>(&'a mut self, desc: &wgpu::ComputePassDescriptor<'_>) -> ComputePass<'a>
    {
        #[cfg(feature="profiling-metrics")]
        let _context=crate::profiling::enter_encoder_context(self);
        #[cfg(feature = "profiling-gpu")]
        let mut recording = self.profiling.as_mut().and_then(|e| e.gpu.as_mut());
        #[cfg(feature = "profiling-gpu")]
        let (raw, parent) =
        {
            let writes = gpu::pass_writes(
                recording.as_deref_mut(),
                self.context.device(),
                desc.timestamp_writes.is_some(),
                desc.label,
                gpu::GpuScopeKind::ComputePass,
            );
            if let Some(w) = writes
            {
                let desc = wgpu::ComputePassDescriptor
                {
                    timestamp_writes: Some(wgpu::ComputePassTimestampWrites
                        {
                            query_set:                     w.set,
                            beginning_of_pass_write_index: Some(w.pair.start),
                            end_of_pass_write_index:       Some(w.pair.end),
                        }),
                    ..desc.clone()
                };
                (self.encoder.begin_compute_pass(&desc), Some(w.id))
            }
            else
            {
                (self.encoder.begin_compute_pass(desc), None)
            }
        };
        let pass=ComputePass
        {
            #[cfg(not(feature = "profiling-gpu"))]
            raw: self.encoder.begin_compute_pass(desc),
            #[cfg(feature = "profiling-gpu")]
            raw,
            #[cfg(feature = "profiling-gpu")]
            profiling: gpu::PassRecording
            {
                recording,
                device: self.context.device(),
                parent,
            },
            #[cfg(feature="profiling-metrics")]
            metric_context: crate::profiling::current_context(),
            retention: &mut self.retention,
        };
        crate::backend::report::compute_pass();
        pass
    }
}

pub struct EncodedCommands
{
    #[cfg(feature = "profiling-gpu")]
    profiling: Option<EncoderProfiling>,
    commands:  wgpu::CommandBuffer,
    retention: FrameRetention,
    context:   Context,
}

pub fn submit(encoded: EncodedCommands) -> wgpu::SubmissionIndex
{
    let context = encoded.context;

    let index =
    {
        let _scope = profile_scope!("queue.submit");
        context.queue().submit([encoded.commands])
    };

    #[cfg(feature = "profiling-gpu")]
    gpu::submitted(&context, encoded.profiling);
    drop(encoded.retention);

    index
}
pub fn submit_all(
    context: &Context,
    encoded: impl IntoIterator<Item = CommandEncoder>,
) -> RenderResult<wgpu::SubmissionIndex>
{
    #[cfg(feature = "profiling-gpu")]
    let mut profiles   = Vec::new();
    let mut commands   = Vec::new();
    let mut retentions = Vec::new();
    for (index, encoder) in encoded.into_iter().enumerate()
    {
        if !encoder.context.same_device(context)
        {
            return Err(RenderError::new(
                    "command submitting",
                    format!("Command at index {index} GPU is not compatible with {context:?}"),
                ));
        }
        let encoded = encoder.finish();
        #[cfg(feature = "profiling-gpu")]
        if let Some(e) = encoded.profiling.filter(|e| e.gpu.is_some())
        {
            profiles.push((encoded.context, e));
        }
        commands.push(encoded.commands);
        retentions.push(encoded.retention);
    }
    // Keep every allocation alive until the whole batch has been submitted.
    let index =
    {
        let _scope = profile_scope!("queue.submit_all");
        context.queue().submit(commands)
    };
    #[cfg(feature = "profiling-gpu")]
    gpu::submitted_batch(profiles);
    drop(retentions);
    Ok(index)
}

#[cfg(feature = "profiling-gpu")]
pub(crate) fn scoped<R>(
    encoder: &mut CommandEncoder,
    name: &'static str,
    f: impl FnOnce(&mut wgpu::CommandEncoder) -> R,
) -> R
{
    let writes = encoder
        .profiling
        .as_mut()
        .and_then(|e| e.gpu.as_mut())
        .filter(|r| r.level >= gpu::GpuProfilingLevel::Encoders)
        .and_then(|r|
        {
            gpu::reserve(
                r,
                encoder.context.device(),
                || name.into(),
                gpu::GpuScopeKind::EncoderOperation,
                None,
            )
        });
    gpu::measure(writes, &mut encoder.encoder, |e, q, i| e.write_timestamp(q, i), f)
}
