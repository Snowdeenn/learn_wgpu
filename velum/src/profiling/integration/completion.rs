use crate::backend::{context::Context, report::FrameOutcome};
use crate::profiling::{
    CollectionReport, CollectionStatus, FrameId, collect, complete_cpu_collection, cpu_collection_status,
    finalize_frame, publish_current,
    session::{end_frame_with_outcome, ended_pending_frames},
};

use super::{
    context::push_completed,
    frame::{FrameProfiling, FrameProfilingError},
};

pub(crate) fn end_profiled_frame(
    context: &Context,
    profiling: FrameProfiling,
    outcome: FrameOutcome,
    uploads: crate::profiling::UploadStatistics,
) -> Result<(), FrameProfilingError>
{
    publish_current();
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;
    let session = state.session.as_mut().ok_or(FrameProfilingError::SessionUnavailable)?;
    if session.id() != profiling.session_id()
    {
        return Err(FrameProfilingError::SessionMismatch);
    }

    let frame = profiling.frame_id().ok_or(FrameProfilingError::MissingFrameId)?;
    end_frame_with_outcome(session, frame, outcome, uploads)?;
    // Keep published measurements in the inbox until their caller explicitly collects them.
    // Even without CPU producers, GPU tickets can keep the frame open.
    if cpu_collection_status(session, frame)? == CollectionStatus::Disabled
    {
        if crate::profiling::metrics::enabled(session)
        {
            complete_cpu_collection(session,frame)?;
        }
        try_finish(&mut state, frame)?;
    }
    Ok(())
}

/// Lists logically ended frames whose CPU collection still needs confirmation.
pub fn pending_profiled_frames(context: &Context) -> Result<Vec<FrameId>, FrameProfilingError>
{
    let state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;
    Ok(state
        .session
        .as_ref()
        .map(|s|
            {
                ended_pending_frames(s)
                    .into_iter()
                    .filter(|&id| cpu_collection_status(s, id) == Ok(CollectionStatus::Pending))
                    .collect()
            })
        .unwrap_or_default())
}

/// Collects published events, including late data, without closing CPU collection.
pub fn collect_profiled(context: &Context) -> Result<CollectionReport, FrameProfilingError>
{
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;
    Ok(state.session.as_mut().map(collect).unwrap_or_default())
}

/// Confirms that all CPU producers have closed their scopes and published, then finalizes if GPU collection is settled.
pub fn complete_profiled_frame_cpu(context: &Context, frame: FrameId) -> Result<CollectionReport, FrameProfilingError>
{
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;
    let session = state.session.as_mut().ok_or(FrameProfilingError::SessionUnavailable)?;
    let report  = complete_cpu_collection(session, frame)?;
    try_finish(&mut state, frame)?;
    Ok(report)
}

fn try_finish(state: &mut super::ContextProfiling, id: FrameId) -> Result<(), FrameProfilingError>
{
    let session = state.session.as_mut().ok_or(FrameProfilingError::SessionUnavailable)?;
    match finalize_frame(session, id)
    {
        Ok(profile) => push_completed(state, profile),
        #[cfg(feature = "profiling-gpu")]
        Err(crate::profiling::FrameError::GpuCollectionPending) => return Ok(()),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}
#[cfg(feature = "profiling-gpu")]
pub(crate) fn finish_ready(context: &Context)
{
    let Ok(mut state) = context.profiling.lock() else
    {
        return;
    };
    let Some(session) = state.session.as_ref() else
    {
        return
    };
    let ids = ended_pending_frames(session);
    for id in ids
    {
        let _ = try_finish(&mut state, id);
    }
}
