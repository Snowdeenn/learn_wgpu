use super::frame::FrameProfilingError;
use crate::backend::context::Context;
use crate::backend::encoder::CommandEncoder;
use crate::profiling::context::enter_optional_context;
use crate::profiling::{ContextGuard, EncoderId, ProfilingContext, identity::next_encoder_id, session_context};

#[derive(Debug)]
pub(crate) struct EncoderProfiling
{
    #[cfg(feature = "profiling-gpu")]
    pub(crate) gpu: Option<crate::profiling::gpu::GpuRecording>,
    id:             EncoderId,
    context:        ProfilingContext,
}

impl EncoderProfiling
{
    pub(crate) const fn id(&self) -> EncoderId
    {
        self.id
    }

    pub(crate) const fn context(&self) -> ProfilingContext
    {
        self.context
    }
}

pub(crate) fn create_encoder_profiling(context: ProfilingContext) -> EncoderProfiling
{
    EncoderProfiling
    {
        #[cfg(feature = "profiling-gpu")]
        gpu: None,
        id: next_encoder_id(),
        context,
    }
}
pub(crate) fn create_standalone_encoder_profiling(
    context: &Context,
) -> Result<Option<EncoderProfiling>, FrameProfilingError>
{
    let state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;

    let Some(session) = state.session.as_ref() else
    {
        return Ok(None);
    };

    let context = session_context(session);

    Ok(Some(create_encoder_profiling(context)))
}
#[inline]
pub fn enter_encoder_context(encoder: &CommandEncoder) -> ContextGuard
{
    enter_optional_context(encoder.profiling_context())
}
