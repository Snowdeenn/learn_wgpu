use super::App;
use crate::{
    backend::renderer::{Frame, Renderer},
    debug::DebugManager,
    scene::{SceneKind, resources::FrameTimings},
};
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, WindowAttributes, WindowId},
};

#[cfg(feature = "profiling-cpu")]
fn complete_cpu_profile(context: &crate::backend::context::Context, frame: Option<crate::profiling::FrameId>)
{
    if let Some(frame) = frame
        && let Err(error) = crate::profiling::complete_profiled_frame_cpu(context, frame)
    {
        tracing::warn!(?error, ?frame, "CPU profile finalization failed");
    }
}

#[cfg(any(feature = "profiling-cpu", feature = "profiling-gpu", feature="profiling-metrics"))]
fn update_timings(context: &crate::backend::context::Context, timings: &mut FrameTimings)
{
    use crate::profiling::take_completed_frames;
    #[cfg(feature = "profiling-cpu")]
    use crate::profiling::{scope_descriptor, take_session_events};
    #[cfg(feature = "profiling-cpu")]
    use std::time::Duration;

    #[cfg(feature="profiling-metrics")]
    {
        use crate::profiling::metrics::{context_snapshot,delta};
        let now=context_snapshot(context);
        timings.period           =timings.previous_metrics.as_ref().zip(now.as_ref()).and_then(|(a,b)|delta(a,b).ok());
        timings.previous_metrics =now;
    }
    match take_completed_frames(context)
    {
        Ok(profiles) =>
        {
            if let Some(profile) = profiles.into_iter().last()
            {
                timings.profile = Some(profile);
            }
        }
        Err(error) => tracing::warn!(?error, "Profile retrieval failed"),
    }

    #[cfg(feature = "profiling-cpu")]
    match take_session_events(context)
    {
        Ok(events) =>
        {
            timings.particle_update = events
                .into_iter()
                .filter(|entry|
                {
                    scope_descriptor(entry.event.scope).is_some_and(|scope| scope.name == "particles.update")
                })
                .map(|entry|
                {
                    Duration::from_nanos(entry.event.end.as_nanos().saturating_sub(entry.event.start.as_nanos()))
                })
                .reduce(Duration::saturating_add);
        }
        Err(error) => tracing::warn!(?error, "Session profiling event retrieval failed"),
    }
}

