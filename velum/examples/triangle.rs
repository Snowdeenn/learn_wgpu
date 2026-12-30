//! cargo run -p velum --example triangle

use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

// Façade locale pour essayer les chemins proposés.
mod gpu
{
    pub use velum::backend::pipeline::{bind as bind_pipeline, create_render as create_pipeline, PipelineDescriptor};
    pub use velum::backend::shader::from_wgsl as create_shader;
    pub use velum::backend::RenderPipeline as Pipeline;
}

mod render
{
    pub use velum::backend::pass::{
        render as create_pass, PassError, PassList, PassTarget, RenderOperation, RenderPass as Pass,
    };
    pub use velum::backend::renderer::Renderer;
}

mod scene
{
    pub use velum::RenderData as Data;
}

const TRIANGLE: &str = r#"
struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) color: vec3f,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VertexOut {
    let positions = array(
        vec2f( 0.0,  0.7),
        vec2f(-0.7, -0.6),
        vec2f( 0.7, -0.6),
    );
    let colors = array(
        vec3f(1.0, 0.0, 0.0),
        vec3f(0.0, 1.0, 0.0),
        vec3f(0.0, 0.0, 1.0),
    );
    return VertexOut(vec4f(positions[i], 0.0, 1.0), colors[i]);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4f {
    return vec4f(in.color, 1.0);
}
"#;

struct DrawTriangle
{
    pipeline: gpu::Pipeline,
}

impl render::RenderOperation for DrawTriangle
{
    fn execute(&mut self, pass: &mut render::Pass<'_>, _: &mut scene::Data) -> Result<(), render::PassError>
    {
        gpu::bind_pipeline(&self.pipeline, &[], pass)?;
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

struct Triangle
{
    window:   Arc<Window>,
    renderer: render::Renderer,
    passes:   render::PassList,
    data:     scene::Data,
}

impl Triangle
{
    fn new(events: &ActiveEventLoop) -> Result<Self, Box<dyn std::error::Error>>
    {
        let attrs    = Window::default_attributes().with_title("Velum — Triangle");
        let window   = Arc::new(events.create_window(attrs)?);
        let renderer = render::Renderer::new(window.clone(), &wgpu::DeviceDescriptor::default())?;

        let ctx    = renderer.context();
        let shader = gpu::create_shader(ctx, Some("triangle"), TRIANGLE)?;

        let mut desc = gpu::PipelineDescriptor::new(shader, renderer.conf.format);
        desc.label                = "triangle".into();
        desc.primitive.topology   = wgpu::PrimitiveTopology::TriangleList;
        desc.primitive.front_face = wgpu::FrontFace::Ccw;
        desc.primitive.cull_mode  = Some(wgpu::Face::Back);

        let pipeline = gpu::create_pipeline(ctx, desc)?;

        let mut passes = render::PassList::new();
        passes.insert(render::create_pass(
                Some("triangle"),
                render::PassTarget::Surface,
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                DrawTriangle
                {
                    pipeline
                },
            ));

        Ok(Self
            {
                window,
                renderer,
                passes,
                data: scene::Data::new()
            })
    }

    fn draw(&mut self) -> Result<(), String>
    {
        let size = self.window.inner_size();
        if size.width      == 0
            || size.height == 0
        {
            return Ok(());
        }

        let Some(mut frame) = self.renderer.begin_frame(&self.window)? else
        {
            self.window.request_redraw();
            return Ok(());
        };

        frame.execute(&mut self.passes, &mut self.data).map_err(|error| error.to_string())?;
        frame.finish(false);
        Ok(())
    }
}

#[derive(Default)]
struct App
{
    triangle: Option<Triangle>,
}

impl ApplicationHandler for App
{
    fn resumed(&mut self, events: &ActiveEventLoop)
    {
        if self.triangle.is_none()
        {
            match Triangle::new(events)
            {
                Ok(triangle) => self.triangle = Some(triangle),
                Err(error) =>
                {
                    eprintln!("{error}");
                    events.exit();
                    return;
                }
            }
        }
        if let Some(triangle) = &self.triangle
        {
            triangle.window.request_redraw();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent)
    {
        let Some(triangle) = &mut self.triangle else
        {
            return
        };
        if id != triangle.window.id()
        {
            return;
        }

        let result = match event
        {
            WindowEvent::CloseRequested => return events.exit(),
            WindowEvent::Resized(size) =>
            {
                triangle.window.request_redraw();
                triangle.renderer.resize(size).map_err(|error| error.to_string())
            }
            WindowEvent::RedrawRequested => triangle.draw(),
            _                            => return,
        };

        if let Err(error) = result
        {
            eprintln!("{error}");
            events.exit();
        }
    }
}

fn main() -> Result<(), winit::error::EventLoopError>
{
    EventLoop::new()?.run_app(&mut App::default())
}
