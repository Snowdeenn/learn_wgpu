// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! CPU-thread frame accounting. Counts describe encoded commands, even on discard.
//! Upload bytes cover typed buffer writes, instance uploads, texture loads and external declarations.
//! Glyphon reports text draw invocations; its internal draws/uploads are opaque.
use std::cell::RefCell;

use super::context::Context;
use crate::profiling::{FrameStatistics, UploadStatistics};

#[derive(Debug, Default)]
pub(crate) struct UploadPeriod
{
    current:  UploadStatistics,
    previous: UploadStatistics,
}

// One short critical section per successful operation keeps related fields together.
// Never hold this lock across GPU calls, profiling or report publication.
fn period(context: &Context) -> std::sync::MutexGuard<'_, UploadPeriod>
{
    context.uploads.lock().unwrap_or_else(|error| error.into_inner())
}

/// Coherent totals since context creation. Reading does not advance the reporting period.
pub fn snapshot_uploads(context: &Context) -> UploadStatistics
{
    period(context).current
}

/// Compare successive snapshots of the same context, modulo 2^64 per field.
/// The exact increment is recoverable if it is less than 2^64 between samples.
pub fn delta_uploads(previous: &UploadStatistics, current: &UploadStatistics) -> UploadStatistics
{
    UploadStatistics
    {
        buffer_writes:        current.buffer_writes.wrapping_sub(previous.buffer_writes),
        buffer_bytes:         current.buffer_bytes.wrapping_sub(previous.buffer_bytes),
        texture_writes:       current.texture_writes.wrapping_sub(previous.texture_writes),
        texture_bytes:        current.texture_bytes.wrapping_sub(previous.texture_bytes),
        instance_allocations: current.instance_allocations.wrapping_sub(previous.instance_allocations),
        instance_writes:      current.instance_writes.wrapping_sub(previous.instance_writes),
        uploaded_instances:   current.uploaded_instances.wrapping_sub(previous.uploaded_instances),
        instance_bytes:       current.instance_bytes.wrapping_sub(previous.instance_bytes),
        external_bytes:       current.external_bytes.wrapping_sub(previous.external_bytes),
    }
}

/// Closes one context-wide period in lock acquisition order, including abandoned frames.
/// Overlapping frames share this cursor, regardless of thread or encoder count.
pub(crate) fn collect_uploads(context: &Context) -> UploadStatistics
{
    let mut state = period(context);
    let delta     = delta_uploads(&state.previous, &state.current);
    state.previous = state.current;
    delta
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameOutcome
{
    #[default]
    Recording,
    Submitted,
    Abandoned,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic
{
    pub context: String,
    pub message: String,
}
#[derive(Clone, Debug, Default)]
pub struct FrameReport
{
    pub outcome:    FrameOutcome,
    pub frame_id:   u64,
    pub statistics: FrameStatistics,
    /// Logical allocations and current pages of an explicitly selected buffer allocator.

    pub buffers:     Option<super::buffer::BufferMemoryStats>,
    pub diagnostics: Vec<Diagnostic>,
}
thread_local! { static FRAME: RefCell<FrameReport> = RefCell::default(); }
pub(crate) fn reset()
{
    FRAME.with_borrow_mut(|r| *r = FrameReport::default());
}
/// Begin accounting before preparing resources for an image.
pub fn begin()
{
    reset();
    static NEXT_FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT_FRAME.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    FRAME.with_borrow_mut(|r| r.frame_id = id);
}
pub fn snapshot() -> FrameReport
{
    let mut result = FRAME.with_borrow(Clone::clone);
    // Les statistiques des buffers sont propres à chaque allocateur.
    result.buffers = None;
    result
}
/// Rapport de frame enrichi des statistiques d'un allocateur choisi explicitement.
pub fn snapshot_with_allocator(allocator: &super::buffer::BufferAllocator) -> FrameReport
{
    let mut result = snapshot();
    result.buffers = Some(allocator.memory_stats());
    result
}

pub fn submitted(context: &Context)
{
    publish(current_id(), FrameOutcome::Submitted, collect_uploads(context));
}
pub fn abandoned(context: &Context)
{
    publish(current_id(), FrameOutcome::Abandoned, collect_uploads(context));
}
pub(crate) fn current_id() -> u64
{
    FRAME.with_borrow(|report| report.frame_id)
}
pub(crate) fn publish(id: u64, outcome: FrameOutcome, uploads: UploadStatistics)
{
    FRAME.with_borrow_mut(|report|
        {
            report.frame_id           = id;
            report.outcome            = outcome;
            report.statistics.uploads = uploads;
        });
}
pub fn diagnostic(context: impl Into<String>, message: impl Into<String>)
{
    let diagnostic = Diagnostic
    {
        context: context.into(),
        message: message.into()
    };
    let _ = FRAME.try_with(|frame|
        {
            if let Ok(mut report) = frame.try_borrow_mut()
            {
                report.diagnostics.push(diagnostic);
            }
        });
}
pub fn record_instances(instances: u64)
{
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.drawn_instances,Quantity::new(instances));
        }));
    FRAME.with_borrow_mut(|r| r.statistics.render.drawn_instances += instances);
}
pub(crate) fn record_draw(instances: u64)
{
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.draw_calls,Quantity::new(1));
            counter::increment(b.drawn_instances,Quantity::new(instances));
        }));
    FRAME.with_borrow_mut(|r|
        {
            r.statistics.render.draw_calls      += 1;
            r.statistics.render.drawn_instances += instances;
        });
}
pub(crate) fn record_batch()
{
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.batches,Quantity::new(1));
        }));
    FRAME.with_borrow_mut(|r| r.statistics.render.batches += 1);
}
/// Declares one successful buffer write outside the instrumented Velum helpers.
pub fn record_buffer_write(context: &Context, bytes: u64)
{
    #[cfg(feature = "profiling-metrics")]
    let _metrics = crate::profiling::mask_foreign(context);
    if bytes != 0
    {
        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.buffer_writes,Quantity::new(1));
            counter::increment(b.buffer_bytes,Quantity::new(bytes));
            crate::profiling::metrics::histogram::observe(b.buffer_sizes,Quantity::new(bytes));
        }));
        let u = &mut period(context).current;
        u.buffer_writes = u.buffer_writes.wrapping_add(1);
        u.buffer_bytes  = u.buffer_bytes.wrapping_add(bytes);
    }
}
/// Declares one successful texture write outside the instrumented Velum helpers.
pub fn record_texture_write(context: &Context, bytes: u64)
{
    #[cfg(feature = "profiling-metrics")]
    let _metrics = crate::profiling::mask_foreign(context);
    if bytes != 0
    {
        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.texture_writes,Quantity::new(1));
            counter::increment(b.texture_bytes,Quantity::new(bytes));
            crate::profiling::metrics::histogram::observe(b.texture_sizes,Quantity::new(bytes));
        }));
        let u = &mut period(context).current;
        u.texture_writes = u.texture_writes.wrapping_add(1);
        u.texture_bytes  = u.texture_bytes.wrapping_add(bytes);
    }
}
/// Instance bytes belong exclusively to the instance category.
pub fn record_instance_upload(context: &Context, instances: u64, bytes: u64)
{
    record_instances_upload(context, instances, bytes, false);
}

