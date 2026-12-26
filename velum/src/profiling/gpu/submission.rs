use super::*;
use crate::{backend::context::Context, profiling::EncoderProfiling};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Instant,
};

const MAPPED:     u8 = 1;
const MAP_FAILED: u8 = 2;

#[derive(Debug)]
pub(crate) struct GpuProfilingState
{
    pub enabled:     GpuProfilingCapabilities,
    pub(super) pool: Arc<Mutex<QueryPool>>,
    period:          f32,
    pending:         Mutex<Vec<PendingGpuSubmission>>,
    in_flight:       AtomicUsize,
    retired:         Mutex<Vec<Retired>>,
    outside:         Mutex<VecDeque<GpuEncoderProfile>>,
}
#[derive(Debug)]
struct Retired
{
    done:   Arc<AtomicBool>,
    blocks: Vec<Block>,
    since:  Instant,
}
#[derive(Debug)]
struct PendingGpuSubmission
{
    id:       SubmissionId,
    encoders: Vec<EncoderProfiling>,
    since:    Instant,
}
pub(crate) fn state(device: &wgpu::Device, queue: &wgpu::Queue) -> GpuProfilingState
{
    let enabled = capabilities(device.features());
    GpuProfilingState
    {
        enabled,
        period: if enabled.timestamp_queries
        {
            queue.get_timestamp_period()
        }
        else
        {
            0.
        },
        retired:   Default::default(),
        pool:      Default::default(),
        pending:   Default::default(),
        in_flight: Default::default(),
        outside:   Default::default(),
    }
}
pub fn device_capabilities(context: &Context) -> GpuProfilingCapabilities
{
    context.gpu.enabled
}
pub(crate) fn submitted(context: &Context, e: Option<EncoderProfiling>)
{
    if let Some(e) = e.filter(|e| e.gpu.is_some())
    {
        enqueue(context, next_submission(), vec![e]);
    }
}
pub(crate) fn submitted_batch(profiles: Vec<(Context, EncoderProfiling)>)
{
    if profiles.is_empty()
    {
        return;
    }
    let id = next_submission();
    // Distinct Contexts can import the same raw device. Charge each owning pool once.
    let mut groups = Vec::<(Context, Vec<EncoderProfiling>)>::new();
    for (c, e) in profiles
    {
        if let Some((_, v)) = groups.iter_mut().find(|(other, _)| std::ptr::eq(&other.gpu, &c.gpu))
        {
            v.push(e);
        }
        else
        {
            groups.push((c, vec![e]));
        }
    }
    for (c, v) in groups
    {
        enqueue(&c, id, v);
    }
}
fn enqueue(c: &Context, id: SubmissionId, mut encoders: Vec<EncoderProfiling>)
{
    let s = &c.gpu;
    let limit = encoders
        .iter()
        .map(|e| e.context().config().gpu.max_pending_submissions)
        .min()
        .unwrap();
    for e in &mut encoders
    {
        e.gpu.as_mut().unwrap().reusable = false;
    }
    if encoders.iter().all(|e| e.gpu.as_ref().unwrap().blocks.is_empty())
    {
        for e in encoders
        {
            complete(s, id, e, false);
        }
        return;
    }
    if s
        .in_flight
        .try_update(Ordering::AcqRel, Ordering::Acquire, |n| (n < limit).then_some(n + 1))
        .is_err()
    {
        s.pool.lock().unwrap().stats.saturated_submissions += 1;
        // Charge these blocks to the pool until the queue signals completion, without mapping.
        let done   = Arc::new(AtomicBool::new(false));
        let signal = done.clone();
        c
            .queue()
            .on_submitted_work_done(move || signal.store(true, Ordering::Release));
        let mut blocks = Vec::new();
        for mut e in encoders
        {
            let r = e.gpu.as_mut().unwrap();
            blocks.append(&mut r.blocks);
            r.lost += r.scopes.len() as u64;
            complete(s, id, e, false);
        }
        s
            .retired
            .lock()
            .unwrap()
            .push(Retired
            {
                blocks,
                done,
                since: Instant::now(),
            });
        return;
    }
    for e in &encoders
    {
        for b in &e.gpu.as_ref().unwrap().blocks
        {
            let ready = b.ready.clone();
            b
                .readback
                .map_async(wgpu::MapMode::Read, ..u64::from(b.used) * 8, move |result|
                {
                    let status = if result.is_ok()
                    {
                        MAPPED
                    }
                    else
                    {
                        MAP_FAILED
                    };
                    ready.store(status, Ordering::Release);
                });
        }
    }
    s
        .pending
        .lock()
        .unwrap()
        .push(PendingGpuSubmission
        {
            id,
            encoders,
            since: Instant::now(),
        });
}
fn complete(s: &GpuProfilingState, id: SubmissionId, mut e: EncoderProfiling, discard: bool)
{
    let mut r = e.gpu.take().unwrap();
    let mut profile = GpuEncoderProfile
    {
        context:    e.context(),
        encoder:    e.id(),
        submission: id,
        scopes:     Vec::new(),
        lost:       r.lost,
        failed:     false,
    };
    let mut scopes = std::mem::take(&mut r.scopes).into_iter();
    for b in &r.blocks
    {
        let pairs   = (b.used / 2) as usize;
        let entries = scopes.by_ref().take(pairs);
        let mapped  = b.ready.load(Ordering::Acquire) == MAPPED;
        let view = if !discard
            && mapped
        {
            b.readback.slice(..u64::from(b.used) * 8).get_mapped_range().ok()
        }
        else
        {
            None
        };
        decode(&mut profile, entries, view.as_deref(), s.period);
        drop(view);
        if mapped
        {
            b.readback.unmap();
        }
    }
    #[cfg(feature="profiling-metrics")]
    crate::profiling::metrics::local::gpu_loss(e.context(),profile.lost,profile.failed);
    r.reusable = !profile.failed;
    if let Some(ticket) = r.ticket.take()
    {
        publish_frame(ticket, profile);
    }
    else
    {
        let mut outside = s.outside.lock().unwrap();
        let discarded   = outside.len() == 64;
        if discarded
        {
            outside.pop_front();
        }
        outside.push_back(profile);
        drop(outside);
        if discarded
        {
            s.pool.lock().unwrap().stats.discarded_profiles += 1;
        }
    }
}
fn decode(profile: &mut GpuEncoderProfile, entries: impl Iterator<Item = GpuScope>, bytes: Option<&[u8]>, period: f32)
{
    if let Some(bytes) = bytes
    {
        for (mut scope, data) in entries.zip(bytes.as_chunks::<16>().0)
        {
            scope.start    = u64::from_ne_bytes(data[..8].try_into().unwrap());
            scope.end      = u64::from_ne_bytes(data[8..].try_into().unwrap());
            scope.duration = duration(scope.start, scope.end, period);
            if scope.duration.is_none()
            {
                profile.lost += 1;
            }
            profile.scopes.push(scope);
        }
    }
    else
    {
        profile.lost  += entries.count() as u64;
        profile.failed = true;
    }
}
/// Nonblocking. Call even when no new frame is being rendered.
pub fn poll(c: &Context)
{
    let s = &c.gpu;
    if s.in_flight.load(Ordering::Acquire) > 0
        || !s.retired.lock().unwrap().is_empty()
    {
        let error       = c.device.poll(wgpu::PollType::Poll).is_err();
        let mut retired = Vec::new();
        {
            let mut queue = s.retired.lock().unwrap();
            for i in (0..queue.len()).rev()
            {
                let item = &queue[i];
                let done = item.done.load(Ordering::Acquire);
                if done
                    || error
                    || item.since.elapsed().as_secs() >= 30
                {
                    retired.push((queue.swap_remove(i), done));
                }
            }
        }
        for (item, done) in retired
        {
            release(&s.pool, item.blocks, done);
        }
        let mut ready = Vec::new();
        {
            let mut pending = s.pending.lock().unwrap();
            for i in (0..pending.len()).rev()
            {
                let item    = &pending[i];
                let discard = error || item.since.elapsed().as_secs() >= 30;
                let complete = item
                    .encoders
                    .iter()
                    .all(|encoder|
                    {
                        let recording = encoder.gpu.as_ref().unwrap();
                        recording.blocks.iter().all(|b| b.ready.load(Ordering::Acquire) != 0)
                    });
                if discard
                    || complete
                {
                    ready.push((pending.swap_remove(i), discard));
                }
            }
        }
        for (item, discard) in ready
        {
            for e in item.encoders
            {
                complete(s, item.id, e, discard);
            }
            s.in_flight.fetch_sub(1, Ordering::Release);
        }
    }
    crate::profiling::integration::finish_ready(c);
}
pub fn take_outside(c: &Context) -> Vec<GpuEncoderProfile>
{
    poll(c);
    c.gpu.outside.lock().unwrap().drain(..).collect()
}

