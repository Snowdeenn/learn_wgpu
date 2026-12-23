use crate::profiling::clock::Timestamp;
use crate::profiling::context::{ProfilingContext, current_context};
use super::identity::{ScopeId, ScopeInstanceId};

#[derive(Debug)]
pub struct CpuScopeEvent
{
    pub scope:    ScopeId,
    pub instance: ScopeInstanceId,
    pub parent:   Option<ScopeInstanceId>,
    pub start:    Timestamp,
    pub end:      Timestamp,
}

pub enum EventKind
{
    CpuScope(CpuScopeEvent),
}

pub struct ProfileEvent
{
    pub context: ProfilingContext,
    pub kind:    EventKind,
}

#[inline]
pub(crate) fn record(kind: EventKind) -> bool
{
    let Some(context) = current_context() else
    {
        return false;
    };

    record_in(context, kind)
}
#[inline]
pub(crate) fn record_in(context: ProfilingContext, kind: EventKind,) -> bool
{
    super::local::with_collector(|collector|
        {
            super::storage::record_event(
                collector,
                ProfileEvent
                {
                    context,
                    kind,
                },
            )
        })
        .unwrap_or(false)
}
