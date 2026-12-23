use winit::event_loop::{ControlFlow, EventLoop};

mod app;
use velum::{api, backend, camera, core, effects, geometry, particle};
pub use velum::{bind_group, pipeline_context, unique_resource};
pub use velum::{create_marker, define_compute_operation, define_render_operation};
pub use velum::{profile_scope, profiling, scope_definition};
mod debug;
mod scene;


fn main() -> Result<(), Box<dyn std::error::Error>>
{
    env_logger::init();

    // Packaged builds keep their assets beside the executable. Cargo runs
    // continue to use the assets in the working directory.
    let executable = std::env::current_exe()?;
    if let Some(directory) = executable.parent()
    {
        if directory.join("assets").is_dir()
        {
            std::env::set_current_dir(directory)?;
        }
    }

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = app::App::default();
    event_loop.run_app(&mut app)?;

    Ok(())
}
