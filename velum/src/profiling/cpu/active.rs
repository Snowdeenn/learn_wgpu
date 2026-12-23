use crate::profiling::context::ProfilingContext;
use crate::profiling::clock::Timestamp;
use crate::profiling::collector::{ScopeId, ScopeInstanceId};

#[derive(Debug, Clone, Copy)]
pub(crate) struct ActiveScope
{
    pub scope:    ScopeId,
    pub instance: ScopeInstanceId,
    pub parent:   Option<ScopeInstanceId>,
    pub context:  ProfilingContext,
    pub start:    Timestamp,
}