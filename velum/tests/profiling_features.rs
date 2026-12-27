#[test]
fn scope_definition_is_available_to_downstream_crates()
{
    let definition = velum::scope_definition!("external scope", "profiling tests");
    assert_eq!(definition.descriptor().name, "external scope");
    assert_eq!(definition.descriptor().category, "profiling tests");
}

#[cfg(feature = "profiling-cpu")]
#[test]
fn profile_scope_returns_a_cpu_scope()
{
    let guard = velum::profile_scope!("external scope");
    assert!(!guard.is_active());
}

#[cfg(not(feature = "profiling-cpu"))]
#[test]
fn profile_scope_is_a_no_op_without_the_feature()
{
    let evaluations = std::cell::Cell::new(0);
    let _argument = ||
    {
        evaluations.set(evaluations.get() + 1);
        "unused"
    };
    let _: () = velum::profile_scope!("disabled");
    let _: () = velum::profile_scope!(undefined_name(), undefined_category());
    let _: () = velum::profile_scope!(_argument(), _argument());
    assert_eq!(evaluations.get(), 0);
    assert!(
        velum::profiling::flush_current()
            .unwrap()
            .events()
            .is_empty()
    );
}

#[cfg(feature = "profiling-cpu")]
#[test]
fn early_returns_record_children_and_leave_no_active_scope()
{
    use velum::{
        profile_scope,
        profiling::{
            EventKind, ProfilingConfig, create_session, flush_current, session_context,
            with_context,
        },
    };

    fn fail(explicit_return: bool) -> Result<(), &'static str>
    {
        let _scope = profile_scope!("early return");
        if explicit_return
        {
            return Err("return");
        }
        Err("question mark")?;
        Ok(())
    }

    let session = create_session(ProfilingConfig::FULL);
    with_context(session_context(&session), ||
        {
            {
                let _parent = profile_scope!("parent");
                assert_eq!(fail(true), Err("return"));
                assert_eq!(fail(false), Err("question mark"));
            }
            drop(profile_scope!("new root"));
        });

    let batch = flush_current().unwrap();
    let [first, second, parent, next_root] = batch.events() else
    {
        panic!("expected both early-return scopes, their parent and the next root");
    };
    let EventKind::CpuScope(first)     = &first.kind;
    let EventKind::CpuScope(second)    = &second.kind;
    let EventKind::CpuScope(parent)    = &parent.kind;
    let EventKind::CpuScope(next_root) = &next_root.kind;
    assert_eq!(first.parent, Some(parent.instance));
    assert_eq!(second.parent, Some(parent.instance));
    assert_ne!(first.instance, second.instance);
    assert_eq!(parent.parent, None);
    assert_eq!(next_root.parent, None);
}

#[test]
fn frame_collection_respects_config_and_available_cpu_feature()
{
    use velum::profiling::{
        CollectionStatus, FrameError, ProfilingConfig, begin_frame, complete_cpu_collection,
        cpu_collection_status, create_session, end_frame, finalize_frame,
    };

    for config in [ProfilingConfig::DISABLED, ProfilingConfig::FULL]
    {
        let mut session = create_session(config);
        let frame       = begin_frame(&mut session).unwrap().frame().unwrap();
        let enabled     = cfg!(feature = "profiling-cpu") && config.cpu;
        let expected = if enabled
        {
            CollectionStatus::Pending
        }
        else
        {
            CollectionStatus::Disabled
        };
        assert_eq!(cpu_collection_status(&session, frame).unwrap(), expected);
        end_frame(&mut session, frame).unwrap();
        let expected = if enabled
        {
            assert_eq!(
                finalize_frame(&mut session, frame).unwrap_err(),
                FrameError::CpuCollectionPending
            );
            complete_cpu_collection(&mut session, frame).unwrap();
            CollectionStatus::Complete
        }
        else
        {
            CollectionStatus::Disabled
        };
        let profile = finalize_frame(&mut session, frame).unwrap();
        assert_eq!(profile.cpu.status, expected);
        assert!(profile.cpu.threads.is_empty());
    }
}

