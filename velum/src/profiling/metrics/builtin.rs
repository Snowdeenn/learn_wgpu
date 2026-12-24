//! Native commands count encoded work, including abandoned frames. Upload byte counts
//! are source payload sizes, excluding padding added by the driver. Instance writes
//! are a separate category. Particle and scratch distributions sample each component.
use super::registry::{register_counter, register_gauge, register_histogram};
use super::*;
use std::sync::OnceLock;
pub struct BuiltinMetrics
{
    pub chunks:               Counter<OperationUnit>,
    pub draw_calls:           Counter<OperationUnit>,
    pub dispatches:           Counter<OperationUnit>,
    pub render_passes:        Counter<OperationUnit>,
    pub compute_passes:       Counter<OperationUnit>,
    pub batches:              Counter<OperationUnit>,
    pub text_draws:           Counter<OperationUnit>,
    pub buffer_writes:        Counter<OperationUnit>,
    pub texture_writes:       Counter<OperationUnit>,
    pub instance_writes:      Counter<OperationUnit>,
    pub instance_allocations: Counter<OperationUnit>,
    pub allocations:          Counter<OperationUnit>,
    pub deallocations:        Counter<OperationUnit>,
    pub render_pipelines:     Counter<OperationUnit>,
    pub compute_pipelines:    Counter<OperationUnit>,
    pub bind_groups:          Counter<OperationUnit>,
    pub texture_creations:    Counter<OperationUnit>,
    pub scratch_resets:       Counter<OperationUnit>,
    pub scratch_rejections:   Counter<OperationUnit>,
    pub query_blocks_created: Counter<OperationUnit>,
    pub timestamps_lost:      Counter<OperationUnit>,
    pub readback_failures:    Counter<OperationUnit>,
    pub buffer_bytes:         Counter<ByteUnit>,
    pub texture_bytes:        Counter<ByteUnit>,
    pub instance_bytes:       Counter<ByteUnit>,
    pub external_bytes:       Counter<ByteUnit>,
    pub drawn_instances:      Counter<ElementUnit>,
    pub uploaded_instances:   Counter<ElementUnit>,
    pub spawn_requested:      Counter<ElementUnit>,
    pub spawned:              Counter<ElementUnit>,
    pub rejected:             Counter<ElementUnit>,
    pub expired:              Counter<ElementUnit>,
    pub logical_bytes:        Gauge<ByteUnit>,
    pub page_capacity:        Gauge<ByteUnit>,
    pub active_allocations:   Gauge<ElementUnit>,
    pub active_pages:         Gauge<ElementUnit>,
    pub pending_submissions:  Gauge<ElementUnit>,
    pub active_blocks:        Gauge<ElementUnit>,
    pub buffer_sizes:         Histogram<ByteUnit>,
    pub texture_sizes:        Histogram<ByteUnit>,
    pub instance_sizes:       Histogram<ByteUnit>,
    pub batch_sizes:          Histogram<ElementUnit>,
    pub scratch_capacity:     Histogram<ElementUnit>,
    pub scratch_high_water:   Histogram<ElementUnit>,
    pub particle_alive:       Histogram<ElementUnit>,
    pub particle_capacity:    Histogram<ElementUnit>,
    pub render_creation:      Histogram<DurationUnit>,
    pub compute_creation:     Histogram<DurationUnit>,
    pub binding_resolution:   Histogram<DurationUnit>,
}
static BUILTINS: OnceLock<Result<BuiltinMetrics, MetricRegistrationError>> = OnceLock::new();
fn register() -> Result<BuiltinMetrics, MetricRegistrationError>
{
    let byte_bounds = HistogramConfig::new(
        [64, 256, 1024, 4096, 16384, 65536, 262144, 1048576, 16777216].map(bytes),
    );
    let element_bounds =
        HistogramConfig::new([1, 4, 16, 64, 256, 1024, 4096, 16384, 65536].map(elements));
    let time_bounds = HistogramConfig::new(
        [100, 1000, 10000, 100000, 1000000, 10000000, 100000000].map(nanoseconds),
    );
    Ok(BuiltinMetrics
        {
            chunks:        register_counter("velum.chunks", "successful prepared instance chunks")?,
            draw_calls:    register_counter::<OperationUnit>("velum.draw_calls", "draw calls")?,
            dispatches:    register_counter::<OperationUnit>("velum.dispatches", "dispatches")?,
            render_passes: register_counter::<OperationUnit>("velum.render_passes", "render passes")?,
            compute_passes: register_counter::<OperationUnit>(
                "velum.compute_passes",
                "compute passes",
            )?,
            batches:       register_counter::<OperationUnit>("velum.batches", "batches")?,
            text_draws:    register_counter::<OperationUnit>("velum.text_draws", "text draws")?,
            buffer_writes: register_counter::<OperationUnit>("velum.buffer_writes", "buffer writes")?,
            texture_writes: register_counter::<OperationUnit>(
                "velum.texture_writes",
                "texture writes",
            )?,
            instance_writes: register_counter::<OperationUnit>(
                "velum.instance_writes",
                "instance writes",
            )?,
            instance_allocations: register_counter::<OperationUnit>(
                "velum.instance_allocations",
                "instance allocations",
            )?,
            allocations:   register_counter::<OperationUnit>("velum.allocations", "allocations")?,
            deallocations: register_counter::<OperationUnit>("velum.deallocations", "deallocations")?,
            render_pipelines: register_counter::<OperationUnit>(
                "velum.render_pipelines",
                "render pipelines",
            )?,
            compute_pipelines: register_counter::<OperationUnit>(
                "velum.compute_pipelines",
                "compute pipelines",
            )?,
            bind_groups: register_counter::<OperationUnit>("velum.bind_groups", "bind groups")?,
            texture_creations: register_counter::<OperationUnit>(
                "velum.texture_creations",
                "texture creations",
            )?,
            scratch_resets: register_counter::<OperationUnit>(
                "velum.scratch_resets",
                "scratch resets",
            )?,
            scratch_rejections: register_counter::<OperationUnit>(
                "velum.scratch_rejections",
                "scratch rejections",
            )?,
            query_blocks_created: register_counter::<OperationUnit>(
                "velum.query_blocks_created",
                "query blocks created",
            )?,
            timestamps_lost: register_counter::<OperationUnit>(
                "velum.timestamps_lost",
                "timestamps lost",
            )?,
            readback_failures: register_counter::<OperationUnit>(
                "velum.readback_failures",
                "readback failures",
            )?,
            buffer_bytes:   register_counter::<ByteUnit>("velum.buffer_bytes", "buffer bytes")?,
            texture_bytes:  register_counter::<ByteUnit>("velum.texture_bytes", "texture bytes")?,
            instance_bytes: register_counter::<ByteUnit>("velum.instance_bytes", "instance bytes")?,
            external_bytes: register_counter::<ByteUnit>("velum.external_bytes", "external bytes")?,
            drawn_instances: register_counter::<ElementUnit>(
                "velum.drawn_instances",
                "drawn instances",
            )?,
            uploaded_instances: register_counter::<ElementUnit>(
                "velum.uploaded_instances",
                "uploaded instances",
            )?,
            spawn_requested: register_counter::<ElementUnit>(
                "velum.spawn_requested",
                "spawn requested",
            )?,
            spawned:       register_counter::<ElementUnit>("velum.spawned", "spawned")?,
            rejected:      register_counter::<ElementUnit>("velum.rejected", "rejected")?,
            expired:       register_counter::<ElementUnit>("velum.expired", "expired")?,
            logical_bytes: register_gauge::<ByteUnit>("velum.logical_bytes", "logical bytes")?,
            page_capacity: register_gauge::<ByteUnit>("velum.page_capacity", "page capacity")?,
            active_allocations: register_gauge::<ElementUnit>(
                "velum.active_allocations",
                "active allocations",
            )?,
            active_pages: register_gauge::<ElementUnit>("velum.active_pages", "active pages")?,
            pending_submissions: register_gauge::<ElementUnit>(
                "velum.pending_submissions",
                "pending submissions",
            )?,
            active_blocks: register_gauge::<ElementUnit>("velum.active_blocks", "active blocks")?,
            buffer_sizes: register_histogram::<ByteUnit>(
                "velum.buffer_sizes",
                "buffer sizes",
                byte_bounds.clone(),
            )?,
            texture_sizes: register_histogram::<ByteUnit>(
                "velum.texture_sizes",
                "texture sizes",
                byte_bounds.clone(),
            )?,
            instance_sizes: register_histogram::<ByteUnit>(
                "velum.instance_sizes",
                "instance sizes",
                byte_bounds.clone(),
            )?,
            batch_sizes: register_histogram::<ElementUnit>(
                "velum.batch_sizes",
                "batch sizes",
                element_bounds.clone(),
            )?,
            scratch_capacity: register_histogram::<ElementUnit>(
                "velum.scratch_capacity",
                "scratch capacity",
                element_bounds.clone(),
            )?,
            scratch_high_water: register_histogram::<ElementUnit>(
                "velum.scratch_high_water",
                "scratch high water",
                element_bounds.clone(),
            )?,
            particle_alive: register_histogram::<ElementUnit>(
                "velum.particle_alive",
                "particle alive",
                element_bounds.clone(),
            )?,
            particle_capacity: register_histogram::<ElementUnit>(
                "velum.particle_capacity",
                "particle capacity",
                element_bounds.clone(),
            )?,
            render_creation: register_histogram::<DurationUnit>(
                "velum.render_creation",
                "render creation",
                time_bounds.clone(),
            )?,
            compute_creation: register_histogram::<DurationUnit>(
                "velum.compute_creation",
                "compute creation",
                time_bounds.clone(),
            )?,
            binding_resolution: register_histogram::<DurationUnit>(
                "velum.binding_resolution",
                "binding resolution",
                time_bounds.clone(),
            )?,
        })
}
pub(crate) fn initialize()
{
    BUILTINS.get_or_init(register);
}
pub fn catalog() -> Option<&'static BuiltinMetrics>
{
    BUILTINS.get()?.as_ref().ok()
}
#[doc(hidden)]
pub fn record(f: impl FnOnce(&BuiltinMetrics))
{
    if let Some(b) = catalog()
    {
        f(b)
    }
}
#[cfg(feature = "profiling-metrics")]
pub(crate) fn start() -> Option<std::time::Instant>
{
    crate::profiling::current_context()
        .filter(|c| c.config().metrics)
        .map(|_| std::time::Instant::now())
}
#[cfg(feature = "profiling-metrics")]
pub(crate) fn elapsed(start: Option<std::time::Instant>, f: impl FnOnce(&BuiltinMetrics) -> Histogram<DurationUnit>,)
{
    if let Some(start) = start
    {
        record(|b|
            {
                histogram::observe(
                    f(b),
                    nanoseconds(start.elapsed().as_nanos().min(u64::MAX as u128) as u64),
                )
            })
    }
}
#[cfg(feature = "profiling-metrics")]
pub(crate) fn structural(s: &crate::profiling::ProfilingSession, mut set: impl FnMut(MetricId, u64),) -> bool
{
    let Some(owner) = &s.metrics.owner else
    {
        return true;
    };
    let Some(context) = owner.upgrade() else
    {
        return false;
    };
    let Some(b) = catalog() else
    {
        return false
    };
    let Some([bytes, count, capacity, pages]) = crate::backend::buffer::aggregate(&context) else
    {
        return false;
    };
    set(b.logical_bytes.id(), bytes);
    set(b.active_allocations.id(), count);
    set(b.page_capacity.id(), capacity);
    set(b.active_pages.id(), pages);
    #[cfg(feature = "profiling-gpu")]
    {
        let Some((pending, blocks)) = crate::profiling::gpu::activity(&context.gpu) else
        {
            return false;
        };
        set(b.pending_submissions.id(), pending);
        set(b.active_blocks.id(), blocks);
    }
    true
}
/// Record a single native operation. Exported for downstream expansion of try_bind_group!.
#[doc(hidden)]
#[macro_export]
macro_rules! velum_operation {
    ($field:ident) => {
        $crate::record_metric!($crate::profiling::metrics::builtin::record(|catalog| {
            $crate::profiling::metrics::counter::increment(
                catalog.$field,
                $crate::profiling::metrics::operation(1),
            );
        }))
    };
}
