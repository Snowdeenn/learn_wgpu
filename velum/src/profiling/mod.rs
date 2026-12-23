mod identity;
mod context;
mod session;
mod config;
mod collector;
mod clock;
mod publication;
mod frame;
pub mod statistics;
#[doc(hidden)]
pub mod registry;
mod macros;
#[cfg(feature = "profiling-cpu")]
#[doc(hidden)]
pub mod cpu;
#[cfg(not(feature = "profiling-cpu"))]
mod cpu;

pub use clock::Timestamp;
pub use collector::{
    CollectorBatch, CollectorId, CpuScopeEvent, DroppedEvents, EventKind, ProfileEvent, ScopeId,
    ScopeInstanceId, flush_current,
};
pub use config::ProfilingConfig;
pub use context::{ContextGuard, ProfilingContext, current_context, enter_context, session_context, with_context};
pub use frame::{CollectedCpuEvent, CollectionStatus, CpuFrameProfile, CpuScopeProfile, CpuThreadProfile, FrameProfile};
pub use identity::{FrameId, SessionId};
pub use publication::{PublicationReport, publish, publish_current};
pub use statistics::{FrameStatistics, RenderStatistics, UploadStatistics};
pub use session::{
    CollectionReport, FrameError, ProfilingSession, begin_frame, collect, complete_cpu_collection,
    cpu_collection_status, create_session, end_frame, finalize_frame, take_outside_events,
};

#[cfg(all(test, feature = "profiling-cpu"))]
mod tests;
#[cfg(all(test, feature = "profiling-cpu"))]
mod pipeline_tests;
