use crate::backend::{context::Context, report::FrameOutcome};
use crate::profiling::{
    CollectionReport, CollectionStatus, FrameId, FrameProfile, collect, complete_cpu_collection,
    cpu_collection_status, finalize_frame, publish_current,
    session::{end_frame_with_outcome, ended_pending_frames},
};

use super::{context::{drain_completed, push_completed}, frame::{FrameProfiling, FrameProfilingError}};

pub(crate) fn end_profiled_frame(
    context: &Context,
    profiling: FrameProfiling,
    outcome: FrameOutcome,
) -> Result<(), FrameProfilingError>
{
    publish_current();
    let mut state = context.profiling.lock().map_err(|_| FrameProfilingError::StatePoisoned)?;
    let session = state.session.as_mut().ok_or(FrameProfilingError::SessionUnavailable)?;
    if session.id() != profiling.session_id()
    {
        return Err(FrameProfilingError::SessionMismatch);
    }

    let frame = profiling.frame_id().ok_or(FrameProfilingError::MissingFrameId)?;
    end_frame_with_outcome(session, frame, outcome)?;
    // Keep published measurements in the inbox until their caller explicitly collects them.
    // A CPU-disabled frame can be finalized immediately.
    if cpu_collection_status(session, frame)? == CollectionStatus::Disabled
    {
        let profile = finalize_frame(session, frame)?;
        push_completed(&mut state, profile);
    }
    Ok(())
}

/// Lists logically ended frames whose CPU collection still needs confirmation.
pub fn pending_profiled_frames(context: &Context) -> Result<Vec<FrameId>, FrameProfilingError>
{
    let state = context.profiling.lock().map_err(|_| FrameProfilingError::StatePoisoned)?;
    Ok(state.session.as_ref().map(ended_pending_frames).unwrap_or_default())
}

/// Collects published events, including late data, without closing CPU collection.
pub fn collect_profiled(context: &Context) -> Result<CollectionReport, FrameProfilingError>
{
    let mut state = context.profiling.lock().map_err(|_| FrameProfilingError::StatePoisoned)?;
    Ok(state.session.as_mut().map(collect).unwrap_or_default())
}

/// Confirms that all CPU producers have closed their scopes and published, then finalizes the frame.
pub fn complete_profiled_frame_cpu(
    context: &Context,
    frame: FrameId,
) -> Result<CollectionReport, FrameProfilingError>
{
    let mut state = context.profiling.lock().map_err(|_| FrameProfilingError::StatePoisoned)?;
    let session = state.session.as_mut().ok_or(FrameProfilingError::SessionUnavailable)?;
    let report = complete_cpu_collection(session, frame)?;
    let profile = finalize_frame(session, frame)?;
    push_completed(&mut state, profile);
    Ok(report)
}

/// Takes completed profiles in finalization order.
pub fn take_completed_profiles(context: &Context) -> Result<Vec<FrameProfile>, FrameProfilingError>
{
    let mut state = context.profiling.lock().map_err(|_| FrameProfilingError::StatePoisoned)?;
    Ok(drain_completed(&mut state))
}
