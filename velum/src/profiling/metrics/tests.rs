use super::*;
use crate::profiling::*;
#[test]
fn bounds_and_concrete_units()
{
    for bounds in [vec![], vec![3, 3], vec![2, 1], (0..256).collect()]
    {
        assert!(matches!(
            register_histogram(
                "test.invalid",
                "",
                HistogramConfig::new(bounds.into_iter().map(bytes))
            ),
            Err(MetricRegistrationError::InvalidBounds)
        ));
    }
    let make = |n| register_histogram("test.config", "", HistogramConfig::new([bytes(n)]));
    assert_eq!(make(1).unwrap(), make(1).unwrap());
    assert!(matches!(
        make(2),
        Err(MetricRegistrationError::ConfigurationConflict)
    ));
    register_counter::<ByteUnit>("test.unit", "").unwrap();
    assert!(matches!(
        register_counter::<crate::memory::AlignmentUnit>("test.unit", ""),
        Err(MetricRegistrationError::UnitConflict { .. })
    ));
}
#[test]
fn histogram_arithmetic()
{
    use storage::histogram::*;
    let mut h = create([10, 20].into());
    assert_eq!(h.mean(), None);
    assert_eq!(h.percentile_interval(50), None);
    let ptr = h.buckets.as_ptr();
    for v in [0, 10, 11, 20, 21, u64::MAX]
    {
        observe(&mut h, v)
    }
    let part = take(&mut h);
    assert_eq!(ptr, h.buckets.as_ptr());
    assert_eq!(h.count, 0);
    assert!(merge(&mut h, &part));
    assert_eq!(&*h.buckets, &[2, 2, 2]);
    assert_eq!((h.min, h.max), (Some(0), Some(u64::MAX)));
    assert_eq!(h.percentile_interval(0), Some((None, Some(10))));
    assert_eq!(h.percentile_interval(50), Some((Some(10), Some(20))));
    assert_eq!(h.percentile_interval(100), Some((Some(20), None)));
    assert!(!merge(&mut h, &create([11].into())));
    h.count      = u64::MAX;
    h.sum        = u128::MAX;
    h.buckets[0] = u64::MAX;
    assert!(merge(&mut h, &part));
    assert!(h.saturated);
    assert_eq!(h.mean(), None);
    assert_eq!(h.buckets[0], u64::MAX);
}
#[cfg(not(feature = "profiling-metrics"))]
#[test]
fn disabled()
{
    crate::record_metric!(does_not_exist());
    let s = create_session(ProfilingConfig::FULL);
    let c = register_counter::<ByteUnit>("test.off", "").unwrap();
    with_context(session_context(&s), || counter::increment(c, bytes(3)));
    assert!(snapshot(&s).quality().unavailable);
    assert_eq!(snapshot(&s).counter(c).value().value(), 0);
}
#[cfg(feature = "profiling-metrics")]
mod enabled
{
    use super::*;
    fn session() -> ProfilingSession
    {
        create_session(ProfilingConfig
            {
                metrics: true,
                ..ProfilingConfig::DISABLED
            })
    }
    fn flush(s: &mut ProfilingSession)
    {
        publish_current().unwrap();
        collect(s);
    }
    #[test]
    fn parallel_and_delta()
    {
        let mut s = session();
        let ctx   = session_context(&s);
        let c     = register_counter::<ByteUnit>("test.parallel", "").unwrap();
        let h =
            register_histogram("test.parallel.hist", "", HistogramConfig::new([bytes(5)])).unwrap();
        let g     = register_gauge::<ByteUnit>("test.parallel.gauge", "").unwrap();
        let empty = snapshot(&s);
        assert!(empty.histogram(h).is_none());
        assert!(!empty.gauge(g).is_initialized());
        assert_eq!(empty.samples().count(), 0);
        std::thread::scope(|scope|
            {
                for _ in 0..8
                {
                    scope.spawn(move ||
                        {
                            with_context(ctx, ||
                                {
                                    for _ in 0..1000
                                    {
                                        counter::increment(c, bytes(2));
                                        histogram::observe(h, bytes(4));
                                        gauge::increment(g, bytes(1));
                                    }
                                });
                            publish_current().unwrap();
                        });
                }
            });
        collect(&mut s);
        collect(&mut s);
        let first = snapshot(&s);
        assert!(first.quality().is_exact());
        assert_eq!(first.counter(c).value().value(), 16000);
        assert_eq!(first.gauge(g).value().unwrap().value(), 8000);
        assert_eq!(first.histogram(h).unwrap().mean(), Some(4.0));
        with_context(ctx, ||
            {
                counter::increment(c, bytes(10));
                histogram::observe(h, bytes(8));
                gauge::decrement(g, bytes(2));
            });
        flush(&mut s);
        let last = snapshot(&s);
        let d    = delta(&first, &last).unwrap();
        assert_eq!(d.counter(c).value().value(), 10);
        assert_eq!(d.gauge(g).value().unwrap().value(), 7998);
        let hist = d.histogram(h).unwrap();
        assert_eq!(
            (hist.count, hist.sum, hist.min, hist.max),
            (1, 8, None, None)
        );
        assert_eq!(&*hist.buckets, &[0, 1]);
        assert_eq!(empty.counter(c).value().value(), 0);
        assert_eq!(
            delta(&first, &snapshot(&session())).unwrap_err(),
            DeltaError::DifferentSessions
        );
        assert_eq!(delta(&last, &first).unwrap_err(), DeltaError::Inconsistent);
    }
    #[test]
    fn attribution_and_boundary()
    {
        let mut s = session();
        let other = session();
        let a     = begin_frame(&mut s).unwrap();
        let b     = begin_frame(&mut s).unwrap();
        let g     = register_gauge::<ByteUnit>("test.boundary", "").unwrap();
        let c     = register_counter::<ByteUnit>("test.attr", "").unwrap();
        for (ctx, n) in [
            (a, 1),
            (session_context(&s), 2),
            (b, 3),
            (a, 4),
            (session_context(&other), 9),
        ]
        {
            with_context(ctx, ||
                {
                    counter::increment(c, bytes(n));
                    gauge::set(g, bytes(n));
                });
        }
        flush(&mut s);
        let id = a.frame().unwrap();
        end_frame(&mut s, id).unwrap();
        complete_cpu_collection(&mut s, id).unwrap();
        with_context(b, || gauge::set(g, bytes(20)));
        with_context(a, || counter::increment(c, bytes(7)));
        publish_current();
        assert_eq!(collect(&mut s).late_metric_partitions, 1);
        let frame = finalize_frame(&mut s, id).unwrap().metrics.unwrap();
        assert_eq!(frame.gauge(g).value().unwrap().value(), 4);
        assert_eq!(frame.counter(c).value().value(), 5);
        assert_eq!(outside_snapshot(&s).counter(c).value().value(), 2);
        assert_eq!(snapshot(&s).counter(c).value().value(), 17);
        let mut other = other;
        collect(&mut other);
        assert_eq!(snapshot(&other).counter(c).value().value(), 9);
        assert_eq!(snapshot(&other).gauge(g).value().unwrap().value(), 9);
    }
    #[test]
    fn rejected_and_unpublished()
    {
        let mut s = session();
        let ctx   = begin_frame(&mut s).unwrap();
        let id    = ctx.frame().unwrap();
        let c     = register_counter::<ByteUnit>("test.loss", "").unwrap();
        with_context(ctx, ||
            {
                for i in 0..65
                {
                    counter::increment(c, bytes(u64::MAX));
                    let report = publish_current().unwrap();
                    assert_eq!(report.rejected_metric_partitions, usize::from(i == 64));
                }
            });
        end_frame(&mut s, id).unwrap();
        complete_cpu_collection(&mut s, id).unwrap();
        let frame = finalize_frame(&mut s, id).unwrap().metrics.unwrap();
        let q     = frame.sample(c.id()).unwrap().quality;
        assert!(q.partial && q.saturated);
        assert_eq!(q.lost_partitions, 1);
        let start = snapshot(&s);
        with_context(session_context(&s), || counter::increment(c, bytes(1)));
        flush(&mut s);
        let d = delta(&start, &snapshot(&s)).unwrap();
        assert!(d.exact_counter(c).is_none());
        assert!(d.sample(c.id()).unwrap().quality.unavailable);
        let ctx = begin_frame(&mut s).unwrap();
        let id  = ctx.frame().unwrap();
        with_context(ctx, || counter::increment(c, bytes(1)));
        end_frame(&mut s, id).unwrap();
        complete_cpu_collection(&mut s, id).unwrap();
        assert!(
            finalize_frame(&mut s, id)
                .unwrap()
                .metrics
                .unwrap()
                .quality()
                .partial
        );
        flush(&mut s);
    }
    #[test]
    fn stale_and_clamped_gauge()
    {
        let s   = session();
        let ctx = session_context(&s);
        let g   = register_gauge::<ByteUnit>("test.stale", "").unwrap();
        with_context(ctx, || gauge::set(g, bytes(u64::MAX)));
        let value = snapshot(&s).gauge(g);
        assert!(value.has_overflowed());
        assert_eq!(value.value().unwrap().value(), (1 << 61) - 1);
        with_context(ctx, || gauge::decrement(g, bytes(u64::MAX)));
        let v = snapshot(&s).gauge(g);
        assert!(v.has_overflowed() && v.has_underflowed());
        let weak = std::sync::Arc::downgrade(&s.inbox);
        drop(s);
        assert!(weak.upgrade().is_none());
        with_context(ctx, || gauge::increment(g, bytes(4)));
        gauge::set(g, bytes(9));
        let fresh = session();
        assert!(!snapshot(&fresh).gauge(g).is_initialized());
    }
}
#[cfg(all(feature = "profiling-metrics", feature = "profiling-gpu"))]
#[test]
fn gpu_ticket_does_not_shift_gauge_boundary()
{
    let mut s = create_session(ProfilingConfig::FULL);
    let ctx   = begin_frame(&mut s).unwrap();
    let id    = ctx.frame().unwrap();
    crate::profiling::session::start_gpu(
        &mut s,
        id,
        gpu::capabilities(wgpu::Features::TIMESTAMP_QUERY),
    );
    let ticket = crate::profiling::session::ticket(&s, id).unwrap();
    let g      = register_gauge::<ByteUnit>("test.delayed", "").unwrap();
    with_context(ctx, || gauge::set(g, bytes(3)));
    end_frame(&mut s, id).unwrap();
    complete_cpu_collection(&mut s, id).unwrap();
    assert_eq!(
        finalize_frame(&mut s, id).unwrap_err(),
        FrameError::GpuCollectionPending
    );
    with_context(session_context(&s), || gauge::set(g, bytes(7)));
    drop(ticket);
    assert_eq!(
        finalize_frame(&mut s, id)
            .unwrap()
            .metrics
            .unwrap()
            .gauge(g)
            .value()
            .unwrap()
            .value(),
        3
    );
}
#[cfg(feature = "profiling-metrics")]
#[test]
fn concurrent_gauge_flags_are_coherent()
{
    let s   = create_session(ProfilingConfig::FULL);
    let ctx = session_context(&s);
    let g   = register_gauge::<ByteUnit>("test.flags", "").unwrap();
    std::thread::scope(|scope|
        {
            scope.spawn(move ||
                {
                    with_context(ctx, ||
                        {
                            for _ in 0..10000
                            {
                                gauge::set(g, bytes(u64::MAX));
                                gauge::set(g, bytes(4));
                            }
                        })
                });
            for _ in 0..2000
            {
                let value = snapshot(&s).gauge(g);
                if let Some(v) = value.value()
                {
                    assert_eq!(value.has_overflowed(), v.value() != 4)
                }
            }
        });
}
#[cfg(feature = "profiling-metrics")]
#[test]
fn disabled_context_and_dropped_worker()
{
    let s        = create_session(ProfilingConfig::FULL);
    let ctx      = session_context(&s);
    let c        = register_counter::<ByteUnit>("test.dropped", "").unwrap();
    let disabled = create_session(ProfilingConfig::DISABLED);
    with_context(session_context(&disabled), ||
        {
            crate::record_metric!(panic!("disabled"))
        });
    std::thread::spawn(move || with_context(ctx, || counter::increment(c, bytes(1))))
        .join()
        .unwrap();
    assert_eq!(snapshot(&s).quality().lost_partitions, 1);
    assert!(snapshot(&s).exact_counter(c).is_none());
}
#[cfg(feature = "profiling-metrics")]
#[test]
fn cached_gauge_bypasses_structure_lock()
{
    use std::sync::mpsc::channel;
    let s            = create_session(ProfilingConfig::FULL);
    let ctx          = session_context(&s);
    let g            = register_gauge::<ByteUnit>("test.cached", "").unwrap();
    let (send, recv) = channel();
    let (go, start)  = channel();
    std::thread::scope(|scope|
        {
            scope.spawn(move ||
                {
                    with_context(ctx, ||
                        {
                            gauge::set(g, bytes(1));
                            send.send(()).unwrap();
                            start.recv().unwrap();
                            gauge::increment(g, bytes(2));
                            send.send(()).unwrap();
                        })
                });
            recv.recv().unwrap();
            let lock = s.inbox.metrics.storage.gauges.write().unwrap();
            go.send(()).unwrap();
            let result = recv.recv_timeout(std::time::Duration::from_secs(3));
            drop(lock);
            result.unwrap();
        });
    assert_eq!(snapshot(&s).gauge(g).value(), Some(bytes(3)));
}
