use std::collections::HashMap;

use super::identity::{CollectorId, next_collector_id};
use super::event::ProfileEvent;
use crate::profiling::cpu::ActiveScope;
use super::batch::DroppedEvents;
use crate::profiling::identity::{FrameId, SessionId};

const MAX_LOSS_ENTRIES: usize = 1024;

pub const COLLECTOR_MEMORY_BUDGET: usize = 1024 * 1024;
pub const MAX_EVENTS:              usize = COLLECTOR_MEMORY_BUDGET / std::mem::size_of::<ProfileEvent>();

pub struct ThreadCollector
{
    pub(crate) metrics:                     crate::profiling::metrics::local::Local,
    pub(crate) id:                          CollectorId,
    pub(crate) events:                      Vec<ProfileEvent>,
    pub(crate) active_scopes:               Vec<ActiveScope>,
    pub(crate) next_instance:               u64,
    pub(crate) dropped_events:              Vec<DroppedEvents>,
    pub(super) loss_indices:                HashMap<(SessionId, Option<FrameId>), usize>,
    pub(crate) unattributed_dropped_events: u64,
    pub(crate) max_events:                  usize,
}

pub(crate) fn create_collector(capacity: usize, max_events: usize) -> ThreadCollector
{
    ThreadCollector
    {
        metrics:                     Default::default(),
        id:                          next_collector_id(),
        events:                      Vec::with_capacity(capacity.min(max_events)),
        active_scopes:               Vec::with_capacity(32),
        next_instance:               1,
        dropped_events:              Vec::new(),
        loss_indices:                HashMap::new(),
        unattributed_dropped_events: 0,
        max_events,
    }
}
#[inline]
pub(crate) fn record_event(collector: &mut ThreadCollector, event: ProfileEvent) -> bool
{
    if collector.events.len() >= collector.max_events
    {
        let context = event.context;
        let key     = (context.session(), context.frame());
        if let Some(&index) = collector.loss_indices.get(&key)
        {
            let loss = &mut collector.dropped_events[index];
            loss.count = loss.count.saturating_add(1);
        }
        else if collector.dropped_events.len() < MAX_LOSS_ENTRIES
        {
            collector.loss_indices.insert(key, collector.dropped_events.len());
            collector
                .dropped_events
                .push(DroppedEvents
                {
                    context,
                    count: 1
                });
        }
        else
        {
            collector.unattributed_dropped_events =
                collector.unattributed_dropped_events.saturating_add(1);
        }

        return false;
    }

    collector.events.push(event);

    true
}
