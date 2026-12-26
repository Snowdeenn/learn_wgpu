use super::identity::{SessionId, FrameId};
use super::config::ProfilingConfig;
use super::session::ProfilingSession;
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;

thread_local! {
    static CURRENT_CONTEXT: Cell<Option<ProfilingContext>> =
        const { Cell::new(None) };
}

#[inline]
pub fn current_context() -> Option<ProfilingContext>
{
    CURRENT_CONTEXT
        .try_with(Cell::get)
        .ok()
        .flatten()
}
#[inline]
pub fn has_context() -> bool
{
    current_context().is_some()
}
#[inline]
pub fn enter_context(context: ProfilingContext,) -> ContextGuard
{
    enter_optional_context(Some(context))
}
#[inline]
pub fn enter_optional_context(context: Option<ProfilingContext>,) -> ContextGuard
{
    let previous = CURRENT_CONTEXT.with(|current|
        {
            current.replace(context)
        });

    ContextGuard
    {
        previous,
        _thread_bound: PhantomData,
    }
}
#[inline]
pub fn with_context<R>(context: ProfilingContext, f: impl FnOnce() -> R,) -> R
{
    let _guard = enter_context(context);
    f()
}
#[inline]
pub fn with_optional_context<R>(context: Option<ProfilingContext>, f: impl FnOnce() -> R,) -> R
{
    let _guard = enter_optional_context(context);
    f()
}
#[inline]
fn restore_context(previous: Option<ProfilingContext>,)
{
    let _ = CURRENT_CONTEXT.try_with(|current|
        {
            current.set(previous);
        }
    );
}

#[must_use = "The context is restored when the guard is dropped"]
pub struct ContextGuard
{
    previous:      Option<ProfilingContext>,
    _thread_bound: PhantomData<Rc<()>>,
}

impl Drop for ContextGuard
{
    fn drop(&mut self)
    {
        restore_context(self.previous);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ProfilingContext
{
    #[cfg(feature="profiling-metrics")]
    owner:   Option<usize>,
    session: SessionId,
    frame:   Option<FrameId>,
    config:  ProfilingConfig,
}

impl ProfilingContext
{
    pub const fn config(&self) -> ProfilingConfig
    {
        self.config
    }
    pub const fn session(&self) -> SessionId
    {
        self.session
    }
    pub const fn frame(&self) -> Option<FrameId>
    {
        self.frame
    }
}

pub fn session_context(session: &ProfilingSession) -> ProfilingContext
{
    ProfilingContext
    {
        #[cfg(feature="profiling-metrics")]
        owner: session.metrics.owner.as_ref().map(|w|w.as_ptr() as usize),
        session: session.id(),
        frame:   None,
        config:  *session.config()
    }
}
pub(crate) fn frame_context(session: &ProfilingSession) -> ProfilingContext
{
    ProfilingContext
    {
        #[cfg(feature="profiling-metrics")]
        owner: session.metrics.owner.as_ref().map(|w|w.as_ptr() as usize),
        session: session.id(),
        frame:   Some(super::identity::next_frame_id()),
        config:  *session.config()
    }
}
/// A bound GPU session cannot receive native writes from another Context.
/// Pointer identity is only compared, never dereferenced. Standalone sessions accept any owner.
#[cfg(feature="profiling-metrics")]
pub(crate) fn mask_foreign(owner: &crate::backend::context::Context)->Option<ContextGuard>
{
    let mut active=current_context()?;
    if active.config.metrics
        && active.owner.is_some_and(|id|id!=std::sync::Arc::as_ptr(&owner.inner) as usize)
    {
        active.config.metrics=false;
        return Some(enter_context(active))
    }
    None
}
