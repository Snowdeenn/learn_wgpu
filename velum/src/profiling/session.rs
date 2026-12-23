use super::identity::{FrameId, SessionId};
use super::config::ProfilingConfig;
use super::collector::EventKind;
use super::context::{ProfilingContext, frame_context};
use super::frame::{CollectedCpuEvent, CollectionStatus, FrameProfile, aggregate_cpu};
use super::publication::{SessionInbox, close_inbox, create_inbox, drain_inbox, register_session, unregister_session};
use std::collections::HashMap;
use std::sync::Arc;
use crate::backend::report::FrameOutcome;

const MAX_INBOX_BATCHES:  usize = 64;
const MAX_PENDING_FRAMES: usize = 64;
const MAX_FRAME_EVENTS:   usize = 16_384;
const MAX_OUTSIDE_EVENTS: usize = 16_384;

pub struct ProfilingSession
{
    id:             SessionId,
    config:         ProfilingConfig,
    inbox:          Arc<SessionInbox>,
    frames:         HashMap<FrameId, PendingFrameProfile>,
    outside_events: Vec<CollectedCpuEvent>,
}

struct PendingFrameProfile
{
    outcome:        Option<FrameOutcome>,
    status:         CollectionStatus,
    events:         Vec<CollectedCpuEvent>,
    dropped_events: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError
{
    TooManyPendingFrames,
    UnknownFrame,
    FrameActive,
    CpuCollectionPending,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CollectionReport
{
    pub frame_events:           usize,
    pub frame_dropped_events:   u64,
    pub outside_events:         usize,
    pub outside_dropped_events: u64,
    /// Events for frames that are unknown, finalized or already sealed for CPU collection.

    pub late_events:         usize,
    pub late_dropped_events: u64,
}

impl ProfilingSession
{
    pub const fn id(&self) -> SessionId
    {
        self.id
    }

    pub const fn config(&self) -> &ProfilingConfig
    {
        &self.config
    }
    pub fn has_pending_frames(&self) -> bool
    {
        !self.frames.is_empty()
    }
}
impl Drop for ProfilingSession
{
    fn drop(&mut self)
    {
        close_inbox(&self.inbox);
        unregister_session(self.id);
    }
}

pub fn create_session(config: ProfilingConfig) -> ProfilingSession
{
    let inbox = Arc::new(create_inbox(MAX_INBOX_BATCHES));
    let id    = super::identity::next_session_id();
    register_session(id, &inbox);

    ProfilingSession
    {
        id,
        config,
        inbox,
        frames:         HashMap::new(),
        outside_events: Vec::new(),
    }
}

/// Opens a frame and returns the context to install on its producer threads.
pub fn begin_frame(session: &mut ProfilingSession) -> Result<ProfilingContext, FrameError>
{
    if session.frames.len() >= MAX_PENDING_FRAMES
    {
        return Err(FrameError::TooManyPendingFrames);
    }

    let context = frame_context(session);
    let status = if cfg!(feature = "profiling-cpu")
        && session.config.cpu
    {
        CollectionStatus::Pending
    }
    else
    {
        CollectionStatus::Disabled
    };
    session
        .frames
        .insert(context.frame().expect("frame context has an id"), PendingFrameProfile
        {
            outcome: None,
            status,
            events:         Vec::new(),
            dropped_events: 0,
        });
    Ok(context)
}

/// Marks logical frame end while leaving its CPU collection open.
pub fn end_frame(session: &mut ProfilingSession, frame: FrameId) -> Result<(), FrameError>
{
    end_frame_with_outcome(session, frame, FrameOutcome::Submitted)
}

pub(super) fn end_frame_with_outcome(
    session: &mut ProfilingSession,
    frame: FrameId,
    outcome: FrameOutcome,
) -> Result<(), FrameError>
{
    session.frames.get_mut(&frame).ok_or(FrameError::UnknownFrame)?.outcome.get_or_insert(outcome);
    Ok(())
}

#[cfg(feature = "profiling")]
pub(super) fn ended_pending_frames(session: &ProfilingSession) -> Vec<FrameId>
{
    session.frames.iter().filter_map(|(&id, frame)| frame.outcome.map(|_| id)).collect()
}

/// Reports collection progress. Hierarchy validation can mark the final CPU profile partial.
pub fn cpu_collection_status(session: &ProfilingSession, frame: FrameId) -> Result<CollectionStatus, FrameError>
{
    Ok(session.frames.get(&frame).ok_or(FrameError::UnknownFrame)?.status)
}

fn pending_cpu_frame(session: &mut ProfilingSession, frame: FrameId) -> Option<&mut PendingFrameProfile>
{
    session.frames.get_mut(&frame).filter(|frame| frame.status == CollectionStatus::Pending)
}

fn collect_loss(session: &mut ProfilingSession, report: &mut CollectionReport, frame: Option<FrameId>, count: u64)
{
    let total = match frame
    {
        Some(frame) => match pending_cpu_frame(session, frame)
        {
            Some(frame) =>
            {
                frame.dropped_events = frame.dropped_events.saturating_add(count);
                &mut report.frame_dropped_events
            }
            None => &mut report.late_dropped_events,
        },
        None => &mut report.outside_dropped_events,
    };
    *total = total.saturating_add(count);
}

/// Drains currently published batches. An empty inbox leaves pending CPU collection open.
pub fn collect(session: &mut ProfilingSession) -> CollectionReport
{
    let mut report = CollectionReport::default();
    let inbox      = drain_inbox(&session.inbox);
    for batch in inbox.batches
    {
        for event in batch.events
        {
            let EventKind::CpuScope(cpu) = event.kind;
            let collected = CollectedCpuEvent
            {
                collector: batch.collector,
                event:     cpu
            };
            if let Some(frame_id) = event.context.frame()
            {
                match pending_cpu_frame(session, frame_id)
                {
                    Some(frame) if frame.events.len() < MAX_FRAME_EVENTS =>
                    {
                        frame.events.push(collected);
                        report.frame_events += 1;
                    }
                    Some(_) => collect_loss(session, &mut report, Some(frame_id), 1),
                    None    => report.late_events += 1,
                }
            }
            else if session.outside_events.len() < MAX_OUTSIDE_EVENTS
            {
                session.outside_events.push(collected);
                report.outside_events += 1;
            }
            else
            {
                collect_loss(session, &mut report, None, 1);
            }
        }
        for loss in batch.dropped_events
        {
            collect_loss(session, &mut report, loss.context.frame(), loss.count);
        }
    }
    for (frame, count) in inbox.losses
    {
        collect_loss(session, &mut report, frame, count);
    }
    report
}

pub fn take_outside_events(session: &mut ProfilingSession) -> Vec<CollectedCpuEvent>
{
    std::mem::take(&mut session.outside_events)
}

/// Call after ending the frame and confirming all its CPU producers have published.
/// Drains the inbox and seals CPU collection for this frame.
pub fn complete_cpu_collection(session: &mut ProfilingSession, frame: FrameId,) -> Result<CollectionReport, FrameError>
{
    if session.frames.get(&frame).ok_or(FrameError::UnknownFrame)?.outcome.is_none()
    {
        return Err(FrameError::FrameActive);
    }
    let report = collect(session);
    if let Some(frame) = pending_cpu_frame(session, frame)
    {
        frame.status = if frame.dropped_events > 0
        {
            CollectionStatus::Partial
        }
        else
        {
            CollectionStatus::Complete
        };
    }
    Ok(report)
}

/// Takes the ended frame and builds its owned profile once CPU collection is settled.
pub fn finalize_frame(session: &mut ProfilingSession, frame: FrameId) -> Result<FrameProfile, FrameError>
{
    let pending = session.frames.get(&frame).ok_or(FrameError::UnknownFrame)?;
    let outcome = pending.outcome.ok_or(FrameError::FrameActive)?;
    if pending.status == CollectionStatus::Pending
    {
        return Err(FrameError::CpuCollectionPending);
    }
    let pending = session.frames.remove(&frame).ok_or(FrameError::UnknownFrame)?;
    let cpu     = aggregate_cpu(pending.events, pending.dropped_events, pending.status);
    Ok(FrameProfile
        {
            session: session.id,
            frame,
            outcome,
            cpu
        })
}