#[cfg(feature = "profiling")]
#[test]
fn context_profiling_can_be_configured_through_the_public_api()
{
    use velum::{
        backend::context::Context,
        profiling::{ProfilingConfig, configuration, configure, disable, enable},
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = Context::from_device(device, queue);
    let shared          = context.clone();
    assert_eq!(configuration(&context).unwrap(), None);

    let cpu_only = ProfilingConfig
    {
        cpu: true,
        ..ProfilingConfig::DISABLED
    };
    configure(&context, cpu_only).unwrap();
    assert_eq!(configuration(&shared).unwrap(), Some(cpu_only));

    enable(&shared).unwrap();
    assert_eq!(
        configuration(&context).unwrap(),
        Some(ProfilingConfig::FULL)
    );

    disable(&context).unwrap();
    assert_eq!(configuration(&shared).unwrap(), None);
}

#[cfg(feature = "profiling")]
#[test]
fn encoders_distinguish_standalone_and_frame_contexts()
{
    use velum::{
        backend::{context::Context, encoder::CommandEncoder, renderer::OffscreenFrame},
        profiling::enable,
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = Context::from_device(device, queue);
    let disabled        = CommandEncoder::new(&context, None);
    assert!(disabled.profiling_id().is_none());
    assert!(disabled.profiling_context().is_none());

    enable(&context).unwrap();
    let standalone         = CommandEncoder::new(&context, None);
    let standalone_context = standalone.profiling_context().unwrap();
    assert!(standalone_context.frame().is_none());

    let view            = profiling_test_view(&context);
    let mut frame       = OffscreenFrame::new(&context, view).unwrap();
    let frame_context   = frame.profiling_context().unwrap();
    let encoder         = frame.render_parts().0;
    let encoder_context = encoder.profiling_context().unwrap();
    assert_eq!(encoder_context.session(), standalone_context.session());
    assert_eq!(encoder_context.session(), frame_context.session());
    assert!(frame_context.frame().is_some());
    assert_eq!(encoder_context.frame(), frame_context.frame());
    assert!(standalone.profiling_id().is_some());
    assert!(encoder.profiling_id().is_some());
    assert_ne!(encoder.profiling_id(), standalone.profiling_id());
}

#[cfg(feature = "profiling")]
fn profiling_test_view(context: &velum::backend::context::Context) -> wgpu::TextureView
{
    context
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: None,
            size: wgpu::Extent3d
            {
                width:                 1,
                height:                1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage:           wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats:    &[],
        })
        .create_view(&Default::default())
}

#[cfg(feature = "profiling")]
#[test]
fn nested_contexts_restore_after_masking_and_errors()
{
    use velum::{
        backend::{context::Context, encoder::CommandEncoder, renderer::OffscreenFrame},
        profiling::{
            current_context, enable, enter_encoder_context, with_offscreen_frame,
            with_optional_context, with_session,
        },
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = Context::from_device(device, queue);
    let disabled        = CommandEncoder::new(&context, None);
    enable(&context).unwrap();
    let mut first  = OffscreenFrame::new(&context, profiling_test_view(&context)).unwrap();
    let mut second = OffscreenFrame::new(&context, profiling_test_view(&context)).unwrap();
    let first_id   = first.profiling_context().unwrap().frame().unwrap();
    let second_id  = second.profiling_context().unwrap().frame().unwrap();
    assert_ne!(first_id, second_id);

    with_session(&context, ||
        {
            let session = current_context().unwrap();
            assert!(session.frame().is_none());
            with_offscreen_frame(&mut first, |_|
                {
                    assert_eq!(current_context().unwrap().frame(), Some(first_id));
                    let result = with_offscreen_frame(&mut second, |frame|
                        {
                            assert_eq!(current_context().unwrap().frame(), Some(second_id));
                            let encoder = frame.render_parts().0;
                            with_optional_context(None, ||
                                {
                                    assert!(current_context().is_none());
                                    let _guard = enter_encoder_context(encoder);
                                    assert_eq!(current_context().unwrap().frame(), Some(second_id));
                                });
                            {
                                let _guard = enter_encoder_context(&disabled);
                                assert!(current_context().is_none());
                            }
                            assert_eq!(current_context().unwrap().frame(), Some(second_id));
                            Err::<(), _>("test error")
                        });
                    assert_eq!(result, Err("test error"));
                    assert_eq!(current_context().unwrap().frame(), Some(first_id));
                });
            let restored = current_context().unwrap();
            assert_eq!(restored.session(), session.session());
            assert!(restored.frame().is_none());
        });
    assert!(current_context().is_none());
}

#[cfg(feature = "profiling")]
#[test]
fn worker_only_inherits_a_context_when_explicitly_entered()
{
    use velum::{
        backend::{context::Context, renderer::OffscreenFrame},
        profiling::{current_context, enable, with_context, with_offscreen_frame},
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = Context::from_device(device, queue);
    enable(&context).unwrap();
    let mut frame = OffscreenFrame::new(&context, profiling_test_view(&context)).unwrap();
    with_offscreen_frame(&mut frame, |_|
        {
            let active = current_context().unwrap();
            std::thread::spawn(move ||
                {
                    assert!(current_context().is_none());
                    with_context(active, ||
                        {
                            let worker = current_context().unwrap();
                            assert_eq!(worker.session(), active.session());
                            assert_eq!(worker.frame(), active.frame());
                        });
                    assert!(current_context().is_none());
                })
                .join()
                .unwrap();
            assert_eq!(current_context().unwrap().frame(), active.frame());
        });
    assert!(current_context().is_none());
}

#[cfg(all(feature = "profiling", panic = "unwind"))]
#[test]
fn session_context_is_restored_after_a_frame_callback_panics()
{
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use velum::{
        backend::{context::Context, renderer::OffscreenFrame},
        profiling::{current_context, enable, with_offscreen_frame, with_session},
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = Context::from_device(device, queue);
    enable(&context).unwrap();
    let mut frame = OffscreenFrame::new(&context, profiling_test_view(&context)).unwrap();
    with_session(&context, ||
        {
            let session = current_context().unwrap().session();
            let result = catch_unwind(AssertUnwindSafe(||
                    {
                        with_offscreen_frame(&mut frame, |_|
                            {
                                assert!(current_context().unwrap().frame().is_some());
                                panic!("test unwind");
                            });
                    }));
            assert!(result.is_err());
            let restored = current_context().unwrap();
            assert_eq!(restored.session(), session);
            assert_eq!(restored.frame(), None);
        });
    assert!(current_context().is_none());
}

#[cfg(feature = "profiling-cpu")]
#[test]
fn scopes_from_nested_offscreen_frames_do_not_share_a_cpu_parent()
{
    use velum::{
        backend::{context::Context, renderer::OffscreenFrame},
        profiling::{EventKind, enable, flush_current, with_offscreen_frame},
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = Context::from_device(device, queue);
    enable(&context).unwrap();
    let mut first  = OffscreenFrame::new(&context, profiling_test_view(&context)).unwrap();
    let mut second = OffscreenFrame::new(&context, profiling_test_view(&context)).unwrap();
    with_offscreen_frame(&mut first, |_|
        {
            let _outer = velum::profile_scope!("outer frame");
            with_offscreen_frame(&mut second, |_|
                {
                    let _inner = velum::profile_scope!("nested frame");
                });
            drop(velum::profile_scope!("outer frame child"));
        });

    let batch = flush_current().unwrap();
    let [inner, child, outer] = batch.events() else
    {
        panic!("expected three scope events");
    };
    assert_eq!(
        inner.context.frame(),
        second.profiling_context().unwrap().frame()
    );
    assert_eq!(
        outer.context.frame(),
        first.profiling_context().unwrap().frame()
    );
    assert_eq!(child.context.frame(), outer.context.frame());
    let EventKind::CpuScope(inner) = &inner.kind;
    let EventKind::CpuScope(child) = &child.kind;
    let EventKind::CpuScope(outer) = &outer.kind;
    assert_eq!(inner.parent, None);
    assert_eq!(outer.parent, None);
    assert_eq!(child.parent, Some(outer.instance));
}

#[cfg(all(feature = "profiling", target_os = "windows"))]
#[test]
#[ignore = "Requires a windowing session and a GPU surface"]
#[allow(
    deprecated,
    reason = "The smoke test creates one window without running an event loop."
)]
fn window_frame_activates_and_restores_its_context() {
    use std::sync::Arc;
    use velum::{
        backend::{renderer::Renderer, report::FrameOutcome},
        profiling::{
            complete_profiled_frame_cpu, current_context, enable, take_completed_profiles,
            with_frame, with_session,
        },
    };
    use winit::{
        event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows, window::Window,
    };

    let event_loop = EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(
        event_loop
            .create_window(Window::default_attributes().with_visible(false))
            .unwrap(),
    );
    let renderer = Renderer::new(window.clone(), &Default::default()).unwrap();
    enable(renderer.context()).unwrap();
    let mut frame = renderer
        .begin_frame(&window)
        .unwrap()
        .expect("window surface frame");
    let expected = frame.profiling_context().unwrap();
    with_session(renderer.context(), || {
        assert_eq!(current_context().unwrap().frame(), None);
        with_frame(&mut frame, |_| {
            let active = current_context().unwrap();
            assert_eq!(active.session(), expected.session());
            assert_eq!(active.frame(), expected.frame());
        });
        assert_eq!(current_context().unwrap().frame(), None);
    });
    assert!(current_context().is_none());
    #[cfg(feature = "profiling-gpu")]
    frame.render(|_| {});
    frame.finish(false);
    if cfg!(feature = "profiling-cpu") {
        complete_profiled_frame_cpu(renderer.context(), expected.frame().unwrap()).unwrap();
    }
    #[cfg(feature = "profiling-gpu")]
    renderer
        .context()
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        })
        .unwrap();
    let profiles = take_completed_profiles(renderer.context()).unwrap();
    #[cfg(feature = "profiling-gpu")]
    if velum::profiling::gpu::device_capabilities(renderer.context()).timestamp_queries {
        assert_eq!(profiles[0].gpu.encoders[0].scopes.len(), 1);
    }
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].frame, expected.frame().unwrap());
    assert_eq!(profiles[0].outcome, FrameOutcome::Submitted);
    #[cfg(feature = "profiling-cpu")]
    assert_eq!(profiles[0].cpu.threads[0].scopes.len(), 3); // Finish, submit and present.
}