#[cfg(test)]
mod tests
{
    use super::*;
    #[test]
    fn failed_readback_closes_ticket_and_preserves_cpu()
    {
        use crate::profiling::*;
        let mut session = create_session(ProfilingConfig::FULL);
        let context     = begin_frame(&mut session).unwrap();
        let frame       = context.frame().unwrap();
        session::start_gpu(&mut session, frame, capabilities(wgpu::Features::TIMESTAMP_QUERY));
        let ticket = session::ticket(&session, frame).unwrap();
        end_frame(&mut session, frame).unwrap();
        complete_cpu_collection(&mut session, frame).unwrap();
        assert!(matches!(
            finalize_frame(&mut session, frame),
            Err(FrameError::GpuCollectionPending)
        ));
        let mut profile = GpuEncoderProfile
        {
            context,
            encoder:    identity::next_encoder_id(),
            submission: next_submission(),
            scopes:     vec![],
            lost:       0,
            failed:     false,
        };
        let scope = GpuScope
        {
            id:     next_scope(),
            parent: None,
            name:   "failed".into(),
            kind:   GpuScopeKind::ComputePass,
            block:  next_block(),
            pair: TimestampPair
            {
                start: 0,
                end:   1
            },
            start:    0,
            end:      0,
            duration: None,
        };
        decode(&mut profile, std::iter::once(scope), None, 1.);
        publish_frame(ticket, profile);
        let f = finalize_frame(&mut session, frame).unwrap();
        assert_eq!(f.gpu.status, GpuFrameStatus::Failed);
        assert_eq!(f.gpu.lost, 1);
        assert_eq!(
            f.cpu.status,
            if cfg!(feature = "profiling-cpu") {
                CollectionStatus::Complete
            } else {
                CollectionStatus::Disabled
            }
        );
    }
    #[test]
    fn timed_out_ticket_cannot_hold_frame_forever()
    {
        let t = Ticket::default();
        let p = PendingGpuFrame
        {
            ticket: Some(t.clone()),
            status: GpuFrameStatus::Pending,
            closed: Some(Instant::now() - std::time::Duration::from_secs(31)),
        };
        assert!(ready(&p));
        let f = finish_frame(p);
        assert_eq!(f.status, GpuFrameStatus::Partial);
        assert_eq!(f.lost, 1);
    }
}
#[cfg(feature="profiling-metrics")]
pub(crate) fn activity(s: &GpuProfilingState)->Option<(u64,u64)>
{
    Some((s.in_flight.load(Ordering::Relaxed) as u64,s.pool.try_lock().ok()?.stats.in_use as u64))
}
