mod events;
mod update;

use crate::{
    backend::renderer::Renderer, debug::DebugManager, scene::SceneManager,
};
use std::{sync::Arc, time::Instant};
use winit::window::Window;

#[derive(Default)]
pub struct App
{
    scenes:          SceneManager,
    window:          Option<Arc<Window>>,
    renderer:        Option<Renderer>,
    debug:           Option<DebugManager>,
    last_frame:      Option<Instant>,
    cursor_captured: bool,
}