pub(crate) fn record_allocated_instances(context: &Context, instances: u64, bytes: u64)
{
    record_instances_upload(context, instances, bytes, true);
}

fn record_instances_upload(context: &Context, instances: u64, bytes: u64, allocated: bool)
{
    #[cfg(feature = "profiling-metrics")]
    let _metrics = crate::profiling::mask_foreign(context);
    if bytes != 0
    {
        crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.instance_allocations,Quantity::new(u64::from(allocated)));
            counter::increment(b.instance_writes,Quantity::new(1));
            counter::increment(b.uploaded_instances,Quantity::new(instances));
            counter::increment(b.instance_bytes,Quantity::new(bytes));
            crate::profiling::metrics::histogram::observe(b.instance_sizes,Quantity::new(bytes));
        }));
        let u = &mut period(context).current;
        u.instance_allocations = u.instance_allocations.wrapping_add(u64::from(allocated));
        u.instance_writes      = u.instance_writes.wrapping_add(1);
        u.uploaded_instances   = u.uploaded_instances.wrapping_add(instances);
        u.instance_bytes       = u.instance_bytes.wrapping_add(bytes);
    }
}
pub fn record_dispatch()
{
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.dispatches,Quantity::new(1));
        }));
    FRAME.with_borrow_mut(|r| r.statistics.render.dispatches += 1);
}
pub(crate) fn render_pass()
{
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.render_passes,Quantity::new(1));
        }));
    FRAME.with_borrow_mut(|r| r.statistics.render.render_passes += 1);
}
pub(crate) fn compute_pass()
{
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.compute_passes,Quantity::new(1));
        }));
    FRAME.with_borrow_mut(|r| r.statistics.render.compute_passes += 1);
}
pub(crate) fn text_draw()
{
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.text_draws,Quantity::new(1));
        }));
    FRAME.with_borrow_mut(|r| r.statistics.render.text_draws += 1);
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ExternalCounters
{
    pub draw_calls: u64,
    pub instances:  u64,
    /// Untyped upload bytes. Use the typed recording functions for classified writes.

    pub uploaded_bytes: u64,
    pub render_passes:  u64,
    pub compute_passes: u64,
    pub batches:        u64,
}
/// Custom operations can report commands not encoded through Velum helpers.
pub fn record_external(context: &Context, counters: ExternalCounters)
{
    #[cfg(feature = "profiling-metrics")]
    let _metrics = crate::profiling::mask_foreign(context);
    crate::record_metric!(crate::profiling::metrics::builtin::record(|b| {
            use crate::profiling::metrics::{counter,Quantity};
            counter::increment(b.draw_calls,Quantity::new(counters.draw_calls));
            counter::increment(b.drawn_instances,Quantity::new(counters.instances));
            counter::increment(b.external_bytes,Quantity::new(counters.uploaded_bytes));
            counter::increment(b.render_passes,Quantity::new(counters.render_passes));
            counter::increment(b.compute_passes,Quantity::new(counters.compute_passes));
            counter::increment(b.batches,Quantity::new(counters.batches));
        }));
    if counters.uploaded_bytes != 0
    {
        let u = &mut period(context).current;
        u.external_bytes = u.external_bytes.wrapping_add(counters.uploaded_bytes);
    }
    FRAME.with_borrow_mut(|r|
        {
            let render = &mut r.statistics.render;
            render.draw_calls      += counters.draw_calls;
            render.drawn_instances += counters.instances;
            render.render_passes   += counters.render_passes;
            render.compute_passes  += counters.compute_passes;
            render.batches         += counters.batches;
        });
}
