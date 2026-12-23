mod context;
mod configuration;
mod frame;
mod encoder;
mod completion;

pub use completion::{collect_profiled, complete_profiled_frame_cpu, pending_profiled_frames, take_completed_profiles};
pub(crate) use completion::end_profiled_frame;
pub use configuration::{ProfilingConfigError, configuration, configure, disable, enable};
pub use context::with_session;
pub(crate) use context::{ContextProfiling, create_context_profiling};
pub use encoder::enter_encoder_context;
pub(crate) use encoder::{EncoderProfiling, create_encoder_profiling, create_standalone_encoder_profiling};
pub use frame::{FrameProfilingError, with_frame, with_offscreen_frame};
pub(crate) use frame::{FrameProfiling, begin_profiled_frame};
