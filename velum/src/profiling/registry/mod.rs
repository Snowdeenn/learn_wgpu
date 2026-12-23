mod scope;
mod storage;

pub use scope::{resolve_scope, ScopeDefinition, ScopeDescriptor};

#[cfg(all(test, feature = "profiling-cpu"))]
pub(super) use storage::scope_descriptor;
