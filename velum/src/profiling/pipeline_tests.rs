use std::sync::{Arc, Barrier};
use std::time::Duration;

use super::clock::test_timestamp;
use super::collector::{next_collector_id, next_scope_id, scope_instance_id, with_collector};
use super::{
    CollectionStatus, CollectorBatch, CpuScopeEvent, EventKind, FrameError, ProfileEvent,
    ProfilingConfig, ProfilingContext, begin_frame, collect, complete_cpu_collection,
    cpu_collection_status, create_session, end_frame, finalize_frame, publish, publish_current,
    session_context, take_outside_events, with_context,
};

#[test]
fn outside_scope_stays_outside_with_an_active_scope_from_the_same_session()
{
    let mut session = create_session(ProfilingConfig::FULL);
    let context     = begin_frame(&mut session).unwrap();
    let frame       = context.frame().unwrap();
    let outside     = session_context(&session);
    with_context(context, ||
        {
            let _frame_scope = crate::profile_scope!("frame");
            record_scope(outside);
        });
    assert_eq!(publish_current().unwrap().published_events, 2);
    end_frame(&mut session, frame).unwrap();
    let collected = complete_cpu_collection(&mut session, frame).unwrap();
    assert_eq!(collected.frame_events, 1);
    assert_eq!(collected.outside_events, 1);
    let outside = take_outside_events(&mut session);
    assert_eq!(outside.len(), 1);
    assert_eq!(outside[0].event.parent, None);
    let profile = finalize_frame(&mut session, frame).unwrap();
    assert_eq!(profile.cpu.threads[0].scopes.len(), 1);
    assert_eq!(profile.cpu.threads[0].scopes[0].parent, None);
}

fn record_scope(context: ProfilingContext)
{
    with_context(context, || drop(crate::profile_scope!("test scope")));
}

#[test]
fn publishes_concurrently_and_aggregates_each_collector_separately()
{
    let mut session = create_session(ProfilingConfig::FULL);
    let context     = begin_frame(&mut session).unwrap();
    let frame       = context.frame().unwrap();
    assert_eq!(
        finalize_frame(&mut session, frame).unwrap_err(),
        FrameError::FrameActive
    );
    assert_eq!(
        complete_cpu_collection(&mut session, frame).unwrap_err(),
        FrameError::FrameActive
    );
    end_frame(&mut session, frame).unwrap();
    assert_eq!(collect(&mut session).frame_events, 0);
    assert_eq!(
        cpu_collection_status(&session, frame).unwrap(),
        CollectionStatus::Pending
    );
    assert_eq!(
        finalize_frame(&mut session, frame).unwrap_err(),
        FrameError::CpuCollectionPending
    );

    let barrier = Arc::new(Barrier::new(2));
    std::thread::scope(|threads|
        {
            let workers = (0..2)
                .map(|_|
                {
                    let barrier = Arc::clone(&barrier);
                    threads.spawn(move ||
                        {
                            with_context(context, ||
                                {
                                    let _parent = crate::profile_scope!("parent");
                                    let _child  = crate::profile_scope!("child");
                                });
                            barrier.wait();
                            publish_current().unwrap()
                        })
                })
                .collect::<Vec<_>>();
            for worker in workers
            {
                let report = worker.join().unwrap();
                assert_eq!(report.published_batches, 1);
                assert_eq!(report.published_events, 2);
                assert_eq!(report.rejected_batches, 0);
            }
        });

    assert_eq!(
        complete_cpu_collection(&mut session, frame)
            .unwrap()
            .frame_events,
        4
    );
    let profile = finalize_frame(&mut session, frame).unwrap();
    assert_eq!(profile.session, session.id());
    assert_eq!(profile.frame, frame);
    drop(session);
    assert_eq!(profile.cpu.status, CollectionStatus::Complete);
    let [first, second] = profile.cpu.threads.as_slice() else
    {
        panic!("expected two collectors");
    };
    assert_ne!(first.collector, second.collector);
    assert_eq!(first.scopes[0].instance, second.scopes[0].instance);
    for thread in [first, second]
    {
        let [parent, child] = thread.scopes.as_slice() else
        {
            panic!("expected a parent and its child");
        };
        assert_eq!(parent.collector, thread.collector);
        assert_eq!(child.collector, thread.collector);
        assert_eq!(parent.children, [child.instance]);
        assert_eq!(child.parent, Some(parent.instance));
        assert_eq!(parent.exclusive, parent.inclusive - child.inclusive);
    }
}