impl ApplicationHandler for App
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop)
    {
        self.last_frame = None;
        if self.window.is_some()
        {
            return;
        }
        let attributes = WindowAttributes::default()
            .with_title("Learn Wgpu")
            .with_resizable(true);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .expect("Impossible de creer la fenetre"),
        );
        let renderer = match Renderer::new(window.clone(), &wgpu::DeviceDescriptor::default())
        {
            Ok(renderer) => renderer,
            Err(error) =>
            {
                tracing::error!("Renderer initialization failed: {error}");
                event_loop.exit();
                return;
            }
        };
        let context = renderer.context();
        #[cfg(any(feature = "profiling-cpu", feature = "profiling-gpu", feature="profiling-metrics"))]
        if let Err(error) = crate::profiling::configure(
            context,
            crate::profiling::ProfilingConfig
            {
                cpu: cfg!(feature = "profiling-cpu"),
                gpu: if cfg!(feature = "profiling-gpu")
                {
                    crate::profiling::ProfilingConfig::FULL.gpu
                }
                else
                {
                    Default::default()
                },
                metrics: cfg!(feature="profiling-metrics"),
            },
        )
        {
            tracing::warn!(?error, "Profiling configuration failed");
        }
        let debug = DebugManager::init(context, &window, renderer.conf.format);
        let result = self
            .scenes
            .select(
            context,
            SceneKind::D2,
            renderer.conf.format,
            [renderer.conf.width, renderer.conf.height],
        );
        if let Err(error) = result
        {
            tracing::error!("Scene initialization failed: {error}");
            event_loop.exit();
            return;
        }
        self.window   = Some(window);
        self.renderer = Some(renderer);
        self.debug    = Some(debug);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, event: WindowEvent)
    {
        let Some(window) = self.window.as_ref() else
        {
            return;
        };
        if window.id() != window_id
        {
            return;
        }
        let Some(debug) = self.debug.as_mut() else
        {
            return;
        };
        let consumed = debug.handle_event(window, &event);

        match event
        {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) =>
            {
                if size.width      == 0
                    || size.height == 0
                {
                    return;
                }
                let Some(renderer) = self.renderer.as_mut() else
                {
                    return;
                };
                let _ = renderer.resize(size);
                self.scenes.resize([size.width, size.height]);
            }
            WindowEvent::KeyboardInput { ref event, .. }
                if event.state.is_pressed()
                   && !event.repeat
                   && matches!(event.physical_key, PhysicalKey::Code(KeyCode::F1 | KeyCode::F2)) =>
            {
                let selected = if event.physical_key == PhysicalKey::Code(KeyCode::F1)
                {
                    SceneKind::D2
                }
                else
                {
                    SceneKind::D3
                };
                if selected != self.scenes.selected()
                {
                    let Some(renderer) = self.renderer.as_ref() else
                    {
                        return;
                    };
                    let size = window.inner_size();
                    if let Err(error) = self
                        .scenes
                        .select(
                        renderer.context(),
                        selected,
                        renderer.conf.format,
                        [size.width.max(1), size.height.max(1)],
                    )
                    {
                        tracing::error!("Scene selection failed: {error}");
                        event_loop.exit();
                        return;
                    }
                    self.last_frame = None;
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested =>
            {
                let size = window.inner_size();
                if size.width      == 0
                    || size.height == 0
                {
                    return;
                }
                let Some(renderer) = self.renderer.as_ref() else
                {
                    return;
                };
                let acquire_start   = std::time::Instant::now();
                let acquired        = renderer.begin_frame(window);
                let acquire_elapsed = acquire_start.elapsed();
                match acquired
                {
                    Ok(Some(mut frame)) =>
                    {
                        #[cfg(feature = "profiling-cpu")]
                        let profile_id = frame.profiling_context().and_then(|context| context.frame());
                        debug.begin_frame(window);
                        let selected       = self.scenes.selector(debug);
                        let size_in_pixels = frame.size_in_pixels();
                        if selected != self.scenes.selected()
                        {
                            if let Err(error) =
                                self
                                    .scenes
                                    .select(renderer.context(), selected, renderer.conf.format, size_in_pixels)
                            {
                                tracing::error!("Scene selection failed: {error}");
                                #[cfg(feature = "profiling-cpu")]
                                {
                                    drop(frame);
                                    complete_cpu_profile(renderer.context(), profile_id);
                                }
                                event_loop.exit();
                                return;
                            }
                            self.last_frame = None;
                        }

                        let slot = self.scenes.active_mut();
                        slot
                            .resources
                            .write_resource::<FrameTimings>()
                            .surface_acquire
                            .record(acquire_elapsed);
                        crate::scene::debug_panel::metrics_panel(debug, &slot.resources);
                        slot.scene.debug_panel(debug, &slot.resources);
                        // The host supplies a clean background even when a scene has no renderer yet.
                        clear_surface(&mut frame);

                        let scale_factor = window.scale_factor() as f32;
                        let mut render = |frame: &mut crate::backend::renderer::Frame<'_>|
                        {
                            slot.scene.render(&slot.resources, frame, scale_factor)
                        };
                        #[cfg(feature = "profiling")]
                        let result = crate::profiling::with_frame(&mut frame, &mut render);
                        #[cfg(not(feature = "profiling"))]
                        let result = render(&mut frame);
                        if let Err(error) = result
                        {
                            tracing::error!("Scene rendering failed: {error}");
                            #[cfg(feature = "profiling-cpu")]
                            {
                                drop(frame);
                                complete_cpu_profile(renderer.context(), profile_id);
                            }
                            event_loop.exit();
                            return;
                        }
                        {
                            let (encoder, view) = frame.render_parts();
                            #[cfg(feature = "profiling")]
                            let _guard = crate::profiling::enter_encoder_context(encoder);
                            debug.flush_into(window, encoder, view, size_in_pixels);
                        }
                        let measure_wait = slot.resources.read_resource::<FrameTimings>().measure_gpu_wait;
                        let wait         = frame.finish(measure_wait);
                        #[cfg(feature = "profiling-cpu")]
                        complete_cpu_profile(renderer.context(), profile_id);
                        let mut timings = slot.resources.write_resource::<FrameTimings>();
                        #[cfg(any(feature = "profiling-cpu", feature = "profiling-gpu", feature="profiling-metrics"))]
                        update_timings(renderer.context(), &mut timings);
                        let report = crate::backend::report::snapshot();
                        timings.statistics = report.statistics;
                        if let Some(wait) = wait
                        {
                            timings.gpu_wait.record(wait);
                        }
                        else if measure_wait
                        {
                            timings.measure_gpu_wait = false;
                            eprintln!("Mesure d'attente GPU indisponible : poll a echoue");
                        }
                    }
                    Ok(None) =>
                    {
                    }
                    Err(error) =>
                    {
                        eprintln!("{error}");
                        event_loop.exit();
                    }
                }
            }
            _ =>
            {
                // Always forward releases so a key pressed before interacting with egui cannot stay held.
                let release = matches!(&event,
                    WindowEvent::KeyboardInput { event, .. } if !event.state.is_pressed())
                              || matches!(&event, WindowEvent::MouseInput { state, .. } if !state.is_pressed());
                if !consumed
                    || release
                    || matches!(&event, WindowEvent::Focused(false))
                {
                    let slot = self.scenes.active_mut();
                    slot.scene.window_event(&slot.resources, &event);
                }
            }
        }
        let requested = self.scenes.active_mut().scene.mouse_look_active();
        if requested != self.cursor_captured
        {
            if requested
            {
                let result = window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
                if result.is_ok()
                {
                    window.set_cursor_visible(false);
                    self.cursor_captured = true;
                }
            }
            else
            {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                window.set_cursor_visible(true);
                self.cursor_captured = false;
            }
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device_id: DeviceId, event: DeviceEvent)
    {
        if self.cursor_captured
        {
            self.scenes.active_mut().scene.device_event(&event);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop)
    {
        self.update();
    }
}

fn clear_surface(frame: &mut Frame<'_>)
{
    let (encoder, view) = frame.render_parts();
    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor
        {
            label: Some("Scene background"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment
                {
                    view,
                    depth_slice:    None,
                    resolve_target: None,
                    ops: wgpu::Operations
                    {
                        load:  wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
            ..Default::default()
        });
}

#[cfg(all(test, windows, feature = "profiling-gpu"))]
#[test]
#[ignore = "Requires a window surface and timestamp queries"]
#[allow(deprecated, reason = "The smoke test creates a hidden window without an event loop.")]
fn profiled_demo_scenes()
{
    use crate::{profiling, scene::SceneManager};
    use winit::{event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows, window::Window};

    let event_loop = EventLoop::builder().with_any_thread(true).build().unwrap();
    let window = Arc::new(event_loop.create_window(Window::default_attributes().with_visible(false)).unwrap());
    let renderer = Renderer::new(window.clone(), &Default::default()).unwrap();
    let context = renderer.context();
    if !profiling::gpu::device_capabilities(context).timestamp_queries
    {
        eprintln!("SKIP timestamp queries unavailable");
        return;
    }
    profiling::enable(context).unwrap();
    let size = [renderer.conf.width, renderer.conf.height];
    let mut debug = DebugManager::init(context, &window, renderer.conf.format);
    let mut scenes = SceneManager::default();
    for kind in [SceneKind::D2, SceneKind::D3]
    {
        scenes.select(context, kind, renderer.conf.format, size).unwrap();
        let slot = scenes.active_mut();
        for _ in 0..2
        {
            slot.scene.update(&slot.resources, 1.0 / 60.0, size);
            let mut frame = renderer.begin_frame(&window).unwrap().unwrap();
            let id = frame.profiling_context().unwrap().frame().unwrap();
            debug.begin_frame(&window);
            crate::scene::debug_panel::metrics_panel(&debug, &slot.resources);
            slot.scene.debug_panel(&debug, &slot.resources);
            clear_surface(&mut frame);
            profiling::with_frame(&mut frame, |f| slot.scene.render(&slot.resources, f, window.scale_factor() as f32)).unwrap();
            let (encoder, view) = frame.render_parts();
            debug.flush_into(&window, encoder, view, size);
            frame.finish(false);
            #[cfg(feature = "profiling-cpu")]
            profiling::complete_profiled_frame_cpu(context, id).unwrap();
            context.device().poll(wgpu::PollType::Wait {
                submission_index: None, timeout: Some(std::time::Duration::from_secs(10)),
            }).unwrap();
            let mut timings = slot.resources.write_resource::<FrameTimings>();
            update_timings(context, &mut timings);
            let profile = timings.profile.as_ref().unwrap();
            assert_eq!(profile.frame, id);
            assert_eq!(profile.gpu.status, profiling::gpu::GpuFrameStatus::Complete);
            let scopes = &profile.gpu.encoders[0].scopes;
            eprintln!("{kind:?} passes {:?}", scopes.iter().map(|s| &s.name).collect::<Vec<_>>());
            let expected: &[&str] = match kind
            {
                SceneKind::D2 => &["Particles", "Blur horizontal", "Blur vertical", "Particle composition", "Present"],
                SceneKind::D3 => &["Cube Pass"],
            };
            for &label in expected
            {
                assert!(scopes.iter().any(|scope| scope.name == label && scope.duration.is_some()));
            }
            assert_eq!(scopes.iter().filter(|s| s.name == "Debug RenderPass").count(), 1);
        }
    }
}
