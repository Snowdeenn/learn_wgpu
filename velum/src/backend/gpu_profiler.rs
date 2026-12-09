// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Asynchronous, frame-associated GPU timestamps. Enabled in debug builds when supported.
use super::context::{Context, ContextId};
use std::sync::{Arc, Mutex, OnceLock};

const QUERY_COUNT:        u32   = 128;
const MAX_PENDING_FRAMES: usize = 4;

#[derive(Clone, Debug)]
pub struct GpuPassTiming
{
    pub label:    String,
    pub duration: std::time::Duration,
}

#[derive(Clone, Debug)]
pub struct GpuFrameTiming
{
    pub frame_id: u64,
    pub passes:   Vec<GpuPassTiming>,
}

struct Block
{
    queries:  wgpu::QuerySet,
    resolve:  wgpu::Buffer,
    readback: wgpu::Buffer,
    labels:   Vec<String>,
}
impl Block
{
    fn new(device: &wgpu::Device) -> Self
    {
        let buffer = |label, usage|
        {
            device.create_buffer(&wgpu::BufferDescriptor
                {
                    label: Some(label),
                    size:  QUERY_COUNT as u64 * 8,
                    usage,
                    mapped_at_creation: false,
                })
        };
        Self
        {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor
                {
                    label: Some("GPU profiler timestamps"),
                    ty:    wgpu::QueryType::Timestamp,
                    count: QUERY_COUNT,
                }),
            resolve: buffer(
                "GPU timestamp resolve",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            readback: buffer(
                "GPU timestamp readback",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ),
            labels: Vec::new(),
        }
    }
}
struct Recording
{
    frame_id: u64,
    context:  Arc<Context>,
    blocks:   Vec<Block>,
}
struct Pending
{
    recording: Recording,
    results:   Vec<Arc<Mutex<Option<Result<(), wgpu::BufferAsyncError>>>>>,
}
#[derive(Default)]
struct Profiler
{
    recording:    Option<Recording>,
    pending:      Vec<Pending>,
    free:         Vec<Block>,
    pool_context: Option<Option<ContextId>>,
}
// GPU handles must not be dropped by TLS destructors: wgpu itself uses TLS
// during resource destruction. Keep per-thread state in a process-owned registry.
struct ThreadProfilers;
static PROFILER: ThreadProfilers = ThreadProfilers;
impl ThreadProfilers
{
    fn with_borrow_mut<R>(&self, visit: impl FnOnce(&mut Profiler) -> R) -> R
    {
        static STATES: OnceLock<Mutex<std::collections::HashMap<std::thread::ThreadId, Profiler>>> =
            OnceLock::new();
        let mut states = STATES.get_or_init(Mutex::default).lock().unwrap();
        visit(states.entry(std::thread::current().id()).or_default())
    }
    #[cfg(test)]
    fn with_borrow<R>(&self, visit: impl FnOnce(&Profiler) -> R) -> R
    {
        self.with_borrow_mut(|p| visit(p))
    }
}

/// Releases this render thread's profiling resources. Call after its last frame.
/// Discards any GPU measurements still pending; does not wait for the GPU.
pub fn clear()
{
    PROFILER.with_borrow_mut(|p| *p = Profiler::default());
}

/// Owned handles keep descriptor borrows local to pass creation.
pub struct TimestampPair
{
    queries: wgpu::QuerySet,
    start:   u32,
}
impl TimestampPair
{
    pub fn render_writes(&self) -> wgpu::RenderPassTimestampWrites<'_>
    {
        wgpu::RenderPassTimestampWrites
        {
            query_set:                     &self.queries,
            beginning_of_pass_write_index: Some(self.start),
            end_of_pass_write_index:       Some(self.start + 1),
        }
    }
    pub fn compute_writes(&self) -> wgpu::ComputePassTimestampWrites<'_>
    {
        wgpu::ComputePassTimestampWrites
        {
            query_set:                     &self.queries,
            beginning_of_pass_write_index: Some(self.start),
            end_of_pass_write_index:       Some(self.start + 1),
        }
    }
}

/// Reserves two timestamps in the currently recording Velum frame.
/// Returns None outside a frame, in release builds, or without timestamp support.
pub fn reserve(label: &str) -> Option<TimestampPair>
{
    PROFILER.with_borrow_mut(|p|
        {
            let recording = p.recording.as_mut()?;
            if recording
                .blocks
                .last()
                .is_none_or(|b| b.labels.len() == QUERY_COUNT as usize / 2)
            {
                recording
                    .blocks
                    .push(
                    p
                        .free
                        .pop()
                        .unwrap_or_else(|| Block::new(&recording.context.device)),
                );
            }
            let block = recording.blocks.last_mut().unwrap();
            let start = block.labels.len() as u32 * 2;
            block.labels.push(label.to_owned());
            Some(TimestampPair
                {
                    queries: block.queries.clone(),
                    start,
                })
        })
}