#[cfg(feature = "profiling-cpu")]
#[test]
fn submitted_and_abandoned_frames_keep_their_own_outcome_and_wait_for_cpu_producers()
{
    use velum::{
        backend::{context::Context, renderer::OffscreenFrame, report::FrameOutcome},
        profiling::{
            CollectionStatus, collect_profiled, complete_profiled_frame_cpu, enable,
            pending_profiled_frames, publish_current, take_completed_profiles, with_context,
            with_offscreen_frame,
        },
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = Context::from_device(device, queue);
    enable(&gpu).unwrap();
    let mut abandoned = OffscreenFrame::new(&gpu, profiling_test_view(&gpu)).unwrap();
    let mut submitted = OffscreenFrame::new(&gpu, profiling_test_view(&gpu)).unwrap();
    let a             = abandoned.profiling_context().unwrap();
    let b             = submitted.profiling_context().unwrap();
    let a_id          = a.frame().unwrap();
    let b_id          = b.frame().unwrap();
    with_offscreen_frame(&mut abandoned, |_| drop(velum::profile_scope!("abandoned")));
    with_offscreen_frame(&mut submitted, |_| drop(velum::profile_scope!("submitted")));
    submitted.finish();
    assert_eq!(pending_profiled_frames(&gpu).unwrap(), [b_id]);
    drop(abandoned);
    let pending = pending_profiled_frames(&gpu).unwrap();
    assert_eq!(pending.len(), 2);
    assert!(pending.contains(&a_id) && pending.contains(&b_id));
    assert!(take_completed_profiles(&gpu).unwrap().is_empty());
    // Two application scopes plus encoder.finish and queue.submit.
    assert_eq!(collect_profiled(&gpu).unwrap().frame_events, 4);
    assert_eq!(collect_profiled(&gpu).unwrap().frame_events, 0);
    assert!(take_completed_profiles(&gpu).unwrap().is_empty());

    std::thread::spawn(move ||
        {
            with_context(b, || drop(velum::profile_scope!("worker")));
            assert_eq!(publish_current().unwrap().published_events, 1);
        })
        .join()
        .unwrap();
    assert_eq!(
        complete_profiled_frame_cpu(&gpu, b_id)
            .unwrap()
            .frame_events,
        1
    );
    complete_profiled_frame_cpu(&gpu, a_id).unwrap();
    assert!(complete_profiled_frame_cpu(&gpu, b_id).is_err());
    assert!(pending_profiled_frames(&gpu).unwrap().is_empty());

    let profiles = take_completed_profiles(&gpu).unwrap();
    let [submitted, abandoned] = profiles.as_slice() else
    {
        panic!("expected exactly two finalized profiles");
    };
    assert_eq!(
        (submitted.frame, submitted.outcome),
        (b_id, FrameOutcome::Submitted)
    );
    assert_eq!(
        (abandoned.frame, abandoned.outcome),
        (a_id, FrameOutcome::Abandoned)
    );
    assert_eq!(submitted.cpu.status, CollectionStatus::Complete);
    assert_eq!(submitted.cpu.threads.len(), 2);
    assert_eq!(abandoned.cpu.threads[0].scopes.len(), 1);
    assert!(take_completed_profiles(&gpu).unwrap().is_empty());
    with_context(b, || drop(velum::profile_scope!("late")));
    publish_current().unwrap();
    assert_eq!(collect_profiled(&gpu).unwrap().late_events, 1);
    assert!(pending_profiled_frames(&gpu).unwrap().is_empty());
}

#[cfg(feature = "profiling-cpu")]
#[test]
fn session_event_retrieval_collects_publications_and_preserves_pending_frame_events()
{
    use velum::{
        backend::{context::Context, renderer::OffscreenFrame},
        profiling::{
            complete_profiled_frame_cpu, enable, flush_current, pending_profiled_frames, publish,
            take_completed_frames, take_session_events, with_offscreen_frame, with_session,
        },
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = Context::from_device(device, queue);
    assert!(take_session_events(&context).unwrap().is_empty());
    enable(&context).unwrap();
    let mut frame = OffscreenFrame::new(&context, profiling_test_view(&context)).unwrap();
    let frame_id  = frame.profiling_context().unwrap().frame().unwrap();
    with_offscreen_frame(&mut frame, |_|
        {
            let _frame_scope = velum::profile_scope!("frame scope");
            with_session(&context, || drop(velum::profile_scope!("session scope")));
        });

    let batch     = flush_current().unwrap();
    let collector = batch.collector();
    assert_eq!(publish(batch).published_events, 2);
    drop(frame);

    let events = take_session_events(&context).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].collector, collector);
    assert_eq!(events[0].event.parent, None);
    assert!(take_session_events(&context).unwrap().is_empty());
    assert_eq!(pending_profiled_frames(&context).unwrap(), [frame_id]);
    assert!(take_completed_frames(&context).unwrap().is_empty());

    complete_profiled_frame_cpu(&context, frame_id).unwrap();
    let profiles = take_completed_frames(&context).unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].cpu.threads[0].collector, collector);
    assert_eq!(profiles[0].cpu.threads[0].scopes.len(), 1);
    assert_ne!(
        profiles[0].cpu.threads[0].scopes[0].instance,
        events[0].event.instance
    );
}

