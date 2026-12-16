pub mod instance;
pub mod render;
pub mod resources;
pub mod setup;

use super::{AppScene, SceneResult, resources::FrameTimings};
use crate::{
    api::Velum,
    backend,
    camera::{Camera2D, Camera2DController},
    core::{Input, Resources},
    debug::DebugManager,
    particle,
};
use resources::{CamBuffer, SceneRendering};
use winit::{event::{MouseScrollDelta, WindowEvent}, keyboard::PhysicalKey};

pub struct Scene2D
{
    controller: Camera2DController,
    input: Input,
}

impl Default for Scene2D
{
    fn default() -> Self
    {
        Self
        {
            controller: Camera2DController::new(250.0),
            input: Input::new(),
        }
    }
}

impl AppScene for Scene2D
{
    fn initialize(
        &mut self,
        context: &crate::backend::context::Context,
        resources: &mut Resources,
        format: wgpu::TextureFormat,
        resolution: [u32; 2],
    ) -> SceneResult
    {
        let mut velum = Velum::new();
        setup::initialize(context, &mut velum, resources, format, resolution);
        resources.insert(velum);
        Ok(())
    }

    fn update(&mut self, resources: &Resources, dt: f32, _resolution: [u32; 2])
    {
        {
            let rendering = resources.read_resource::<SceneRendering>();
            let mut velum = resources.write_resource::<Velum>();
            let scene     = velum.scene_mut(rendering.scene).unwrap();
            backend::sprite::run_animated(scene.data.get_mut(rendering.instances).unwrap(), dt);
        }
        let start = std::time::Instant::now();
        {
            let rendering = resources.read_resource::<SceneRendering>();
            let mut velum = resources.write_resource::<Velum>();
            let scene = velum.scene_mut(rendering.scene).unwrap();
            particle::update_effects(scene.data.get_mut(rendering.particles).unwrap(), dt);
        }
        resources
            .write_resource::<FrameTimings>()
            .simulation
            .record(start.elapsed());
        self.controller.update(&mut resources.write_resource::<Camera2D>(), &self.input, dt);
        self.input.end_frame();
    }

    fn window_event(&mut self, _resources: &Resources, event: &WindowEvent)
    {
        match event
        {
            WindowEvent::KeyboardInput { event, .. } =>
            {
                if let PhysicalKey::Code(key) = event.physical_key
                {
                    if event.state.is_pressed()
                    {
                        self.input.pressed(key);
                    }
                    else
                    {
                        self.input.released(key);
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } =>
            {
                if state.is_pressed()
                {
                    self.input.mouse_pressed(*button);
                }
                else
                {
                    self.input.mouse_release(*button);
                }
            }
            WindowEvent::CursorMoved { position, .. } =>
            {
                self.input.set_mouse_position(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } =>
            {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / 40.0,
                };
                self.input.add_scroll_delta(lines);
            }
            WindowEvent::Focused(false) => self.input = Input::new(),
            _ =>
            {
            }
        }
    }

    fn resize(&mut self, resources: &Resources, resolution: [u32; 2]) {
        if resolution.contains(&0) { return; }
        for target in &resources.read_resource::<SceneRendering>().window_targets {
            backend::target::resize(target, resolution[0], resolution[1]).expect("Unable to resize scene target");
        }
    }

    fn deactivate(&mut self, _resources: &Resources)
    {
        // Releases keys that could be lifted while the other scene is active.
        self.input = Input::new();
    }

    fn debug_panel(&mut self, debug: &DebugManager, resources: &Resources)
    {
        super::debug_panel::run(debug, resources);
    }

    fn render(
        &mut self,
        resources: &Resources,
        frame: &mut backend::renderer::Frame<'_>,
        scale_factor: f32,
    ) -> SceneResult
    {
        let resolution = frame.size_in_pixels();
        {
            let camera = resources.read_resource::<Camera2D>();
            let buffer = resources.read_resource::<CamBuffer>();
            backend::write(
                &**buffer,
                0,
                &[camera.get_view_proj(resolution[0] as f32, resolution[1] as f32)],
            );
        }
        render::prepare_text(frame.render_parts().0, resources, resolution, scale_factor)?;
        render::render(resources, frame)?;
        Ok(())
    }
}
