use super::identity::CollectorId;
use super::event::ProfileEvent;
use super::storage::ThreadCollector;
use std::collections::HashMap;
use crate::profiling::context::ProfilingContext;
use crate::profiling::identity::SessionId;

/// Measurements drained from one collector, potentially spanning several sessions.
pub struct CollectorBatch
{
    pub(crate) metrics:                     Vec<crate::profiling::metrics::local::Contribution>,
    pub(crate) collector:                   CollectorId,
    pub(crate) events:                      Vec<ProfileEvent>,
    pub(crate) dropped_events:              Vec<DroppedEvents>,
    pub(crate) unattributed_dropped_events: u64,
}

impl CollectorBatch
{
    pub fn collector(&self) -> CollectorId
    {
        self.collector
    }

    pub fn events(&self) -> &[ProfileEvent]
    {
        &self.events
    }

    pub fn dropped_events(&self) -> &[DroppedEvents]
    {
        &self.dropped_events
    }

    /// Losses for which the collector could not keep a context.

    pub fn unattributed_dropped_events(&self) -> u64
    {
        self.unattributed_dropped_events
    }
}

pub(crate) struct SessionBatch
{
    pub(crate) session:        SessionId,
    pub(crate) metrics:        Vec<crate::profiling::metrics::local::Contribution>,
    pub(crate) collector:      CollectorId,
    pub(crate) events:         Vec<ProfileEvent>,
    pub(crate) dropped_events: Vec<DroppedEvents>,
}

#[derive(Debug, Clone, Copy)]
pub struct DroppedEvents
{
    pub context: ProfilingContext,
    pub count:   u64,
}

pub(crate) fn take_batch(collector: &mut ThreadCollector) -> CollectorBatch
{
    collector.loss_indices.clear();
    CollectorBatch
    {
        metrics:                     crate::profiling::metrics::local::flush(&mut collector.metrics),
        collector:                   collector.id,
        events:                      std::mem::take(&mut collector.events),
        dropped_events:              std::mem::take(&mut collector.dropped_events),
        unattributed_dropped_events: std::mem::take(&mut collector.unattributed_dropped_events),
    }
}
pub fn flush_current() -> Option<CollectorBatch>
{
    super::local::with_collector(take_batch)
}
fn session_partition(
    partitions: &mut HashMap<SessionId, SessionBatch>,
    session: SessionId,
    collector: CollectorId,
) -> &mut SessionBatch
{
    partitions
        .entry(session)
        .or_insert_with(|| SessionBatch
        {
            metrics:Vec::new(),
            session,
            collector,
            events:         Vec::new(),
            dropped_events: Vec::new(),
        })
}
pub(crate) fn partition_batch(batch: CollectorBatch) -> Vec<SessionBatch>
{
    let mut partitions = HashMap::new();

    for part in batch.metrics
    {
        session_partition(&mut partitions,part.session,batch.collector).metrics.push(part);
    }
    for event in batch.events
    {
        session_partition(&mut partitions, event.context.session(), batch.collector)
            .events
            .push(event);
    }

    for dropped in batch.dropped_events
    {
        session_partition(&mut partitions, dropped.context.session(), batch.collector)
            .dropped_events
            .push(dropped);
    }

    partitions.into_values().collect()
}