#[test]
fn isolates_frames_sessions_and_outside_events_and_reports_late_data()
{
    let mut first  = create_session(ProfilingConfig::FULL);
    let mut second = create_session(ProfilingConfig::FULL);
    let a          = begin_frame(&mut first).unwrap();
    let b          = begin_frame(&mut first).unwrap();
    let c          = begin_frame(&mut second).unwrap();
    let unknown    = super::context::frame_context(&first);
    for context in [a, b, c, session_context(&first), unknown]
    {
        record_scope(context);
    }
    let publication = publish_current().unwrap();
    assert_eq!(publication.published_batches, 2);
    assert_eq!(publication.published_events, 5);
    let collected = collect(&mut first);
    assert_eq!(collected.frame_events, 2);
    assert_eq!(collected.outside_events, 1);
    assert_eq!(collected.late_events, 1);
    assert_eq!(take_outside_events(&mut first).len(), 1);
    assert!(take_outside_events(&mut first).is_empty());
    assert!(take_outside_events(&mut second).is_empty());

    let finish = |session: &mut super::ProfilingSession, context: ProfilingContext|
    {
        let frame = context.frame().unwrap();
        end_frame(session, frame).unwrap();
        complete_cpu_collection(session, frame).unwrap();
        let result = finalize_frame(session, frame).unwrap();
        assert_eq!(result.frame, frame);
        assert_eq!(result.session, session.id());
        assert_eq!(result.cpu.threads[0].scopes.len(), 1);
    };
    finish(&mut first, a);
    finish(&mut second, c);
    finish(&mut first, b);

    with_collector(|collector| collector.max_events = 1).unwrap();
    record_scope(a);
    record_scope(a);
    publish_current().unwrap();
    let report = collect(&mut first);
    assert_eq!(report.late_events, 1);
    assert_eq!(report.late_dropped_events, 1);
    assert_eq!(
        finalize_frame(&mut first, a.frame().unwrap()).unwrap_err(),
        FrameError::UnknownFrame
    );
    assert_eq!(
        finalize_frame(&mut first, unknown.frame().unwrap()).unwrap_err(),
        FrameError::UnknownFrame
    );
}

#[test]
fn inbox_saturation_counts_rejected_events_and_collector_losses_once()
{
    let mut session = create_session(ProfilingConfig::FULL);
    let context     = begin_frame(&mut session).unwrap();
    let frame       = context.frame().unwrap();
    with_collector(|collector| collector.max_events = 1).unwrap();
    let mut published = 0;
    loop
    {
        record_scope(context);
        record_scope(context);
        let report = publish_current().unwrap();
        assert_eq!(report.collector_dropped_events, 1);
        if report.rejected_batches > 0
        {
            assert_eq!(report.published_events, 0);
            assert_eq!(report.rejected_events, 1);
            assert_eq!(report.unavailable_sessions, 0);
            assert_eq!(report.unattributed_dropped_events, 0);
            break;
        }
        published += 1;
        assert!(published <= 10_000, "inbox did not saturate");
    }
    assert!(published > 0);
    end_frame(&mut session, frame).unwrap();
    let report = complete_cpu_collection(&mut session, frame).unwrap();
    assert_eq!(report.frame_events, published);
    assert_eq!(report.frame_dropped_events, published as u64 + 2);
    let profile = finalize_frame(&mut session, frame).unwrap();
    assert_eq!(profile.cpu.status, CollectionStatus::Partial);
    assert_eq!(profile.cpu.dropped_events, report.frame_dropped_events);
}

#[test]
fn collector_losses_without_a_destination_stay_unattributed()
{
    let mut session = create_session(ProfilingConfig::FULL);
    let a           = begin_frame(&mut session).unwrap();
    with_collector(|collector| collector.max_events = 0).unwrap();
    record_scope(a);
    for _ in 0..1100
    {
        record_scope(super::context::frame_context(&session));
    }
    record_scope(a);
    let publication = publish_current().unwrap();
    assert_eq!(publication.collector_dropped_events, 1102);
    assert!(publication.unattributed_dropped_events > 0);
    let report = collect(&mut session);
    assert_eq!(report.frame_dropped_events, 2);
    assert_eq!(
        report.frame_dropped_events
            + report.late_dropped_events
            + publication.unattributed_dropped_events,
        1102
    );
    assert_eq!(report.outside_dropped_events, 0);
}

#[test]
fn completed_cpu_collection_seals_the_frame_before_finalization()
{
    let mut session = create_session(ProfilingConfig::FULL);
    let context     = begin_frame(&mut session).unwrap();
    let frame       = context.frame().unwrap();
    record_scope(context);
    publish_current().unwrap();
    end_frame(&mut session, frame).unwrap();
    assert_eq!(
        complete_cpu_collection(&mut session, frame)
            .unwrap()
            .frame_events,
        1
    );
    record_scope(context);
    publish_current().unwrap();
    assert_eq!(collect(&mut session).late_events, 1);
    let profile = finalize_frame(&mut session, frame).unwrap();
    assert_eq!(profile.cpu.status, CollectionStatus::Complete);
    assert_eq!(profile.cpu.threads[0].scopes.len(), 1);
}

