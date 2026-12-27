use super::{
    collector::{
        CollectorBatch, CpuScopeEvent, EventKind, ProfileEvent, flush_current, partition_batch,
        with_collector,
    },
    config::ProfilingConfig,
    context::{current_context, enter_context, frame_context, session_context, with_context},
    cpu::{CpuScope, end, scope},
    publication::publish,
    registry::{ScopeDefinition, scope_descriptor},
    session::create_session,
};

fn definition() -> &'static ScopeDefinition
{
    crate::scope_definition!("scope tests")
}

fn flush() -> CollectorBatch
{
    flush_current().expect("thread collector should be available")
}

#[test]
fn partitions_session_batches_in_order_including_loss_only_sessions()
{
    let first         = create_session(ProfilingConfig::FULL);
    let second        = create_session(ProfilingConfig::FULL);
    let loss_only     = create_session(ProfilingConfig::FULL);
    let first_context = session_context(&first);
    let first_frame   = frame_context(&first);
    let loss_context  = session_context(&loss_only);
    let loss_frame    = frame_context(&loss_only);
    with_collector(|collector| collector.max_events = 3).unwrap();

    for context in [
        first_context,
        session_context(&second),
        first_frame,
        loss_context,
        first_frame,
        loss_frame,
    ]
    {
        with_context(context, || drop(scope(definition())));
    }

    let batch     = flush();
    let collector = batch.collector;
    let [first_event, second_event, third_event] = batch.events.as_slice() else
    {
        panic!("expected three recorded events");
    };
    let first_instance  = cpu_event(first_event).instance;
    let second_instance = cpu_event(second_event).instance;
    let third_instance  = cpu_event(third_event).instance;
    let partitions      = partition_batch(batch);
    assert_eq!(partitions.len(), 3);
    let find         = |id| partitions.iter().find(|batch| batch.session == id).unwrap();
    let first_batch  = find(first.id());
    let second_batch = find(second.id());
    let lost_batch   = find(loss_only.id());
    for (batch, session) in [
        (first_batch, first.id()),
        (second_batch, second.id()),
        (lost_batch, loss_only.id()),
    ]
    {
        assert_eq!(batch.session, session);
        assert_eq!(batch.collector, collector);
        assert!(
            batch
                .events
                .iter()
                .all(|event| event.context.session() == session)
        );
        assert!(
            batch
                .dropped_events
                .iter()
                .all(|loss| loss.context.session() == session)
        );
    }
    let instances = |batch: &super::collector::SessionBatch|
    {
        batch
            .events
            .iter()
            .map(|event| cpu_event(event).instance)
            .collect::<Vec<_>>()
    };
    assert_eq!(instances(first_batch), [first_instance, third_instance]);
    assert_eq!(instances(second_batch), [second_instance]);
    assert!(lost_batch.events.is_empty());
    assert_eq!(first_batch.dropped_events.len(), 1);
    assert_eq!(
        first_batch.dropped_events[0].context.frame(),
        first_frame.frame()
    );
    assert_eq!(first_batch.dropped_events[0].count, 1);
    assert!(second_batch.dropped_events.is_empty());
    let [first_loss, second_loss] = lost_batch.dropped_events.as_slice() else
    {
        panic!("expected two loss entries for the session without recorded events");
    };
    assert_eq!(first_loss.context.frame(), loss_context.frame());
    assert_eq!(second_loss.context.frame(), loss_frame.frame());
    assert_eq!(first_loss.count + second_loss.count, 2);
}

#[test]
fn publishing_reports_closed_sessions()
{
    let session = create_session(ProfilingConfig::FULL);
    with_collector(|collector| collector.max_events = 1).unwrap();
    with_context(session_context(&session), ||
        {
            drop(scope(definition()));
            drop(scope(definition()));
        });
    let batch = flush();
    drop(session);

    let report = publish(batch);
    assert_eq!(report.unavailable_sessions, 1);
    assert_eq!(report.rejected_batches, 1);
    assert_eq!(report.rejected_events, 1);
    assert_eq!(report.collector_dropped_events, 1);
    assert_eq!(report.unattributed_dropped_events, 0);
}

