use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CollectorId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScopeId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeInstanceId(u64);

static NEXT_COLLECTOR: AtomicU64 = AtomicU64::new(1);
static NEXT_SCOPE:     AtomicU64 = AtomicU64::new(1);

#[inline]
pub fn next_collector_id() -> CollectorId
{
    CollectorId(NEXT_COLLECTOR.fetch_add(1, Ordering::Relaxed))
}
#[inline]
pub fn next_scope_id() -> ScopeId
{
    ScopeId(NEXT_SCOPE.fetch_add(1, Ordering::Relaxed))
}
pub(crate) const fn scope_instance_id(value: u64,) -> ScopeInstanceId
{
    ScopeInstanceId(value)
}
