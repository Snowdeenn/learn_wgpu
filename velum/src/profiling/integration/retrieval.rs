use crate::backend::context::Context;
use crate::profiling::{CollectedCpuEvent, FrameProfile, collect, take_outside_events};

use super::{context::drain_completed, frame::FrameProfilingError};

/// Takes completed profiles in finalization order.
pub fn take_completed_frames(context: &Context) -> Result<Vec<FrameProfile>, FrameProfilingError>
{
    #[cfg(feature = "profiling-gpu")]
    crate::profiling::gpu::poll(context);
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;

    Ok(drain_completed(&mut state))
}
pub fn pop_completed_frame(context: &Context) -> Result<Option<FrameProfile>, FrameProfilingError>
{
    #[cfg(feature = "profiling-gpu")]
    crate::profiling::gpu::poll(context);
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;

    Ok(state.completed.pop_front())
}
pub fn dropped_profile_count(context: &Context) -> Result<u64, FrameProfilingError>
{
    let state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;

    Ok(state.dropped_profiles)
}
pub fn take_session_events(context: &Context) -> Result<Vec<CollectedCpuEvent>, FrameProfilingError>
{
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;
    let Some(session) = state.session.as_mut() else
    {
        return Ok(Vec::new());
    };

    collect(session);
    Ok(take_outside_events(session))
}
