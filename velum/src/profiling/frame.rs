use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use super::clock::Timestamp;
use super::collector::{CollectorId, CpuScopeEvent, ScopeId, ScopeInstanceId};
use super::identity::{FrameId, SessionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionStatus
{
    Disabled,
    Pending,
    Complete,
    Partial,
}

#[derive(Debug)]
pub struct CollectedCpuEvent
{
    pub collector: CollectorId,
    pub event:     CpuScopeEvent,
}

#[derive(Debug)]
pub struct CpuScopeProfile
{
    pub collector: CollectorId,
    pub scope:     ScopeId,
    pub instance:  ScopeInstanceId,
    /// Parent instance in the same collector, including a parent whose event is missing.

    pub parent:         Option<ScopeInstanceId>,
    pub parent_missing: bool,
    pub children:       Vec<ScopeInstanceId>,
    pub start:          Timestamp,
    pub end:            Timestamp,
    pub inclusive:      Duration,
    pub exclusive:      Duration,
}

#[derive(Debug)]
pub struct CpuThreadProfile
{
    pub collector:       CollectorId,
    pub scopes:          Vec<CpuScopeProfile>,
    pub missing_parents: usize,
}

#[derive(Debug)]
pub struct CpuFrameProfile
{
    pub status:         CollectionStatus,
    pub threads:        Vec<CpuThreadProfile>,
    pub dropped_events: u64,
}

#[derive(Debug)]
pub struct FrameProfile
{
    pub metrics: Option<super::metrics::MetricSnapshot>,
    pub session: SessionId,
    pub frame:   FrameId,
    pub outcome: crate::backend::report::FrameOutcome,
    /// Context activity captured at logical close, independent of GPU completion.

    pub uploads: super::UploadStatistics,
    pub cpu:     CpuFrameProfile,
    #[cfg(feature = "profiling-gpu")]
    pub gpu:     super::gpu::GpuFrameProfile,
}

pub(super) fn aggregate_cpu(
    events: Vec<CollectedCpuEvent>,
    dropped_events: u64,
    mut status: CollectionStatus,
) -> CpuFrameProfile
{
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for CollectedCpuEvent { collector, event } in events
    {
        groups.entry(collector).or_default().push(event);
    }

    let mut threads = Vec::with_capacity(groups.len());
    for (collector, events) in groups
    {
        let thread = aggregate_thread(collector, events);
        if thread.missing_parents > 0
            || thread.scopes.iter().any(|scope| scope.end < scope.start)
        {
            status = CollectionStatus::Partial;
        }
        threads.push(thread);
    }

    CpuFrameProfile
    {
        status,
        threads,
        dropped_events
    }
}

fn aggregate_thread(collector: CollectorId, mut events: Vec<CpuScopeEvent>) -> CpuThreadProfile
{
    events.sort_unstable_by_key(|event| (event.start, event.instance));
    let indices: HashMap<_, _> = events
        .iter()
        .enumerate()
        .map(|(index, event)| (event.instance, index))
        .collect();
    let mut children        = vec![Vec::new(); events.len()];
    let mut missing_parents = 0;
    let mut scopes = events
        .iter()
        .enumerate()
        .map(|(index, event)|
        {
            let mut parent_missing = false;
            if let Some(parent) = event.parent
            {
                if let Some(&parent_index) = indices.get(&parent).filter(|&&parent_index| parent_index != index)
                {
                    children[parent_index].push(index);
                }
                else
                {
                    parent_missing   = true;
                    missing_parents += 1;
                }
            }
            CpuScopeProfile
            {
                collector,
                scope:    event.scope,
                instance: event.instance,
                parent:   event.parent,
                parent_missing,
                children:  Vec::new(),
                start:     event.start,
                end:       event.end,
                inclusive: Duration::from_nanos(event.end.as_nanos().saturating_sub(event.start.as_nanos())),
                exclusive: Duration::ZERO,
            }
        })
        .collect::<Vec<_>>();

    for (scope, children) in scopes.iter_mut().zip(children)
    {
        scope.exclusive = scope.inclusive - covered_duration(scope, &children, &events);
        scope.children  = children.into_iter().map(|index| events[index].instance).collect();
    }

    CpuThreadProfile
    {
        collector,
        scopes,
        missing_parents
    }
}

fn covered_duration(scope: &CpuScopeProfile, children: &[usize], events: &[CpuScopeEvent]) -> Duration
{
    // Children are visited in start order, which clamping to the parent's start preserves.
    let mut covered       = 0;
    let mut covered_until = scope.start;
    for &index in children
    {
        let child = &events[index];
        let start = child.start.max(covered_until);
        let end   = child.end.min(scope.end);
        if end > start
        {
            covered      += end.as_nanos() - start.as_nanos();
            covered_until = end;
        }
    }
    Duration::from_nanos(covered)
}
