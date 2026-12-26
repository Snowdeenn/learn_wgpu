pub mod gpu;
mod identity;
mod context;
mod session;
mod config;
mod collector;
mod clock;
mod publication;
mod frame;
pub mod metrics;
pub mod statistics;
#[cfg(feature = "profiling")]
mod integration;
#[doc(hidden)]
pub mod registry;
mod macros;
#[cfg(feature = "profiling-cpu")]
#[doc(hidden)]
pub mod cpu;
#[cfg(not(feature = "profiling-cpu"))]
mod cpu;

pub use crate::{profile_scope, scope_definition};
pub use clock::Timestamp;
pub use collector::{
    CollectorBatch, CollectorId, CpuScopeEvent, DroppedEvents, EventKind, ProfileEvent, ScopeId,
    ScopeInstanceId, flush_current,
};
pub use config::ProfilingConfig;
pub use context::{
    ContextGuard, ProfilingContext, current_context, enter_context, enter_optional_context,
    session_context, with_context, with_optional_context,
};
pub use frame::{CollectedCpuEvent, CollectionStatus, CpuFrameProfile, CpuScopeProfile, CpuThreadProfile, FrameProfile};
pub use identity::{FrameId, SessionId};
#[cfg(feature = "profiling")]
pub use identity::EncoderId;
#[cfg(feature = "profiling")]
pub use integration::{
    FrameProfilingError, ProfilingConfigError, collect_profiled, complete_profiled_frame_cpu,
    configuration, configure, disable, dropped_profile_count, enable, enter_encoder_context,
    pending_profiled_frames, pop_completed_frame, take_completed_frames, take_completed_profiles,
    take_session_events, with_frame, with_offscreen_frame, with_session,
};
#[cfg(feature = "profiling")]
pub(crate) use integration::{
    ContextProfiling, EncoderProfiling, FrameProfiling, begin_profiled_frame,
    create_context_profiling, create_encoder_profiling, create_standalone_encoder_profiling,
    end_profiled_frame,
};
pub use publication::{PublicationReport, publish, publish_current};
pub use registry::scope_descriptor;
pub use statistics::{FrameStatistics, RenderStatistics, UploadStatistics};
pub use session::{
    CollectionReport, FrameError, ProfilingSession, begin_frame, collect, complete_cpu_collection,
    cpu_collection_status, create_session, end_frame, finalize_frame, take_outside_events,
};

#[cfg(all(test, feature = "profiling-cpu"))]
mod tests;
#[cfg(all(test, feature = "profiling-cpu"))]
mod pipeline_tests;
#[cfg(feature="profiling-metrics")]
pub(crate) use context::mask_foreign;