#[test]
fn pending_frames_are_bounded_and_finalization_releases_capacity()
{
    let mut session = create_session(ProfilingConfig::DISABLED);
    let mut frames  = Vec::new();
    loop
    {
        match begin_frame(&mut session)
        {
            Ok(context)                           => frames.push(context.frame().unwrap()),
            Err(FrameError::TooManyPendingFrames) => break,
            Err(error)                            => panic!("unexpected frame error: {error:?}"),
        }
        assert!(
            frames.len() <= 1000,
            "pending frame storage did not saturate"
        );
    }
    let frame = frames.pop().unwrap();
    end_frame(&mut session, frame).unwrap();
    finalize_frame(&mut session, frame).unwrap();
    assert!(begin_frame(&mut session).is_ok());
    assert_eq!(
        begin_frame(&mut session).unwrap_err(),
        FrameError::TooManyPendingFrames
    );
}

#[test]
fn frame_and_outside_event_limits_report_discarded_events()
{
    let mut session = create_session(ProfilingConfig::FULL);
    let context     = begin_frame(&mut session).unwrap();
    let outside     = session_context(&session);
    let frame       = context.frame().unwrap();
    with_collector(|collector| collector.max_events = 16_384).unwrap();
    for (context, events) in [
        (context, 16_384),
        (outside, 16_384),
        (context, 1),
        (outside, 1),
    ]
    {
        for _ in 0..events
        {
            record_scope(context);
        }
        assert_eq!(publish_current().unwrap().published_events, events);
    }
    let report = collect(&mut session);
    assert_eq!(report.frame_events, 16_384);
    assert_eq!(report.outside_events, 16_384);
    assert_eq!(report.frame_dropped_events, 1);
    assert_eq!(report.outside_dropped_events, 1);
    assert_eq!(take_outside_events(&mut session).len(), 16_384);
    end_frame(&mut session, frame).unwrap();
    complete_cpu_collection(&mut session, frame).unwrap();
    let profile = finalize_frame(&mut session, frame).unwrap();
    assert_eq!(profile.cpu.status, CollectionStatus::Partial);
    assert_eq!(profile.cpu.dropped_events, 1);
}

#[test]
fn clips_overlapping_children_and_detects_missing_parents_per_collector()
{
    let mut session = create_session(ProfilingConfig::FULL);
    let context     = begin_frame(&mut session).unwrap();
    let frame       = context.frame().unwrap();
    let first       = next_collector_id();
    let second      = next_collector_id();
    let scope       = next_scope_id();
    let event = |instance, parent: Option<u64>, start, end| ProfileEvent
    {
        context,
        kind: EventKind::CpuScope(CpuScopeEvent
            {
                scope,
                instance: scope_instance_id(instance),
                parent:   parent.map(scope_instance_id),
                start:    test_timestamp(start),
                end:      test_timestamp(end),
            }),
    };
    for (collector, events) in [
        (
            first,
            vec![
                event(4, Some(1), 85, 110),
                event(3, Some(1), 30, 60),
                event(1, None, 10, 100),
                event(2, Some(1), 0, 40),
                event(5, Some(2), 3, 35),
                event(6, Some(1), 105, 120),
            ],
        ),
        (second, vec![event(2, Some(1), 50, 80)]),
    ]
    {
        let report = publish(CollectorBatch
            {
                metrics:Vec::new(),
                collector,
                events,
                dropped_events:              Vec::new(),
                unattributed_dropped_events: 0,
            });
        assert_eq!(report.published_batches, 1);
    }
    end_frame(&mut session, frame).unwrap();
    complete_cpu_collection(&mut session, frame).unwrap();
    let result = finalize_frame(&mut session, frame).unwrap();
    assert_eq!(result.cpu.status, CollectionStatus::Partial);
    assert_eq!(result.cpu.dropped_events, 0);
    let [first_thread, second_thread] = result.cpu.threads.as_slice() else
    {
        panic!("expected two collectors");
    };
    assert!(
        first_thread
            .scopes
            .windows(2)
            .all(|pair| pair[0].start <= pair[1].start)
    );
    let parent = first_thread
        .scopes
        .iter()
        .find(|scope| scope.instance == scope_instance_id(1))
        .unwrap();
    assert_eq!(parent.inclusive, Duration::from_nanos(90));
    assert_eq!(parent.exclusive, Duration::from_nanos(25));
    assert_eq!(parent.children, [2, 3, 4, 6].map(scope_instance_id));
    assert_eq!(first_thread.missing_parents, 0);
    assert_eq!(second_thread.missing_parents, 1);
    assert!(second_thread.scopes[0].parent_missing);
}
