use super::wireframe::MeshGeometry;

use velum::backend::buffer::{Buffer, BufferAllocator};
use velum::geometry::{Vertex3D, Mesh, VertexFormat};
use velum::backend::transform::{Transform3d, d3};
use velum::backend::{self, buffer, context::Context};
use velum::backend::{InstanceSource, RenderPipeline};

// Cube centré à l'origine, de côté 1. Quatre sommets par face pour les normales et UV.
const QUAD_VERTICES: [Vertex3D; 4] = [
    Vertex3D
{
    pos:    [-0.5, 0.0, 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.0, 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.0, -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 1.0, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0.0, -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 1.0, 0.1, 1.0],
},
];

const NUM_CUBE_VERTICES: usize = QUAD_VERTICES.len();
const GRID_SIDE:         usize = 10;
const CUBE_COUNT:        usize = GRID_SIDE * GRID_SIDE;

fn cube_matrices() -> [glam::Mat4; CUBE_COUNT]
{
    std::array::from_fn(|index|
        {
            let x = (index / GRID_SIDE) as f32;
            let z = (index % GRID_SIDE) as f32;
            let cube = GpuCube
            {
                transform: d3::from_translation(glam::Vec3::new(x, 0.0, z)),
            };
            cube.gpu_data()
        })
}

struct GpuCube
{
    transform: Transform3d,
}

impl InstanceSource for GpuCube
{
    type Gpu = glam::Mat4;

    fn gpu_data(&self) -> Self::Gpu
    {
        d3::to_mat4(&self.transform)
    }
    fn binding() -> backend::InstanceBinding
    {
        backend::InstanceBinding::Storage
        {
            group:   0,
            binding: 1
        }
    }
}

pub struct Grid
{
    pub geo:        MeshGeometry,
    pub transforms: [glam::Mat4; CUBE_COUNT],
    pub storage:    Buffer<glam::Mat4, buffer::StorageRead>,
}

pub fn build_grid(allocator: &BufferAllocator) -> backend::RenderResult<Grid>
{
    let mut grid_mesh = Mesh::<Vertex3D>::new();

    for &vertex in &QUAD_VERTICES
    {
        grid_mesh.push_vertex(vertex);
    }

    grid_mesh.push_triangle(0, 1, 2);
    grid_mesh.push_triangle(0, 2, 3);

    let grid_geo = MeshGeometry::new(allocator, &grid_mesh)?;

    let transforms        = cube_matrices();
    let transform_storage = buffer::storage::<glam::Mat4>(&allocator, CUBE_COUNT as u64).unwrap();
    buffer::write(&transform_storage, 0, &transforms);

    Ok(Grid
        {
            geo: grid_geo,
            transforms,
            storage: transform_storage,
        })
}
pub fn build_grid_pipeline(context: &Context, format: wgpu::TextureFormat) -> RenderPipeline
{
    let shader = backend::shader::from_file(context, Some("Cube Shader"), "assets/shaders/cube.wgsl").unwrap();

    let mut desc = backend::PipelineDescriptor::new(shader, format);

    desc.vertex_layouts                     = vec![Some(Vertex3D::layout().into())];
    desc.depth_stencil                      = Some(backend::depth::opaque_state());
    desc.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);
    // Le schéma des bindings est généré depuis cube.wgsl (mode Auto par défaut).

    let pipeline = backend::pipeline::create_render(context, desc).unwrap();

    pipeline
}