#[cfg(feature = "profiling-cpu")]
#[test]
fn failed_render_keeps_closed_scopes_and_a_recoverable_abandoned_frame()
{
    use velum::{
        backend::{context::Context, pass, renderer::OffscreenFrame, report::FrameOutcome},
        profiling::{
            complete_profiled_frame_cpu, enable, pending_profiled_frames, take_completed_profiles,
        },
    };

    velum::define_render_operation! {
        Fail {}
        execute(_this, _pass, _data) {
            let _guard = velum::profile_scope!("failing operation");
            Err(pass::PassError::MissingInstances)
        }
    }

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = Context::from_device(device, queue);
    enable(&gpu).unwrap();
    let mut renderer = velum::SceneRenderer::new();
    renderer.add_pass(pass::render(
            Some("failing pass"),
            pass::PassTarget::Surface,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            FailOperation
            {
            },
        ));
    {
        let mut frame = OffscreenFrame::new(&gpu, profiling_test_view(&gpu)).unwrap();
        assert!(
            frame
                .execute(&mut renderer, &mut velum::RenderData::new())
                .is_err()
        );
    }
    let pending = pending_profiled_frames(&gpu).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(
        complete_profiled_frame_cpu(&gpu, pending[0])
            .unwrap()
            .frame_events,
        5
    );
    let profiles = take_completed_profiles(&gpu).unwrap();
    assert_eq!(profiles[0].outcome, FrameOutcome::Abandoned);
    let scopes = &profiles[0].cpu.threads[0].scopes;
    assert_eq!(scopes.len(), 5);
    assert_eq!(scopes[3].parent, Some(scopes[2].instance));
    assert_eq!(scopes[4].parent, Some(scopes[3].instance));
}

