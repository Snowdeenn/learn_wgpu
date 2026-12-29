use std::{collections::HashSet, sync::Arc};
use velum::backend::{
    self, Geometry, IndexBuffer, RenderError, RenderObject, RenderResult,
    buffer::{self, BufferAllocator},
    pipeline::ShaderEntry,
    shader::Shader,
};
use velum::geometry::{Mesh, Vertex3D};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum RasterMode
{
    #[default]
    Fill,
    Wireframe,
    Overlay,
}

pub struct MeshGeometry
{
    pub fill:  Arc<Geometry>,
    pub lines: Arc<Geometry>,
}

impl MeshGeometry
{
    pub fn new(allocator: &BufferAllocator, mesh: &Mesh<Vertex3D>) -> RenderResult<Self>
    {
        let fill = Arc::new(backend::geometry::from_mesh(allocator, mesh)?);
        let lines = if allocator.context().device().features().contains(wgpu::Features::POLYGON_MODE_LINE)
        {
            fill.clone()
        }
        else
        {
            // Portable LineList fallback: share the vertex buffer and upload edges once.
            let mut seen  = HashSet::new();
            let mut edges = Vec::new();
            for &[a, b, c] in mesh.indices().as_chunks::<3>().0
            {
                for (u, v) in [(a, b), (b, c), (c, a)]
                {
                    if seen.insert((u.min(v),u.max(v)))
                    {
                        edges.extend([u, v]);
                    }
                }
            }
            let indices = buffer::index::<u32>(allocator, edges.len() as u64)
                .map_err(|e| RenderError::new("wireframe indices", e.to_string()))?;
            buffer::write(&indices, 0, &edges);
            Arc::new(Geometry
                {
                    vertices: fill.vertices.clone(),
                    indices: Some(IndexBuffer
                        {
                            region: indices.region()?,
                            format: wgpu::IndexFormat::Uint32
                        }),
                    elements:    0..edges.len() as u32,
                    base_vertex: 0,
                })
        };
        Ok(Self
            {
                fill,
                lines
            })
    }
}

/// Each material retains its pipeline and shares the original mesh bindings.
#[derive(Clone)]
pub struct MeshVariants
{
    pub fill:    RenderObject,
    pub wire:    RenderObject,
    pub overlay: RenderObject,
}

impl MeshVariants
{
    pub fn new(fill: RenderObject, mesh: &MeshGeometry, shader: &Shader) -> RenderResult<Self>
    {
        let make_lines = |overlay: bool| -> RenderResult<RenderObject>
        {
            let pipeline = fill.material.pipeline();
            let mut desc = pipeline.description().clone();
            let entry = if overlay
            {
                "overlay"
            }
            else
            {
                "wire"
            };
            desc.label    = format!("{} {entry}", desc.label);
            desc.fragment = Some(ShaderEntry::new(shader.clone(), entry));
            if pipeline.context().device().features().contains(wgpu::Features::POLYGON_MODE_LINE)
            {
                desc.primitive.polygon_mode = wgpu::PolygonMode::Line;
            }
            else
            {
                desc.primitive.topology = wgpu::PrimitiveTopology::LineList;
            }
            if overlay && let Some(depth) = &mut desc.depth_stencil
            {
                depth.depth_write_enabled = Some(false);
                depth.depth_compare       = Some(wgpu::CompareFunction::LessEqual);
            }
            let pipeline = backend::pipeline::create_render(pipeline.context(), desc)?;
            let material = backend::material::create(pipeline, fill.material.bindings().to_vec())?;
            Ok(RenderObject
                {
                    material,
                    geometry: mesh.lines.clone(),
                    ..fill.clone()
                })
        };
        Ok(Self
            {
                wire:    make_lines(false)?,
                overlay: make_lines(true)?,
                fill
            })
    }

    pub fn set_geometry(&mut self, mesh: &MeshGeometry)
    {
        self.fill.geometry    = mesh.fill.clone();
        self.wire.geometry    = mesh.lines.clone();
        self.overlay.geometry = mesh.lines.clone();
    }
}

#[test]
fn fallback_shares_vertices_and_deduplicates_triangle_edges()
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = backend::context::from_raw(device, queue);
    let allocator       = BufferAllocator::new(&context);
    let grid            = super::grid::build_grid(&allocator).unwrap();
    // Two triangles share one diagonal, leaving five distinct edges.
    assert_eq!(grid.geo.fill.elements.len(), 2 * 3);
    assert_eq!(grid.geo.lines.elements.len(), 5 * 2);
    assert!(grid.geo.fill.vertices[0].region == grid.geo.lines.vertices[0].region);
}
