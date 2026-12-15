#[path = "2d/mod.rs"]
pub mod d2;
pub mod debug_panel;
#[path = "3d/mod.rs"]
pub mod d3;
mod manager;
pub mod resources;

pub use manager::{SceneKind, SceneManager};

use crate::{backend::renderer::Frame, core::Resources, debug::DebugManager};
use winit::event::{DeviceEvent, WindowEvent};

pub type SceneResult = Result<(), Box<dyn std::error::Error>>;

/// Application lifecycle. Each scene has its own persistent Resources.
/// Default hooks do nothing, allowing a scene to be connected before its renderer exists.
pub trait AppScene
{
    fn initialize(
        &mut self,
        context: &crate::backend::context::Context,
        resources: &mut Resources,
        format: wgpu::TextureFormat,
        resolution: [u32; 2]
    ) -> SceneResult;

    fn update(&mut self, _resources: &Resources, _dt: f32, _resolution: [u32; 2])
    {
    }
    fn window_event(&mut self, _resources: &Resources, _event: &WindowEvent)
    {
    }
    fn device_event(&mut self, _event: &DeviceEvent)
    {
    }
    fn mouse_look_active(&self) -> bool
    {
        false
    }
    fn resize(&mut self, _resources: &Resources, _resolution: [u32; 2])
    {
    }
    fn deactivate(&mut self, _resources: &Resources)
    {
    }
    fn debug_panel(&mut self, _debug: &DebugManager, _resources: &Resources)
    {
    }

    fn render(&mut self, _resources: &Resources, _frame: &mut Frame<'_>, _scale_factor: f32) -> SceneResult
    {
        Ok(())
    }
}
