use std::sync::Arc;
use velum::api::scene::RenderDataId;
use velum::backend::{
    self, BindingResource, Geometry, PipelineDescriptor, RenderObject,
    buffer::{self, Buffer, BufferAllocator, Uniform}, object,
};
use velum::geometry::{Vertex3D, VertexFormat};
use velum::standard::d3::MeshVariants;

pub struct Normals
{
    pub enabled:  RenderDataId<bool>,
    pub uniform:  Buffer<[f32; 4], Uniform>,
    pub settings: [f32; 4],
    draws:        Vec<NormalDraw>,
}

#[derive(Clone)]
struct NormalDraw
{
    mesh:   RenderDataId<MeshVariants>,
    source: Arc<Geometry>,
    lines:  RenderObject,
}

impl Normals
{
    pub fn new(
        allocator: &BufferAllocator,
        format: wgpu::TextureFormat,
        data: &mut velum::RenderData,
        meshes: &[RenderDataId<MeshVariants>],
    ) -> Result<Self, Box<dyn std::error::Error>>
    {
        let context = allocator.context();
        let shader = backend::shader::from_wgsl(context, Some("Vertex normals"),
            include_str!("../../../assets/shaders/normals.wgsl"))?;

        let mut desc = PipelineDescriptor::new(shader, format);
        desc.label              = "Vertex normals".into();
        desc.primitive.topology = wgpu::PrimitiveTopology::LineList;

        let mut layout = Vertex3D::layout();
        layout.step_mode    = wgpu::VertexStepMode::Instance;
        desc.vertex_layouts = vec![Some(layout.into())];

        let mut depth = backend::depth::opaque_state();
        depth.depth_write_enabled = Some(false);
        depth.depth_compare       = Some(wgpu::CompareFunction::LessEqual);
        desc.depth_stencil        = Some(depth);

        let pipeline = backend::pipeline::create_render(context, desc)?;

        let settings = [0.1, 1.0, 0.2, 0.15];
        let uniform  = buffer::uniform(allocator, 1)?;

        buffer::write(&uniform, 0, &[settings]);

        let region = uniform.region()?;
        let style = velum::try_binding_set! {
            context: context, group: 2, entries: [0 => BindingResource::buffer(region)]
        }?;
        let mut draws = Vec::with_capacity(meshes.len());
        for &mesh in meshes
        {
            let fill   = &data.require(mesh)?.fill;
            let source = fill.geometry.clone();
            let mut bindings = fill
                .material
                .bindings()
                .iter()
                .filter(|set| set.group() < 2)
                .cloned()
                .collect::<Vec<_>>();
            bindings.push(style.clone());
            let material = backend::material::create(pipeline.clone(), bindings)?;
            let geometry = backend::geometry::from_regions(
                source.vertices.clone(), None, 2 * fill.instances.start..2 * fill.instances.end, 0,
            );
            let mut lines = RenderObject::new(Arc::new(geometry), material);
            lines.instances = 0..vertex_count(&source);
            draws.push(NormalDraw
                {
                    mesh,
                    source,
                    lines
                });
        }
        Ok(Self
            {
                enabled: data.insert(true),
                uniform,
                settings,
                draws
            })
    }

    pub fn operation(&self) -> impl backend::pass::RenderOperation + 'static
    {
        NormalsOperation
        {
            enabled: self.enabled,
            draws:   self.draws.clone()
        }
    }
}

// All three scene meshes use one tightly packed Vertex3D buffer at slot zero.
fn vertex_count(geometry: &Geometry) -> u32
{
    (geometry.vertices[0].region.len() / size_of::<Vertex3D>() as u64) as u32
}

velum::define_render_operation! {
    Normals {
        enabled: RenderDataId<bool>,
        draws: Vec<NormalDraw>,
    }
    execute(this, pass, frame) {
        if *frame.require(this.enabled)? {
            for draw in &mut this.draws {
                let current = &frame.require(draw.mesh)?.fill.geometry;
                if !Arc::ptr_eq(current, &draw.source) {
                    // A subdivision change replaces the sphere's vertex buffer.
                    Arc::make_mut(&mut draw.lines.geometry).vertices.clone_from(&current.vertices);
                    draw.lines.instances = 0..vertex_count(current);
                    draw.source = current.clone();
                }
                object::draw(&draw.lines, &[], pass)?;
            }
        }
        Ok(())
    }
}
