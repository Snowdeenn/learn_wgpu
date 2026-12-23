use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};
use crate::profiling::collector::{ScopeId, next_scope_id};
use super::scope::ScopeDescriptor;

pub(crate) struct ScopeRegistry
{
    pub(crate) descriptors: HashMap<ScopeId, &'static ScopeDescriptor>,
}

static SCOPES: OnceLock<RwLock<ScopeRegistry>> = OnceLock::new();

fn registry() -> &'static RwLock<ScopeRegistry>
{
    SCOPES.get_or_init(||
        {
            RwLock::new(ScopeRegistry
                {
                    descriptors: HashMap::new(),
                })
        })
}
pub(crate) fn register_scope(descriptor: &'static ScopeDescriptor) -> ScopeId
{
    let id = next_scope_id();

    let mut registry = registry().write().unwrap_or_else(|error| error.into_inner());

    registry.descriptors.insert(id, descriptor);

    id
}
pub fn scope_descriptor(id: ScopeId) -> Option<&'static ScopeDescriptor>
{
    let registry = registry().read().unwrap_or_else(|error| error.into_inner());

    registry.descriptors.get(&id).copied()
}
pub fn scope_descriptors() -> Vec<(ScopeId, &'static ScopeDescriptor)>
{
    let registry = registry().read().unwrap_or_else(|error| error.into_inner());

    registry
        .descriptors
        .iter()
        .map(|(&id, &descriptor)| (id, descriptor))
        .collect()
}
