use crate::profiling::collector::ScopeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeDescriptor
{
    pub name:     &'static str,
    pub category: &'static str,
    pub module:   &'static str,
    pub file:     &'static str,
    pub line:     u32,
    pub column:   u32,
}

use std::sync::OnceLock;

pub struct ScopeDefinition
{
    descriptor: ScopeDescriptor,
    id:         OnceLock<ScopeId>,
}

impl ScopeDefinition
{
    pub const fn new(descriptor: ScopeDescriptor,) -> Self
    {
        Self
        {
            descriptor,
            id: OnceLock::new(),
        }
    }

    pub const fn descriptor(&self) -> &ScopeDescriptor
    {
        &self.descriptor
    }

    pub fn id(&self) -> Option<ScopeId>
    {
        self.id.get().copied()
    }
}

#[inline]
pub fn resolve_scope(definition: &'static ScopeDefinition,) -> ScopeId
{
    *definition
        .id
        .get_or_init(||
        {
            super::storage::register_scope(&definition.descriptor)
        })
}