fn cpu_event(event: &ProfileEvent) -> &CpuScopeEvent
{
    let EventKind::CpuScope(scope) = &event.kind;
    scope
}

#[test]
fn opens_and_closes_explicitly()
{
    let session  = create_session(ProfilingConfig::FULL);
    let _context = enter_context(session_context(&session));
    let guard    = scope(definition());
    assert!(guard.is_active());
    assert!(flush().events.is_empty());

    end(guard);
    let batch = flush();
    let [event] = batch.events.as_slice() else
    {
        panic!("expected exactly one event");
    };
    let event = cpu_event(event);
    assert_eq!(Some(event.scope), definition().id());
    assert_eq!(event.parent, None);
    assert!(event.start <= event.end);
    assert!(batch.dropped_events.is_empty());
}

#[test]
fn records_on_drop()
{
    let session  = create_session(ProfilingConfig::FULL);
    let _context = enter_context(session_context(&session));
    {
        let _guard = scope(definition());
    }
    assert_eq!(flush().events.len(), 1);
    assert!(flush().events.is_empty());
}

#[test]
fn links_child_to_parent_instance()
{
    let session           = create_session(ProfilingConfig::FULL);
    let _context          = enter_context(session_context(&session));
    let parent_definition = crate::scope_definition!("parent");
    let child_definition  = crate::scope_definition!("child");
    let parent            = scope(parent_definition);
    let child             = scope(child_definition);
    drop(child);
    drop(parent);

    let batch = flush();
    let [child, parent] = batch.events.as_slice() else
    {
        panic!("expected child and parent events");
    };
    let (child, parent) = (cpu_event(child), cpu_event(parent));
    assert_eq!(Some(child.scope), child_definition.id());
    assert_eq!(Some(parent.scope), parent_definition.id());
    assert_ne!(child.instance, parent.instance);
    assert_eq!(child.parent, Some(parent.instance));
    assert_eq!(parent.parent, None);
    assert!(parent.start <= child.start && child.end <= parent.end);
}

#[test]
fn recursion_reuses_definition_but_creates_distinct_instances()
{
    fn recurse(depth: usize)
    {
        let _guard = scope(definition());
        if depth > 1
        {
            recurse(depth - 1);
        }
    }

    let session = create_session(ProfilingConfig::FULL);
    with_context(session_context(&session), || recurse(3));
    let batch = flush();
    let [inner, middle, outer] = batch.events.as_slice() else
    {
        panic!("expected three recursive events");
    };
    let (inner, middle, outer) = (cpu_event(inner), cpu_event(middle), cpu_event(outer));
    assert_eq!(inner.scope, outer.scope);
    assert_eq!(middle.scope, outer.scope);
    assert_ne!(inner.instance, middle.instance);
    assert_ne!(inner.instance, outer.instance);
    assert_ne!(middle.instance, outer.instance);
    assert_eq!(inner.parent, Some(middle.instance));
    assert_eq!(middle.parent, Some(outer.instance));
    assert_eq!(outer.parent, None);
}

#[test]
fn isolates_session_hierarchies()
{
    let first         = create_session(ProfilingConfig::FULL);
    let second        = create_session(ProfilingConfig::FULL);
    let first_context = session_context(&first);
    let _context      = enter_context(first_context);
    let first_root    = scope(definition());
    with_context(session_context(&second), ||
        {
            let _second_root = scope(definition());
            with_context(first_context, || drop(scope(definition())));
        });
    drop(first_root);

    let batch = flush();
    let [first_child, second_root, first_root] = batch.events.as_slice() else
    {
        panic!("expected three events across the two sessions");
    };
    assert_eq!(first_child.context.session(), first.id());
    assert_eq!(first_root.context.session(), first.id());
    assert_eq!(second_root.context.session(), second.id());
    assert_eq!(
        cpu_event(first_child).parent,
        Some(cpu_event(first_root).instance)
    );
    assert_eq!(cpu_event(first_root).parent, None);
    assert_eq!(cpu_event(second_root).parent, None);
}

