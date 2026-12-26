use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use super::super::{collector::SessionBatch, identity::FrameId};

const MAX_LOSS_CONTEXTS: usize = 1024;

pub(crate) struct SessionInbox
{
    pub(crate) metrics: crate::profiling::metrics::local::Shared,
    state:              Mutex<InboxState>,
    max_batches:        usize,
}

#[derive(Default)]
struct InboxState
{
    contents: InboxContents,
    closed:   bool,
}

#[derive(Default)]
pub(in crate::profiling) struct InboxContents
{
    pub(in crate::profiling) batches: VecDeque<SessionBatch>,
    pub(in crate::profiling) losses:  HashMap<Option<FrameId>, u64>,
}

pub(super) enum EnqueueOutcome
{
    Accepted,
    Full
    {
        unattributed: u64
    },
    Closed,
}

pub(in crate::profiling) fn create_inbox(max_batches: usize) -> SessionInbox
{
    SessionInbox
    {
        metrics: Default::default(),
        state:   Mutex::default(),
        max_batches,
    }
}

pub(in crate::profiling) fn close_inbox(inbox: &SessionInbox)
{
    inbox.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).closed = true;
}

pub(super) fn enqueue_batch(inbox: &SessionInbox, batch: SessionBatch) -> EnqueueOutcome
{
    let mut state = inbox.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if state.closed
    {
        return EnqueueOutcome::Closed;
    }
    if state.contents.batches.len() < inbox.max_batches
    {
        state.contents.batches.push_back(batch);
        return EnqueueOutcome::Accepted;
    }

    let losses = &mut state.contents.losses;
    let entries = batch
        .events
        .iter()
        .map(|event| (event.context.frame(), 1))
        .chain(batch.dropped_events.iter().map(|loss| (loss.context.frame(), loss.count)));
    let mut unattributed = 0u64;
    for (frame, count) in entries
    {
        if let Some(total) = losses.get_mut(&frame)
        {
            *total = total.saturating_add(count);
        }
        else if losses.len() < MAX_LOSS_CONTEXTS
        {
            losses.insert(frame, count);
        }
        else
        {
            unattributed = unattributed.saturating_add(count);
        }
    }
    EnqueueOutcome::Full
    {
        unattributed
    }
}

pub(in crate::profiling) fn drain_inbox(inbox: &SessionInbox) -> InboxContents
{
    std::mem::take(&mut inbox.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contents)
}
