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
        let window = Arc::new(event_loop.create_window(attributes).expect("Impossible de creer la fenetre"));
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
        let debug = DebugManager::init(renderer.context(), &window, renderer.conf.format);
        if let Err(error) = self
            .scenes
            .select(
            renderer.context(), SceneKind::D2, renderer.conf.format, [renderer.conf.width, renderer.conf.height],
        )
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
                renderer.resize(size);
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
                        renderer.context(), selected, renderer.conf.format, [size.width.max(1), size.height.max(1)],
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
                        crate::backend::metrics::reset();
                        debug.begin_frame(window);
                        let selected       = self.scenes.selector(debug);
                        let size_in_pixels = frame.size_in_pixels();
                        if selected != self.scenes.selected()
                        {
                            if let Err(error) = self
                                .scenes
                                .select(renderer.context(), selected, renderer.conf.format, size_in_pixels)
                            {
                                tracing::error!("Scene selection failed: {error}");
                                event_loop.exit();
                                return;
                            }
                            self.last_frame = None;
                        }

                        let slot = self.scenes.active_mut();
                        slot.resources.write_resource::<FrameTimings>().surface_acquire.record(acquire_elapsed);
                        slot.scene.debug_panel(debug, &slot.resources);
                        // The host supplies a clean background even when a scene has no renderer yet.
                        clear_surface(&mut frame);
                        if let Err(error) = slot.scene.render(&slot.resources, &mut frame, window.scale_factor() as f32)
                        {
                            tracing::error!("Scene rendering failed: {error}");
                            event_loop.exit();
                            return;
                        }

                        let (encoder, view) = frame.render_parts();
                        debug.flush_into(window, encoder.encoder_mut(), view, size_in_pixels);
                        let measure_wait      = slot.resources.read_resource::<FrameTimings>().measure_gpu_wait;
                        let wait              = frame.finish(measure_wait);
                        let (slots, reserved) = crate::backend::instances::memory_stats();
                        let mut timings       = slot.resources.write_resource::<FrameTimings>();
                        timings.render = crate::backend::metrics::snapshot();
                        if let Some(gpu) = crate::backend::report::snapshot()
                            .completed_gpu_frames
                            .into_iter()
                            .max_by_key(|frame| frame.frame_id)
                        {
                            if timings.gpu.as_ref().is_none_or(|previous| previous.frame_id < gpu.frame_id)
                            {
                                timings.gpu = Some(gpu);
                            }
                        }
                        timings.instance_slots          = slots;
                        timings.instance_reserved_bytes = reserved;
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
    let _pass = encoder
        .encoder_mut()
        .begin_render_pass(&wgpu::RenderPassDescriptor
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