#[test]
fn isolates_frames_within_one_session()
{
    let session = create_session(ProfilingConfig::FULL);
    let first   = frame_context(&session);
    let second  = frame_context(&session);
    assert!(first.frame().is_some() && second.frame().is_some());
    assert_ne!(first.frame(), second.frame());
    let _context   = enter_context(first);
    let first_root = scope(definition());
    with_context(second, ||
        {
            let _second_root = scope(definition());
            with_context(first, || drop(scope(definition())));
        });
    drop(first_root);

    let batch = flush();
    let [first_child, second_root, first_root] = batch.events.as_slice() else
    {
        panic!("expected three events across the two frames");
    };
    assert_eq!(first_child.context.frame(), first.frame());
    assert_eq!(first_root.context.frame(), first.frame());
    assert_eq!(second_root.context.frame(), second.frame());
    assert_eq!(
        cpu_event(first_child).parent,
        Some(cpu_event(first_root).instance)
    );
    assert_eq!(cpu_event(first_root).parent, None);
    assert_eq!(cpu_event(second_root).parent, None);
}

#[test]
fn captures_context_when_opened()
{
    let opening_session = create_session(ProfilingConfig::FULL);
    let opening         = frame_context(&opening_session);
    let guard           = with_context(opening, || scope(definition()));
    let closing_session = create_session(ProfilingConfig::DISABLED);
    with_context(session_context(&closing_session), || drop(guard));

    let batch = flush();
    let [event] = batch.events.as_slice() else
    {
        panic!("expected the scope to close under a different context");
    };
    assert_eq!(event.context.session(), opening_session.id());
    assert_eq!(event.context.frame(), opening.frame());
    assert_eq!(event.context.config(), opening.config());
}

#[test]
fn closes_scopes_out_of_order()
{
    let session  = create_session(ProfilingConfig::FULL);
    let _context = enter_context(session_context(&session));
    let parent   = scope(definition());
    let child    = scope(definition());
    drop(parent);
    drop(scope(definition()));
    drop(child);
    drop(scope(definition()));

    let batch = flush();
    let [parent, grandchild, child, next_root] = batch.events.as_slice() else
    {
        panic!("expected four events in closing order");
    };
    let (parent, grandchild, child, next_root) = (
        cpu_event(parent),
        cpu_event(grandchild),
        cpu_event(child),
        cpu_event(next_root),
    );
    assert_eq!(parent.parent, None);
    assert_eq!(grandchild.parent, Some(child.instance));
    assert_eq!(child.parent, Some(parent.instance));
    assert_eq!(next_root.parent, None);
}

#[test]
fn removes_scope_even_when_collector_is_full()
{
    let session  = create_session(ProfilingConfig::FULL);
    let _context = enter_context(session_context(&session));
    let capacity = with_collector(|collector| collector.max_events).unwrap();
    let overflow = scope(definition());
    for _ in 0..capacity
    {
        drop(scope(definition()));
    }
    drop(overflow);

    let full = flush();
    assert_eq!(full.events.len(), capacity);
    let [dropped] = full.dropped_events.as_slice() else
    {
        panic!("expected one loss entry");
    };
    assert_eq!(dropped.context.session(), session.id());
    assert_eq!(dropped.count, 1);

    drop(scope(definition()));
    let recovered = flush();
    let [event] = recovered.events.as_slice() else
    {
        panic!("expected recording to resume after flushing");
    };
    assert_eq!(cpu_event(event).parent, None);
    assert!(recovered.dropped_events.is_empty());
}

#[test]
fn flushing_preserves_active_scopes()
{
    let session  = create_session(ProfilingConfig::FULL);
    let _context = enter_context(session_context(&session));
    let parent   = scope(definition());
    drop(scope(definition()));
    let first_batch = flush();
    drop(scope(definition()));
    drop(parent);
    let second_batch = flush();

    let [first_child] = first_batch.events.as_slice() else
    {
        panic!("expected only the first child before the parent closes");
    };
    let [second_child, parent] = second_batch.events.as_slice() else
    {
        panic!("expected the second child and its parent after flushing");
    };
    assert_eq!(first_batch.collector, second_batch.collector);
    assert_eq!(
        cpu_event(first_child).parent,
        Some(cpu_event(parent).instance)
    );
    assert_eq!(
        cpu_event(second_child).parent,
        Some(cpu_event(parent).instance)
    );
    assert_ne!(
        cpu_event(first_child).instance,
        cpu_event(second_child).instance
    );
}

