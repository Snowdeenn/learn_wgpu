use crate::profiling::{EncoderId, ProfilingContext};
use std::time::Duration;

macro_rules! identity {
    ($name:ident,$next:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(u64);
        pub(super) fn $next() -> $name {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(1);
            $name(NEXT.fetch_add(1, Ordering::Relaxed))
        }
    };
}
identity!(GpuScopeId, next_scope);
identity!(SubmissionId, next_submission);
identity!(QueryBlockId, next_block);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimestampPair
{
    pub start: u32,
    pub end:   u32,
}
pub fn duration(start: u64, end: u64, period_ns: f32) -> Option<Duration>
{
    if !period_ns.is_finite()
        || period_ns <= 0.
    {
        return None;
    }
    Duration::try_from_secs_f64(end.checked_sub(start)? as f64 * f64::from(period_ns) * 1e-9).ok()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuScopeKind
{
    RenderPass,
    ComputePass,
    EncoderOperation,
    Custom,
}
#[derive(Debug)]
pub struct GpuScope
{
    pub id:       GpuScopeId,
    pub parent:   Option<GpuScopeId>,
    pub name:     std::borrow::Cow<'static, str>,
    pub kind:     GpuScopeKind,
    pub block:    QueryBlockId,
    pub pair:     TimestampPair,
    pub start:    u64,
    pub end:      u64,
    pub duration: Option<Duration>,
}
#[derive(Debug)]
pub struct GpuEncoderProfile
{
    pub context:    ProfilingContext,
    pub encoder:    EncoderId,
    pub submission: SubmissionId,
    pub scopes:     Vec<GpuScope>,
    pub lost:       u64,
    pub failed:     bool,
}
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum GpuFrameStatus
{
    #[default]
    Disabled,
    Unsupported,
    Pending,
    Complete,
    Partial,
    Failed,
}
#[derive(Debug, Default)]
pub struct GpuFrameProfile
{
    pub status:    GpuFrameStatus,
    pub encoders:  Vec<GpuEncoderProfile>,
    pub lost:      u64,
    pub abandoned: u64,
}
