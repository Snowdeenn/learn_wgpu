use super::context::ContextProfiling;
use crate::profiling::ProfilingConfig;
use crate::backend::context::Context;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilingConfigError
{
    Busy,
    InvalidGpuConfig,
    StatePoisoned,
}

pub(crate) fn apply_configuration(
    state: &mut ContextProfiling,
    config: ProfilingConfig,
) -> Result<(), ProfilingConfigError>
{
    if !crate::profiling::gpu::valid_config(config.gpu)
    {
        return Err(ProfilingConfigError::InvalidGpuConfig);
    }
    let current = state
        .session
        .as_ref()
        .map(|session| *session.config())
        .unwrap_or(ProfilingConfig::DISABLED);

    if current == config
    {
        return Ok(());
    }

    if state.session.as_ref().is_some_and(|session| session.has_pending_frames())
    {
        return Err(ProfilingConfigError::Busy);
    }

    state.session = if config.is_disabled()
    {
        None
    }
    else
    {
        Some(crate::profiling::create_session(config))
    };

    Ok(())
}
pub fn configure(context: &Context, config: ProfilingConfig,) -> Result<(), ProfilingConfigError>
{
    let mut state = context
        .profiling
        .lock()
        .map_err(|_| ProfilingConfigError::StatePoisoned)?;

    apply_configuration(&mut state, config)?;
    #[cfg(feature="profiling-metrics")]
    if let Some(session)=state.session.as_mut().filter(|s|s.config().metrics)
    {
        session.metrics.owner=Some(std::sync::Arc::downgrade(&context.inner));
    }
    #[cfg(feature = "profiling-gpu")]
    crate::profiling::gpu::resize_pool(context, config.gpu.max_query_blocks);
    Ok(())
}
pub fn enable(context: &Context,) -> Result<(), ProfilingConfigError>
{
    configure(context, ProfilingConfig::FULL)
}

pub fn disable(context: &Context,) -> Result<(), ProfilingConfigError>
{
    configure(context, ProfilingConfig::DISABLED)
}
pub fn configuration(context: &Context,) -> Result<Option<ProfilingConfig>, ProfilingConfigError>
{
    let state = context
        .profiling
        .lock()
        .map_err(|_| ProfilingConfigError::StatePoisoned)?;

    Ok(state
        .session
        .as_ref()
        .map(|session| *session.config()))
}