#[cfg(all(feature = "profiling", panic = "unwind"))]
#[test]
fn drop_during_unwind_finalizes_cpu_disabled_frames_once()
{
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use velum::{
        backend::{context::Context, renderer::OffscreenFrame, report::FrameOutcome},
        profiling::{
            CollectionStatus, ProfilingConfig, configure, pending_profiled_frames,
            take_completed_profiles,
        },
    };

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = Context::from_device(device, queue);
    configure(
        &gpu,
        ProfilingConfig
        {
            metrics: true,
            ..ProfilingConfig::DISABLED
        },
    )
        .unwrap();
    let result = catch_unwind(AssertUnwindSafe(||
            {
                let _frame = OffscreenFrame::new(&gpu, profiling_test_view(&gpu)).unwrap();
                panic!("render unwind");
            }));
    assert_eq!(
        result.unwrap_err().downcast_ref::<&str>(),
        Some(&"render unwind")
    );
    let profiles = take_completed_profiles(&gpu).unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].cpu.status, CollectionStatus::Disabled);
    assert_eq!(profiles[0].outcome, FrameOutcome::Abandoned);
    assert!(pending_profiled_frames(&gpu).unwrap().is_empty());
}
#[cfg(feature = "profiling-metrics")]
#[test]
fn native_metrics_follow_updates_contexts_and_abandonment()
{
    use velum::{
        backend::{
            buffer::{self, BufferAllocator},
            context::Context,
            encoder::CommandEncoder,
            renderer::OffscreenFrame,
            report,
        },
        profiling::{metrics::*, *},
    };
    let make = ||
    {
        let (d, q) = wgpu::Device::noop(&Default::default());
        Context::from_device(d, q)
    };
    let a      = make();
    let b      = make();
    let first  = BufferAllocator::new(&a);
    let second = BufferAllocator::new(&a);
    let x      = buffer::storage::<u32>(&first, 4).unwrap();
    let y      = buffer::storage::<u32>(&second, 8).unwrap();
    let config = ProfilingConfig
    {
        metrics: true,
        ..ProfilingConfig::DISABLED
    };
    configure(&a, config).unwrap();
    configure(&b, config).unwrap();
    let m = builtin::catalog().unwrap();
    with_session(&b, || buffer::try_write(&x, 0, &[42u32]).unwrap());
    publish_current();
    collect_profiled(&b).unwrap();
    assert_eq!(
        context_snapshot(&b).unwrap().exact_counter(m.buffer_bytes),
        Some(bytes(0))
    );
    let start = context_snapshot(&a).unwrap();
    assert_eq!(
        start.gauge(m.active_allocations).value().unwrap().value(),
        2
    );
    assert_eq!(start.gauge(m.logical_bytes).value().unwrap().value(), 48);
    assert_eq!(start.counter(m.allocations).value().value(), 0);
    assert_eq!(
        context_snapshot(&b)
            .unwrap()
            .gauge(m.active_allocations)
            .value()
            .unwrap()
            .value(),
        0
    );
    for _ in 0..2
    {
        with_session(&a, || buffer::try_write(&x, 0, &[1u32, 2]).unwrap())
    }
    let mut frame = OffscreenFrame::new(&a, profiling_test_view(&a)).unwrap();
    let sibling   = CommandEncoder::for_frame(frame.render_parts().0, None);
    {
        let _guard = enter_encoder_context(&sibling);
        report::record_instance_upload(&a, 2, 32);
    }
    drop(sibling);
    with_offscreen_frame(&mut frame, |_| report::record_dispatch());
    frame.finish();
    let profile = pop_completed_frame(&a).unwrap().unwrap().metrics.unwrap();
    let now     = context_snapshot(&a).unwrap();
    let period  = delta(&start, &now).unwrap();
    assert_eq!(profile.counter(m.buffer_bytes).value().value(), 0);
    assert_eq!(period.counter(m.buffer_bytes).value().value(), 16);
    assert_eq!(period.counter(m.instance_bytes).value().value(), 32);
    assert_eq!(profile.counter(m.instance_bytes).value().value(), 32);
    assert_eq!(profile.counter(m.dispatches).value().value(), 1);
    assert_eq!(period.histogram(m.buffer_sizes).unwrap().count, 2);
    drop(y);
    drop(OffscreenFrame::new(&a, profiling_test_view(&a)).unwrap());
    let abandoned = pop_completed_frame(&a).unwrap().unwrap();
    assert_eq!(abandoned.outcome, report::FrameOutcome::Abandoned);
    assert_eq!(
        abandoned
            .metrics
            .unwrap()
            .counter(m.buffer_writes)
            .value()
            .value(),
        0
    );
    assert_eq!(
        context_snapshot(&a)
            .unwrap()
            .gauge(m.active_allocations)
            .value()
            .unwrap()
            .value(),
        1
    );
    disable(&a).unwrap();
    assert!(context_snapshot(&a).is_none());
    configure(&a, config).unwrap();
    let fresh = context_snapshot(&a).unwrap();
    assert_ne!(fresh.session(), start.session());
    assert_eq!(fresh.counter(m.buffer_bytes).value().value(), 0);
}