pub(crate) fn begin(context_id: Option<ContextId>, frame_id: u64) -> Vec<GpuFrameTiming>
{
    PROFILER.with_borrow_mut(|p|
        {
            p.recording = None;
            if p.pool_context
                != Some(context_id)
            {
                p.free.clear();
                p.pool_context = Some(context_id);
            }
            let mut ready = Vec::new();
            let mut index = 0;
            while index
                < p.pending.len()
            {
                let pending = &p.pending[index];
                let _       = pending.recording.context.device.poll(wgpu::PollType::Poll);
                if pending
                    .results
                    .iter()
                    .any(|r| r.lock().unwrap().is_none())
                {
                    index += 1;
                    continue;
                }
                let pending = p.pending.remove(index);
                let successful = pending
                    .results
                    .iter()
                    .all(|r| r.lock().unwrap().as_ref().unwrap().is_ok());
                let mut passes = Vec::new();
                for (mut block, status) in pending.recording.blocks.into_iter().zip(pending.results)
                {
                    if status.lock().unwrap().as_ref().unwrap().is_ok()
                    {
                        let bytes = block
                            .readback
                            .slice(..block.labels.len() as u64 * 16)
                            .get_mapped_range()
                            .expect("Successfully mapped timestamp buffer");
                        for (label, pair) in block.labels.iter().zip(bytes.chunks_exact(16))
                        {
                            let start = u64::from_ne_bytes(pair[..8].try_into().unwrap());
                            let end   = u64::from_ne_bytes(pair[8..].try_into().unwrap());
                            let ns = end.wrapping_sub(start) as f64
                                     * pending.recording.context.queue.get_timestamp_period() as f64;
                            passes.push(GpuPassTiming
                                {
                                    label:    label.clone(),
                                    duration: std::time::Duration::from_secs_f64(ns / 1e9),
                                });
                        }
                        drop(bytes);
                        block.readback.unmap();
                    }
                    block.labels.clear();
                    // Resources from a different device must never enter this context's pool.
                    if super::context::try_context(context_id)
                        .is_some_and(|context| Arc::ptr_eq(&pending.recording.context, &context))
                    {
                        p.free.push(block);
                    }
                }
                if successful
                {
                    ready.push(GpuFrameTiming
                        {
                            frame_id: pending.recording.frame_id,
                            passes,
                        });
                }
                else
                {
                    super::report::diagnostic("GPU profiler", "Timestamp readback failed");
                }
            }
            if cfg!(debug_assertions)
                && p.pending.len() < MAX_PENDING_FRAMES
            {
                if let Some(context) = super::context::try_context(context_id)
                {
                    if context
                        .device
                        .features()
                        .contains(wgpu::Features::TIMESTAMP_QUERY)
                    {
                        p.recording = Some(Recording
                            {
                                frame_id,
                                context,
                                blocks: Vec::new(),
                            });
                    }
                }
            }
            ready
        })
}

/// Encode resolution and schedule mapping before submitting this frame's encoder.
pub(crate) fn resolve(encoder: &mut wgpu::CommandEncoder)
{
    PROFILER.with_borrow_mut(|p|
        {
            let Some(recording) = p.recording.take() else
            {
                return;
            };
            if recording.blocks.is_empty()
            {
                return;
            }
            let mut results = Vec::new();
            for block in &recording.blocks
            {
                let count = block.labels.len() as u32 * 2;
                encoder.resolve_query_set(&block.queries, 0..count, &block.resolve, 0);
                encoder.copy_buffer_to_buffer(&block.resolve, 0, &block.readback, 0, count as u64 * 8);
                let result   = Arc::new(Mutex::new(None));
                let callback = result.clone();
                encoder.map_buffer_on_submit(
                    &block.readback,
                    wgpu::MapMode::Read,
                    0..count as u64 * 8,
                    move |status|
                    {
                        *callback.lock().unwrap() = Some(status);
                    },
                );
                results.push(result);
            }
            p
                .pending
                .push(Pending
                {
                    recording,
                    results
                });
        });
}

pub(crate) fn abandon()
{
    PROFILER.with_borrow_mut(|p|
        {
            if let Some(recording) = p.recording.take()
            {
                for mut block in recording.blocks
                {
                    block.labels.clear();
                    p.free.push(block);
                }
            }
        });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    #[ignore = "Requires a GPU adapter with timestamp support; run explicitly with --ignored"]
    fn timestamps_grow_across_blocks_and_keep_the_original_frame() {
        if !cfg!(debug_assertions) {
            return;
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("GPU adapter required for timestamp test");
        if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        }))
        .unwrap();
        let owner = super::super::context::register(device.clone(), queue.clone());
        let context = Some(owner.id());
        assert!(begin(context, 42).is_empty());
        let mut encoder = device.create_command_encoder(&Default::default());
        for index in 0..64 {
            let pair = reserve(&format!("pass {index}")).unwrap();
            let _pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: Some(pair.compute_writes()),
            });
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        drop(
            super::super::pass::RenderPassBuilder::new()
                .with_label("pass 64")
                .with_color_attachment(&view, |a| a)
                .begin(&mut encoder),
        );
        PROFILER.with_borrow(|p| assert_eq!(p.recording.as_ref().unwrap().blocks.len(), 2));
        resolve(&mut encoder);
        let submission = queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(std::time::Duration::from_secs(10)),
            })
            .unwrap();
        let ready = begin(context, 43);
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].frame_id, 42);
        assert_eq!(ready[0].passes.len(), 65);
        assert_eq!(ready[0].passes[64].label, "pass 64");
        assert!(reserve("abandoned").is_some());
        abandon();
        assert!(reserve("outside a frame").is_none());
        PROFILER.with_borrow(|p| assert_eq!(p.free.len(), 2));
        clear();
    }
}
