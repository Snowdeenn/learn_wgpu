mod inbox;
mod registry;

use super::collector::{CollectorBatch, flush_current, partition_batch};
use inbox::{EnqueueOutcome, enqueue_batch};
pub(super) use inbox::{SessionInbox, close_inbox, create_inbox, drain_inbox};
pub(super) use registry::{register_session, unregister_session};
pub(super) use registry::resolve_session;

/// Report for one consumed collector batch. Event counters exclude prior collector losses.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PublicationReport
{
    pub published_batches:          usize,
    pub published_events:           usize,
    pub rejected_batches:           usize,
    pub rejected_metric_partitions: usize,
    pub rejected_events:            usize,
    /// Unavailable sessions are a subset of rejected batches.

    pub unavailable_sessions: usize,
    /// Events lost before publication, including losses without a known destination.

    pub collector_dropped_events: u64,
    /// Losses without a recorded session/frame destination, including overflow of loss tracking.

    pub unattributed_dropped_events: u64,
}

pub fn publish(batch: CollectorBatch) -> PublicationReport
{
    let mut report = PublicationReport
    {
        collector_dropped_events: batch
            .dropped_events
            .iter()
            .fold(
            batch.unattributed_dropped_events,
            |total, loss| total.saturating_add(loss.count),
        ),
        unattributed_dropped_events: batch.unattributed_dropped_events,
        ..PublicationReport::default()
    };

    for batch in partition_batch(batch)
    {
        let partitions  =batch.metrics.len();
        let event_count = batch.events.len();
        let outcome = match resolve_session(batch.session)
        {
            Some(inbox) => enqueue_batch(&inbox, batch),
            None        => EnqueueOutcome::Closed,
        };
        match outcome
        {
            EnqueueOutcome::Accepted =>
            {
                report.published_batches += 1;
                report.published_events  += event_count;
                continue;
            }
            EnqueueOutcome::Closed => report.unavailable_sessions += 1,
            EnqueueOutcome::Full { unattributed } =>
            {
                report.unattributed_dropped_events =
                    report.unattributed_dropped_events.saturating_add(unattributed);
            }
        }
        report.rejected_metric_partitions +=partitions;
        report.rejected_batches           += 1;
        report.rejected_events            += event_count;
    }

    report
}

/// Flushes and publishes the calling thread's collector when it is available.
pub fn publish_current() -> Option<PublicationReport>
{
    flush_current().map(publish)
}
