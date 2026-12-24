use super::{
    MetricId,
    storage::{self, MetricStorage, SharedGaugeStorage, SharedMetricStorage},
};
use crate::profiling::{
    FrameId, SessionId,
    collector::with_collector,
    current_context,
    publication::{SessionInbox, resolve_session},
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

#[derive(Default)]
pub(crate) struct Progress
{
    pending: AtomicUsize,
    lost:    AtomicU64,
}
impl Progress
{
    pub(super) fn partial(&self) -> bool
    {
        self.pending.load(Ordering::Acquire) != 0 || self.losses() != 0
    }
    pub(super) fn losses(&self) -> u64
    {
        self.lost.load(Ordering::Acquire)
    }
}
#[derive(Default)]
pub(crate) struct Shared
{
    pub(super) storage: SharedMetricStorage,
    pub(super) total:   Arc<Progress>,
    pub(super) outside: Arc<Progress>,
    frames:             Mutex<HashMap<FrameId, Arc<Progress>>>,
}
pub(crate) fn begin(s: &Shared, id: FrameId)
{
    s
        .frames
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, Arc::default());
}
pub(crate) fn seal(s: &Shared, id: FrameId) -> Option<Arc<Progress>>
{
    s
        .frames
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id)
}

// Follows a dirty partition through flush, publication and consumption.
// Dropping an unpublished partition or refused batch marks both views partial.
struct Ticket
{
    destinations: [Arc<Progress>; 2],
    consumed:     bool,
}
impl Drop for Ticket
{
    fn drop(&mut self)
    {
        for p in &self.destinations
        {
            if !self.consumed
            {
                p.lost.fetch_add(1, Ordering::Release);
            }
            p.pending.fetch_sub(1, Ordering::Release);
        }
    }
}
pub(crate) struct Contribution
{
    pub(crate) session: SessionId,
    pub(crate) frame:   Option<FrameId>,
    pub(crate) data:    MetricStorage,
    ticket:             Option<Ticket>,
    // The local slot keeps progress counters, never a strong session reference.
    resolved: Option<(Weak<SessionInbox>, [Arc<Progress>; 2])>,
}
pub(crate) fn consumed(c: &mut Contribution)
{
    if let Some(mut t) = c.ticket.take()
    {
        t.consumed = true;
    }
}
#[derive(Default)]
pub(crate) struct Local
{
    parts: Vec<Contribution>,
    last:  usize,
    cache: Option<Cache>,
}
struct Cache
{
    session: SessionId,
    inbox:   Weak<SessionInbox>,
    slots:   Vec<Option<Arc<SharedGaugeStorage>>>,
}
const MAX_PARTITIONS: usize = 64;

