use std::collections::VecDeque;
use std::fmt;
use crate::backend::context::Context;
use crate::profiling::{FrameProfile, ProfilingContext, ProfilingSession, session_context, with_optional_context};

pub(crate) struct ContextProfiling
{
    pub(crate) session:          Option<ProfilingSession>,
    pub(crate) completed:        VecDeque<FrameProfile>,
    pub(crate) max_completed:    usize,
    pub(crate) dropped_profiles: u64,
}

impl fmt::Debug for ContextProfiling
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        formatter
            .debug_struct("ContextProfiling")
            .field("session", &self.session.as_ref().map(ProfilingSession::id))
            .field("completed", &self.completed.len())
            .field("max_completed", &self.max_completed)
            .field("dropped_profiles", &self.dropped_profiles)
            .finish()
    }
}

pub(crate) fn create_context_profiling(max_completed: usize) -> ContextProfiling
{
    ContextProfiling
    {
        session:   None,
        completed: VecDeque::new(),
        max_completed,
        dropped_profiles: 0,
    }
}
pub(crate) fn push_completed(profiling: &mut ContextProfiling, profile: FrameProfile)
{
    if profiling.max_completed == 0
    {
        profiling.dropped_profiles = profiling.dropped_profiles.saturating_add(1);

        return;
    }

    if profiling.completed.len() >= profiling.max_completed
    {
        profiling.completed.pop_front();

        profiling.dropped_profiles = profiling.dropped_profiles.saturating_add(1);
    }

    profiling.completed.push_back(profile);
}
pub(crate) fn drain_completed(profiling: &mut ContextProfiling) -> Vec<FrameProfile>
{
    profiling.completed.drain(..).collect()
}
pub(crate) fn get_session_context(context: &Context) -> Option<ProfilingContext>
{
    let state = context.profiling.lock().ok()?;

    state.session.as_ref().map(session_context)
}
pub fn with_session<R>(context: &Context, f: impl FnOnce() -> R) -> R
{
    let profiling_context = get_session_context(context);

    with_optional_context(profiling_context, f)
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn with_session_releases_the_mutex_before_calling_user_code()
    {
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let context         = Context::from_device(device, queue);
        crate::profiling::enable(&context).unwrap();

        with_session(&context, ||
            {
                assert!(context.profiling.try_lock().is_ok());
                assert!(crate::profiling::current_context().unwrap().frame().is_none());
            });
        assert!(crate::profiling::current_context().is_none());
    }
}
