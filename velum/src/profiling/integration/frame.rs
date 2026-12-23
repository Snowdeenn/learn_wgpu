use crate::backend::context::Context;
use crate::backend::renderer::{Frame, OffscreenFrame};
use crate::profiling::{FrameError, FrameId, ProfilingContext, SessionId, begin_frame};
use crate::profiling::with_optional_context;

#[derive(Debug)]
pub(crate) struct FrameProfiling
{
    context: ProfilingContext,
}

impl FrameProfiling
{
    pub(crate) const fn context(&self) -> ProfilingContext
    {
        self.context
    }

    pub(crate) const fn session_id(&self) -> SessionId
    {
        self.context.session()
    }

    pub(crate) const fn frame_id(&self) -> Option<FrameId>
    {
        self.context.frame()
    }
}

pub(crate) fn begin_profiled_frame(context: &Context,) -> Result<Option<FrameProfiling>, FrameProfilingError>
{
    #[cfg(feature = "profiling-gpu")]
    crate::profiling::gpu::poll(context);
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| FrameProfilingError::StatePoisoned)?;

    let Some(session) = state.session.as_mut() else
    {
        return Ok(None);
    };

    let frame_context = begin_frame(session).map_err(FrameProfilingError::Frame)?;

    #[cfg(feature = "profiling-gpu")]
    crate::profiling::session::start_gpu(session, frame_context.frame().unwrap(), context.gpu.enabled);
    Ok(Some(FrameProfiling
            {
                context: frame_context
            }))
}
#[inline]
pub fn with_frame<R>(frame: &mut Frame<'_>, f: impl FnOnce(&mut Frame<'_>) -> R,) -> R
{
    with_optional_context(frame.profiling_context(), || f(frame))
}
#[inline]
pub fn with_offscreen_frame<R>(frame: &mut OffscreenFrame, f: impl FnOnce(&mut OffscreenFrame) -> R,) -> R
{
    with_optional_context(frame.profiling_context(), || f(frame))
}

#[derive(Debug)]
pub enum FrameProfilingError
{
    StatePoisoned,
    SessionUnavailable,
    SessionMismatch,
    MissingFrameId,
    Frame(FrameError),
}

impl From<FrameError> for FrameProfilingError
{
    fn from(error: FrameError) -> Self
    {
        Self::Frame(error)
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn begin_reports_disabled_active_and_saturated_profiling()
    {
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let context         = Context::from_device(device, queue);
        assert!(begin_profiled_frame(&context).unwrap().is_none());

        crate::profiling::enable(&context).unwrap();
        let frame = begin_profiled_frame(&context).unwrap().unwrap();
        assert!(frame.frame_id().is_some());

        for _ in 0..128
        {
            match begin_profiled_frame(&context)
            {
                Ok(Some(_)) =>
                {
                }
                Err(FrameProfilingError::Frame(FrameError::TooManyPendingFrames)) => return,
                result => panic!("unexpected profiling result: {result:?}"),
            }
        }
        panic!("pending frame limit was not enforced");
    }
}
