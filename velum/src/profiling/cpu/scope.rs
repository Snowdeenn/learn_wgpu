use std::marker::PhantomData;
use std::rc::Rc;

use crate::profiling::collector::ScopeInstanceId;
use crate::profiling::registry::{resolve_scope, ScopeDefinition};
use crate::profiling::collector::with_collector;
use crate::profiling::context::current_context;
use super::stack::{begin_scope, end_scope};
use crate::profiling::clock;

#[must_use = "The scope ends when the guard is dropped"]
pub struct CpuScope
{
    instance:      Option<ScopeInstanceId>,
    _thread_bound: PhantomData<Rc<()>>,
}

impl CpuScope
{
    pub const fn disabled() -> Self
    {
        Self
        {
            instance:      None,
            _thread_bound: PhantomData,
        }
    }

    pub const fn is_active(&self) -> bool
    {
        self.instance.is_some()
    }
}

impl Drop for CpuScope
{
    fn drop(&mut self)
    {
        if let Some(instance) = self.instance.take()
        {
            close_scope(instance);
        }
    }
}

#[inline]
pub fn scope(definition: &'static ScopeDefinition,) -> CpuScope
{
    let Some(context) = current_context() else
    {
        return CpuScope::disabled();
    };

    if !context.config().cpu
    {
        return CpuScope::disabled();
    }

    let id = resolve_scope(definition);

    let instance = with_collector(|collector|
        {
            begin_scope(collector, context, id)
        });

    CpuScope
    {
        instance,
        _thread_bound: PhantomData,
    }
}
pub fn end(scope: CpuScope)
{
    drop(scope);
}
#[inline]
pub fn measure<R>(definition: &'static ScopeDefinition, f: impl FnOnce() -> R,) -> R
{
    let _scope = scope(definition);

    f()
}
#[inline]
fn close_scope(instance: ScopeInstanceId)
{
    let end = clock::now();

    let _ = with_collector(|collector|
        {
            end_scope(collector, instance, end);
        });
}