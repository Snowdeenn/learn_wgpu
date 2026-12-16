//! Fenêtre minimale : `cargo run -p velum --example minimal_window`.
//! Fermer la fenêtre pour quitter ; aucun asset externe n’est nécessaire.
use std::sync::Arc;
use velum::{RenderData, Scene, SceneRenderer, Velum};
use velum::backend::{pass::{self, PassError, PassTarget, RenderOperation}, renderer::Renderer};
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, EventLoop}, window::{Window, WindowId}};

struct Clear;
impl RenderOperation for Clear
{
    fn execute(&mut self, _: &mut velum::backend::pass::RenderPass<'_>, _: &mut RenderData) -> Result<(), PassError>
    {
        Ok(())
    }
}
#[derive(Default)]
struct App
{
    window:   Option<Arc<Window>>,
    renderer: Option<Renderer>,
    velum:    Velum,
    error:    Option<String>,
}
impl App
{
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl std::fmt::Display)
    {
        self.error = Some(error.to_string());
        event_loop.exit();
    }
}
impl ApplicationHandler for App
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop)
    {
        if self.window.is_some()
        {
            return;
        }
        let window = match event_loop.create_window(Window::default_attributes().with_title("Velum — première scène"))
        {
            Ok(window) => Arc::new(window),
            Err(error) =>
            {
                self.fail(event_loop, error);
                return;
            }
        };
        let renderer = match Renderer::new(window.clone(), &wgpu::DeviceDescriptor::default())
        {
            Ok(renderer) => renderer,
            Err(error) =>
            {
                self.fail(event_loop, error);
                return;
            }
        };
        let mut scene_renderer = SceneRenderer::new();
        scene_renderer.add_pass(pass::render(Some("Fond bleu"), PassTarget::Surface,
                wgpu::LoadOp::Clear(wgpu::Color
                    {
                        r: 0.1,
                        g: 0.3,
                        b: 0.6,
                        a: 1.0
                    }), Clear, true));
        let id = self
            .velum
            .add_scene(Scene
            {
                renderer: scene_renderer,
                data:     RenderData::new()
            });
        if let Err(error) = self.velum.activate(id)
        {
            self.fail(event_loop, error);
            return;
        }
        window.request_redraw();
        self.renderer = Some(renderer);
        self.window   = Some(window);
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent)
    {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else
        {
            return;
        };
        if window.id() != id
        {
            return;
        }
        match event
        {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) =>
            {
                renderer.resize(size);
                window.request_redraw();
            }
            WindowEvent::RedrawRequested =>
            {
                let size = window.inner_size();
                if size.width      == 0
                    || size.height == 0
                {
                    return;
                }
                // Sortir du scope libère la frame avant toute gestion d’erreur.
                let result = (|| -> Result<(), String>
                {
                    if let Some(mut frame) = renderer.begin_frame(window).map_err(str::to_owned)?
                    {
                        self.velum.render(&mut frame).map_err(|error| error.to_string())?;
                        frame.finish(false);
                    }
                    Ok(())
                })();
                if let Err(error) = result
                {
                    self.fail(event_loop, error);
                    return;
                }
                window.request_redraw();
            }
            _ =>
            {
            }
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>>
{
    let event_loop = EventLoop::new()?;
    let mut app    = App::default();
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.error
    {
        return Err(std::io::Error::other(error).into());
    }
    Ok(())
}
