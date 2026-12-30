//! cargo run -p velum --example triangle_vertex_buffer

use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

use velum::backend::{
    buffer, material, object, pass, pipeline, shader,
    renderer::Renderer, Geometry, RenderObject, VertexBuffer,
};
use velum::RenderData;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex
{
    position: [f32; 2],
    color:    [f32; 3],
}

const VERTICES: [Vertex; 3] = [
    Vertex
{
    position: [ 0.0,  0.7],
    color:    [1.0, 0.0, 0.0]
},
    Vertex
{
    position: [-0.7, -0.6],
    color:    [0.0, 1.0, 0.0]
},
    Vertex
{
    position: [ 0.7, -0.6],
    color:    [0.0, 0.0, 1.0]
},
];

const TRIANGLE: &str = r#"
struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) color: vec3f,
}

@vertex
fn vs_main(@location(0) position: vec2f, @location(1) color: vec3f) -> VertexOut {
    return VertexOut(vec4f(position, 0.0, 1.0), color);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4f {
    return vec4f(in.color, 1.0);
}
"#;

struct DrawTriangle
{
    draw: object::PreparedDraw,
}

impl pass::RenderOperation for DrawTriangle
{
    fn execute(&mut self, pass: &mut pass::RenderPass<'_>, _: &mut RenderData) -> Result<(), pass::PassError>
    {
        self.draw.encode(pass)?;
        Ok(())
    }
}

struct Triangle
{
    window:   Arc<Window>,
    renderer: Renderer,
    passes:   pass::PassList,
    data:     RenderData,
}

impl Triangle
{
    fn new(events: &ActiveEventLoop) -> Result<Self, Box<dyn std::error::Error>>
    {
        let attrs    = Window::default_attributes().with_title("Velum — Triangle");
        let window   = Arc::new(events.create_window(attrs)?);
        let renderer = Renderer::new(window.clone(), &wgpu::DeviceDescriptor::default())?;

        let ctx    = renderer.context();
        let shader = shader::from_wgsl(ctx, Some("triangle"), TRIANGLE)?;

        let allocator = buffer::BufferAllocator::new(ctx);
        let vertices  = buffer::vertex::<Vertex>(&allocator, VERTICES.len() as u64)?;
        buffer::try_write(&vertices, 0, &VERTICES)?;

        let mut geometry = Geometry::generated(0..VERTICES.len() as u32);
        geometry
            .vertices
            .push(VertexBuffer
            {
                slot:   0,
                region: vertices.region()?,
            });

        let layout = pipeline::VertexLayout
        {
            stride:    size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: vec![
                wgpu::VertexAttribute
                {
                    shader_location: 0,
                    format:          wgpu::VertexFormat::Float32x2,
                    offset:          std::mem::offset_of!(Vertex, position) as u64,
                },
                wgpu::VertexAttribute
                {
                    shader_location: 1,
                    format:          wgpu::VertexFormat::Float32x3,
                    offset:          std::mem::offset_of!(Vertex, color) as u64,
                },
            ],
        };

        let mut desc = pipeline::PipelineDescriptor::new(shader, renderer.conf.format);
        desc.vertex_layouts       = vec![Some(layout)];
        desc.label                = "triangle".into();
        desc.primitive.topology   = wgpu::PrimitiveTopology::TriangleList;
        desc.primitive.front_face = wgpu::FrontFace::Ccw;
        desc.primitive.cull_mode  = Some(wgpu::Face::Back);

        let pipeline = pipeline::create_render(ctx, desc)?;
        let material = material::create(pipeline, vec![])?;
        let object   = RenderObject::new(Arc::new(geometry), material);
        let draw     = object::prepare(&object, &[])?;

        let mut passes = pass::PassList::new();
        passes.insert(pass::render(
                Some("triangle"),
                pass::PassTarget::Surface,
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                DrawTriangle
                {
                    draw
                },
            ));

        Ok(Self
            {
                window,
                renderer,
                passes,
                data: RenderData::new()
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
