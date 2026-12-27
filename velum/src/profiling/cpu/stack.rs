use crate::profiling::collector::{
    CpuScopeEvent, EventKind, ProfileEvent,
    self, ScopeId, scope_instance_id,
    ThreadCollector, ScopeInstanceId
};
use crate::profiling::context::ProfilingContext;
use crate::profiling::clock;
use super::ActiveScope;

fn next_instance(collector: &mut ThreadCollector) -> ScopeInstanceId
{
    let id = collector.next_instance;

    collector.next_instance = id.checked_add(1).expect("Scope instance identifier exhausted");

    scope_instance_id(id)
}
fn find_parent(collector: &ThreadCollector, context: ProfilingContext,) -> Option<ScopeInstanceId>
{
    collector
        .active_scopes
        .iter()
        .rev()
        .find(|scope|
        {
            scope.context.session()
            == context.session()
            && scope.context.frame()
            == context.frame()
        })
        .map(|scope| scope.instance)
}
pub(crate) fn begin_scope(
    collector: &mut ThreadCollector,
    context: ProfilingContext,
    scope: ScopeId,
) -> ScopeInstanceId
{
    let instance = next_instance(collector);
    let parent   = find_parent(collector, context);

    let active = ActiveScope
    {
        scope,
        instance,
        parent,
        context,
        start: clock::now(),
    };

    collector.active_scopes.push(active);

    instance
}
fn remove_scope(collector: &mut ThreadCollector, instance: ScopeInstanceId,) -> Option<ActiveScope>
{
    let stack = &mut collector.active_scopes;

    if stack
        .last()
        .is_some_and(|scope|
        {
            scope.instance == instance
        })
    {
        return stack.pop();
    }

    let index = stack
        .iter()
        .rposition(|scope| scope.instance == instance)?;

    Some(stack.remove(index))
}
pub(crate) fn end_scope(collector: &mut ThreadCollector, instance: ScopeInstanceId, end: clock::Timestamp,) -> bool
{
    let Some(active) = remove_scope(collector, instance) else
    {
        return false;
    };

    collector::record_event(
        collector,
        ProfileEvent
        {
            context: active.context,
            kind: EventKind::CpuScope(CpuScopeEvent
                {
                    scope:    active.scope,
                    instance: active.instance,
                    parent:   active.parent,
                    start:    active.start,
                    end,
                }),
        },
    )
}