// The active context is normally unchanged. A linear scan is bounded and only
// needed on context switches. Evicting a dirty slot drops its ticket as a loss.
fn select(local: &mut Local, session: SessionId, frame: Option<FrameId>) -> usize
{
    let matches = |p: &Contribution| p.session == session && p.frame == frame;
    if local.parts.get(local.last).is_some_and(matches)
    {
        return local.last;
    }
    if let Some(i) = local.parts.iter().position(matches)
    {
        return i;
    }
    if let Some(i) = local
        .parts
        .iter()
        .position(|p| p.ticket.is_none() && p.frame.is_some())
    {
        let part = &mut local.parts[i];
        part.resolved = None;
        part.session  = session;
        part.frame    = frame;
        return i;
    }
    let part = Contribution
    {
        session,
        frame,
        data:     Default::default(),
        ticket:   None,
        resolved: None,
    };
    if local.parts.len() < MAX_PARTITIONS
    {
        local.parts.push(part);
        return local.parts.len() - 1;
    }
    let i = local
        .parts
        .iter()
        .position(|p| p.ticket.is_none())
        .unwrap_or((local.last + 1) % MAX_PARTITIONS);
    local.parts[i] = part;
    i
}
fn register(part: &mut Contribution) -> Option<Ticket>
{
    if part.resolved.is_none()
    {
        let inbox  = resolve_session(part.session)?;
        let shared = &inbox.metrics;
        let destination = match part.frame
        {
            Some(id) => shared
                .frames
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&id)
                .cloned()
                .unwrap_or_default(),
            None => shared.outside.clone(),
        };
        part.resolved = Some((Arc::downgrade(&inbox), [shared.total.clone(), destination]));
    }
    let (inbox, destinations) = part.resolved.as_ref()?;
    if inbox.strong_count() == 0
    {
        return None;
    }
    let ticket = Ticket
    {
        destinations: destinations.clone(),
        consumed:     false,
    };
    for progress in &ticket.destinations
    {
        progress.pending.fetch_add(1, Ordering::Relaxed);
    }
    Some(ticket)
}
pub(super) fn record(f: impl FnOnce(&mut MetricStorage) -> bool)
{
    if !cfg!(feature = "profiling-metrics")
    {
        return;
    }
    let Some(c) = current_context().filter(|c| c.config().metrics) else
    {
        return;
    };
    with_collector(|collector|
        {
            let local = &mut collector.metrics;
            local.last = select(local, c.session(), c.frame());
            let part = &mut local.parts[local.last];
            if part.ticket.is_none()
            {
                let Some(ticket) = register(part) else
                {
                    return
                };
                part.ticket = Some(ticket);
            }
            if !f(&mut part.data)
            {
                // Retain already recorded values and mark the failed observation.
                if let Some(ticket) = &part.ticket
                {
                    for p in &ticket.destinations
                    {
                        p.lost.fetch_add(1, Ordering::Release);
                    }
                }
            }
        });
}
pub(crate) fn flush(local: &mut Local) -> Vec<Contribution>
{
    local.parts.iter_mut().filter_map(extract).collect()
}
fn extract(p: &mut Contribution) -> Option<Contribution>
{
    Some(Contribution
        {
            resolved: None,
            ticket:   Some(p.ticket.take()?),
            session:  p.session,
            frame:    p.frame,
            data:     storage::extract(&mut p.data),
        })
}

/// GPU completion may run on another thread, long after frame capture.
/// Publish only the affected partition, leaving unrelated CPU scopes untouched.
#[cfg(all(feature = "profiling-gpu", feature = "profiling-metrics"))]
pub(crate) fn gpu_loss(context: crate::profiling::ProfilingContext, lost: u64, failed: bool)
{
    use super::{builtin, counter, operation};
    use crate::profiling::{CollectorBatch, publish, with_context};
    if !context.config().metrics
        || (lost == 0
        && !failed)
    {
        return;
    }
    with_context(context, ||
        {
            builtin::record(|b|
                {
                    counter::increment(b.timestamps_lost, operation(lost));
                    counter::increment(b.readback_failures, operation(u64::from(failed)));
                })
        });
    if let Some(Some(batch)) = with_collector(|collector|
        {
            let p = collector
                .metrics
                .parts
                .iter_mut()
                .find(|p| p.session == context.session() && p.frame == context.frame())?;
            Some(CollectorBatch
                {
                    metrics:                     vec![extract(p)?],
                    collector:                   collector.id,
                    events:                      vec![],
                    dropped_events:              vec![],
                    unattributed_dropped_events: 0,
                })
        })
    {
        publish(batch);
    }
}
pub(super) fn gauge(id: MetricId, f: impl FnOnce(&SharedGaugeStorage))
{
    if !cfg!(feature = "profiling-metrics")
    {
        return;
    }
    let Some(c) = current_context().filter(|c| c.config().metrics) else
    {
        return;
    };
    with_collector(|collector|
        {
            let cache = &mut collector.metrics.cache;
            if cache
                .as_ref()
                .is_none_or(|v| v.session != c.session() || v.inbox.strong_count() == 0)
            {
                *cache = resolve_session(c.session())
                    .map(|s| Cache
                    {
                        session: c.session(),
                        inbox:   Arc::downgrade(&s),
                        slots:   Vec::new(),
                    });
            }
            let Some(cache) = cache else
            {
                return
            };
            let i = id.value() as usize;
            if i >= cache.slots.len()
            {
                cache.slots.resize_with(i + 1, || None)
            }
            if cache.slots[i].is_none()
            {
                let Some(inbox) = cache.inbox.upgrade() else
                {
                    return;
                };
                match storage::ensure_gauge(&inbox.metrics.storage, id)
                {
                    Ok(g) => cache.slots[i] = Some(g),
                    Err(_) =>
                    {
                        inbox.metrics.total.lost.fetch_add(1, Ordering::Release);
                        return;
                    }
                }
            }
            if let Some(g) = &cache.slots[i]
            {
                f(g)
            }
        });
}