#[cfg(panic = "unwind")]
#[test]
fn restores_context_and_scope_stack_after_unwinding()
{
    let session       = create_session(ProfilingConfig::FULL);
    let outer_context = session_context(&session);
    let inner_context = frame_context(&session);
    let context_guard = enter_context(outer_context);
    let parent        = scope(definition());
    let result = std::panic::catch_unwind(||
        {
            with_context(inner_context, ||
                {
                    super::cpu::measure(definition(), || panic!("test unwind"));
                });
        });
    assert!(result.is_err());
    let restored = current_context().expect("outer context should be restored");
    assert_eq!(restored.session(), outer_context.session());
    assert_eq!(restored.frame(), outer_context.frame());
    with_context(inner_context, || drop(scope(definition())));
    drop(scope(definition()));
    drop(parent);
    drop(context_guard);
    assert!(current_context().is_none());

    let batch = flush();
    let [unwound, next_in_frame, child, parent] = batch.events.as_slice() else
    {
        panic!("expected the unwound scope and three normally closed scopes");
    };
    assert_eq!(unwound.context.frame(), inner_context.frame());
    assert_eq!(cpu_event(unwound).parent, None);
    assert_eq!(cpu_event(next_in_frame).parent, None);
    assert_eq!(cpu_event(child).parent, Some(cpu_event(parent).instance));
}

#[test]
fn inactive_without_context()
{
    assert!(current_context().is_none());
    let definition = crate::scope_definition!("without context");
    let guard      = scope(definition);
    assert!(!guard.is_active());
    drop(guard);
    assert!(definition.id().is_none());
    assert!(flush().events.is_empty());
}

#[test]
fn inactive_when_cpu_profiling_is_disabled()
{
    let session = create_session(ProfilingConfig
        {
            cpu: false,
            ..ProfilingConfig::FULL
        });
    let _context   = enter_context(session_context(&session));
    let definition = crate::scope_definition!("CPU profiling disabled");
    let guard      = scope(definition);
    assert!(!guard.is_active());
    drop(guard);
    assert!(definition.id().is_none());
    assert!(flush().events.is_empty());
}

#[test]
fn cpu_scope_is_neither_send_nor_sync()
{
    // If a bound is satisfied, both implementations apply and inference is ambiguous.
    trait AmbiguousIfSend<A>
    {
        fn check()
        {
        }
    }
    impl<T> AmbiguousIfSend<()> for T
    {
    }
    impl<T: Send> AmbiguousIfSend<u8> for T
    {
    }
    let _ = <CpuScope as AmbiguousIfSend<_>>::check;

    trait AmbiguousIfSync<A>
    {
        fn check()
        {
        }
    }
    impl<T> AmbiguousIfSync<()> for T
    {
    }
    impl<T: Sync> AmbiguousIfSync<u8> for T
    {
    }
    let _ = <CpuScope as AmbiguousIfSync<_>>::check;
}

#[test]
fn session_to_collector_batch_through_profile_scope_macro()
{
    let session = create_session(ProfilingConfig::FULL);
    let context = frame_context(&session);
    with_context(context, ||
        {
            let guard = crate::profile_scope!("integration scope", "profiling tests");
            assert!(guard.is_active());
        });

    let batch: CollectorBatch = flush();
    let [event] = batch.events.as_slice() else
    {
        panic!("expected exactly one event from profile_scope!");
    };
    assert!(batch.dropped_events.is_empty());
    assert_eq!(event.context.session(), session.id());
    assert_eq!(event.context.frame(), context.frame());
    assert_eq!(event.context.config(), ProfilingConfig::FULL);
    let scope = cpu_event(event);
    assert_eq!(scope.parent, None);
    assert!(scope.start <= scope.end);
    let descriptor = scope_descriptor(scope.scope).expect("registered scope descriptor");
    assert_eq!(descriptor.name, "integration scope");
    assert_eq!(descriptor.category, "profiling tests");
    assert_eq!(descriptor.module, module_path!());
    assert_eq!(descriptor.file, file!());
}
