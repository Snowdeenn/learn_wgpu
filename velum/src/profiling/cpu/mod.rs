mod active;
mod stack;
mod scope;

pub(crate) use active::ActiveScope;

#[cfg(all(test, feature = "profiling-cpu", panic = "unwind"))]
pub(super) use scope::measure;
#[cfg(all(test, feature = "profiling-cpu"))]
pub(super) use scope::end;
#[cfg(feature = "profiling-cpu")]
pub use scope::{CpuScope, scope};
