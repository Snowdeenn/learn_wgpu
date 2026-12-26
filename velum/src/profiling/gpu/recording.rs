use super::*;
use crate::{backend::context::Context, profiling::EncoderProfiling};
use std::borrow::Cow;
use std::sync::{Arc, Mutex};

#[derive(Debug)]
pub(crate) struct GpuRecording
{
    #[cfg(feature="profiling-metrics")]
    context:             crate::profiling::ProfilingContext,
    pub(super) pool:     Arc<Mutex<QueryPool>>,
    pub(super) ticket:   Option<Ticket>,
    pub(super) blocks:   Vec<Block>,
    pub(super) scopes:   Vec<GpuScope>,
    pub(super) lost:     u64,
    pub(super) reusable: bool,
    pub(crate) level:    GpuProfilingLevel,
    config:              GpuProfilingConfig,
}
impl Drop for GpuRecording
{
    fn drop(&mut self)
    {
        if let Some(t) = self.ticket.take()
        {
            #[cfg(feature="profiling-metrics")]
            crate::profiling::metrics::local::gpu_loss(self.context,self.lost.saturating_add(self.scopes.len() as u64),false);
            let mut f = t.lock().unwrap_or_else(|e| e.into_inner());
            f.abandoned += 1;
            f.lost      += self.lost + self.scopes.len() as u64;
        }
        if !self.blocks.is_empty()
        {
            release(&self.pool, std::mem::take(&mut self.blocks), self.reusable);
        }
    }
}
pub(crate) fn attach(context: &Context, e: &mut EncoderProfiling)
{
    let config = e.context().config().gpu;
    let level  = effective_level(config.level, context.gpu.enabled);
    if level == GpuProfilingLevel::Disabled
    {
        return;
    }
    let ticket = if let Some(frame) = e.context().frame()
    {
        let Ok(state) = context.profiling.lock() else
        {
            return
        };
        let Some(session) = state.session.as_ref().filter(|s| s.id() == e.context().session()) else
        {
            return;
        };
        let Some(t) = crate::profiling::session::ticket(session, frame) else
        {
            return;
        };
        Some(t)
    }
    else
    {
        None
    };
    e.gpu = Some(GpuRecording
        {
            #[cfg(feature="profiling-metrics")]
            context:e.context(),
            pool: context.gpu.pool.clone(),
            ticket,
            blocks:   vec![],
            scopes:   vec![],
            lost:     0,
            reusable: true,
            level,
            config,
        });
}
pub(crate) struct Writes<'a>
{
    pub set:  &'a wgpu::QuerySet,
    pub pair: TimestampPair,
    pub id:   GpuScopeId,
}
pub(crate) fn reserve<'a>(
    r: &'a mut GpuRecording,
    device: &wgpu::Device,
    name: impl FnOnce() -> Cow<'static, str>,
    kind: GpuScopeKind,
    parent: Option<GpuScopeId>,
) -> Option<Writes<'a>>
{
    if r.blocks.last().is_none_or(|b| remaining(b) < 2)
    {
        #[cfg(feature="profiling-metrics")]
        let _guard=crate::profiling::enter_context(r.context);
        let Some(b) = acquire(&r.pool, device, r.config) else
        {
            r.lost += 1;
            return None;
        };
        r.blocks.push(b);
    }
    let b    = r.blocks.last_mut()?;
    let pair = pair(b)?;
    let id   = next_scope();
    r
        .scopes
        .push(GpuScope
        {
            id,
            parent,
            name: name(),
            kind,
            block: b.id,
            pair,
            start:    0,
            end:      0,
            duration: None,
        });
    Some(Writes
        {
            set: &b.queries,
            pair,
            id,
        })
}
pub(crate) fn resolve(r: &GpuRecording, encoder: &mut wgpu::CommandEncoder)
{
    for b in &r.blocks
    {
        encoder.resolve_query_set(&b.queries, 0..b.used, &b.resolve, 0);
        encoder.copy_buffer_to_buffer(&b.resolve, 0, &b.readback, 0, u64::from(b.used) * 8);
    }
}

pub(crate) struct PassRecording<'a>
{
    pub recording: Option<&'a mut GpuRecording>,
    pub device:    &'a wgpu::Device,
    pub parent:    Option<GpuScopeId>,
}
pub(crate) fn measure<T, R>(
    w: Option<Writes<'_>>,
    target: &mut T,
    write: impl Fn(&mut T, &wgpu::QuerySet, u32),
    f: impl FnOnce(&mut T) -> R,
) -> R
{
    let Some(w) = w else
    {
        return f(target)
    };
    write(target, w.set, w.pair.start);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(target)));
    write(target, w.set, w.pair.end);
    match result
    {
        Ok(v)  => v,
        Err(e) => std::panic::resume_unwind(e),
    }
}
pub(crate) fn pass_writes<'a>(
    recording: Option<&'a mut GpuRecording>,
    device: &wgpu::Device,
    user_writes: bool,
    label: Option<&str>,
    kind: GpuScopeKind,
) -> Option<Writes<'a>>
{
    if user_writes
    {
        return None;
    }
    let fallback = if kind == GpuScopeKind::RenderPass
    {
        "Render pass"
    }
    else
    {
        "Compute pass"
    };
    reserve(
        recording?,
        device,
        || label.map_or(Cow::Borrowed(fallback), |s| Cow::Owned(s.to_owned())),
        kind,
        None,
    )
}
/// Execute once, with direct timestamps when the effective level is Encoders or Detailed.
pub fn encoder_scope<R>(
    encoder: &mut crate::backend::encoder::CommandEncoder,
    name: &'static str,
    f: impl FnOnce(&mut wgpu::CommandEncoder) -> R,
) -> R
{
    crate::backend::encoder::scoped(encoder, name, f)
}

pub fn render_scope<'a, R>(
    pass: &mut crate::backend::pass::RenderPass<'a>,
    name: &'static str,
    f: impl FnOnce(&mut wgpu::RenderPass<'a>) -> R,
) -> R
{
    let p = &mut pass.profiling;
    let w = p
        .recording
        .as_deref_mut()
        .filter(|r| r.level >= GpuProfilingLevel::Detailed)
        .and_then(|r| reserve(r, p.device, || name.into(), GpuScopeKind::Custom, p.parent));
    measure(w, &mut pass.raw, |e, q, i| e.write_timestamp(q, i), f)
}

pub fn compute_scope<'a, R>(
    pass: &mut crate::backend::pass::ComputePass<'a>,
    name: &'static str,
    f: impl FnOnce(&mut wgpu::ComputePass<'a>) -> R,
) -> R
{
    let p = &mut pass.profiling;
    let w = p
        .recording
        .as_deref_mut()
        .filter(|r| r.level >= GpuProfilingLevel::Detailed)
        .and_then(|r| reserve(r, p.device, || name.into(), GpuScopeKind::Custom, p.parent));
    measure(w, &mut pass.raw, |e, q, i| e.write_timestamp(q, i), f)
}
