use super::*;
use std::sync::{Arc, Mutex};
use std::time::Instant;

// Each registered producer owns exactly one strong reference until it publishes or drops.
// Registration and sealing are serialized by ContextProfiling. Producers never lock it.
pub(crate) type Ticket = Arc<Mutex<GpuFrameProfile>>;
#[derive(Default)]
pub(crate) struct PendingGpuFrame
{
    pub ticket: Option<Ticket>,
    pub status: GpuFrameStatus,
    pub closed: Option<Instant>,
}
pub(crate) fn ready(p: &PendingGpuFrame) -> bool
{
    p.ticket.as_ref().is_none_or(|t| Arc::strong_count(t) == 1) || p.closed.is_some_and(|t| t.elapsed().as_secs() >= 30)
}
pub(crate) fn finish_frame(p: PendingGpuFrame) -> GpuFrameProfile
{
    let Some(t) = p.ticket else
    {
        return GpuFrameProfile
        {
            status: p.status,
            ..Default::default()
        };
    };
    let mut f       = t.lock().unwrap_or_else(|e| e.into_inner());
    let mut result  = std::mem::take(&mut *f);
    let outstanding = Arc::strong_count(&t) - 1;
    result.lost += outstanding as u64;
    let failed = result.encoders.iter().any(|e| e.failed);
    result.status = if failed
        && result.encoders.iter().all(|e| e.scopes.is_empty())
    {
        GpuFrameStatus::Failed
    }
    else if failed
        || result.abandoned > 0
        || result.lost      > 0
    {
        GpuFrameStatus::Partial
    }
    else
    {
        GpuFrameStatus::Complete
    };
    result
}
pub(super) fn publish_frame(ticket: Ticket, profile: GpuEncoderProfile)
{
    let mut f = ticket.lock().unwrap_or_else(|e| e.into_inner());
    f.lost += profile.lost;
    if f.encoders.len() >= 1024
        || f.encoders.iter().map(|e| e.scopes.len()).sum::<usize>() + profile.scopes.len() > 65536
    {
        f.lost += profile.scopes.len().max(1) as u64;
    }
    else
    {
        f.encoders.push(profile);
    }
}

/// Collection status of an open or queued frame. Returns None after retrieval or eviction.
pub fn frame_status(
    context: &crate::backend::context::Context,
    frame: crate::profiling::FrameId,
) -> Result<Option<GpuFrameStatus>, crate::profiling::FrameProfilingError>
{
    let state = context
        .profiling
        .lock()
        .map_err(|_| crate::profiling::FrameProfilingError::StatePoisoned)?;
    Ok(state
        .session
        .as_ref()
        .and_then(|session| crate::profiling::session::gpu_status(session, frame))
        .or_else(|| state.completed.iter().find(|f| f.frame == frame).map(|f| f.gpu.status)))
}
