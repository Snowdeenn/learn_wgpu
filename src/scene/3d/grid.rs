use velum::standard::d3::{Mesh3dPipelines, MeshGeometry, MeshInstance, MeshVariants};
use velum::backend::{self, buffer::{self, Buffer, BufferAllocator, Uniform}, InstanceSource, transform::d3};
use velum::geometry::{Vertex3D, Mesh};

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

const GRID_SIDE: usize = 10;
const COUNT: usize = GRID_SIDE * GRID_SIDE;

pub fn build_grid(
    allocator: &BufferAllocator,
    pipelines: &Mesh3dPipelines,
    camera: &Buffer<glam::Mat4, Uniform>,
    light: &backend::BindingSet,
) -> backend::RenderResult<MeshVariants>
{
    let mut grid_mesh = Mesh::<Vertex3D>::new();

    for &vertex in &QUAD_VERTICES
    {
        grid_mesh.push_vertex(vertex);
    }

    grid_mesh.push_triangle(0, 1, 2);
    grid_mesh.push_triangle(0, 2, 3);

    let grid_geo = MeshGeometry::new(allocator, &grid_mesh)?;

    let instances = std::array::from_fn::<_, COUNT, _>(|index| {
        let x = (index / GRID_SIDE) as f32;
        let z = (index % GRID_SIDE) as f32;
        MeshInstance {
            transform: d3::from_translation(glam::Vec3::new(x, 0.0, z)),
            color: [1.0; 4],
        }.gpu_data()
    });
    let storage = buffer::storage(allocator, COUNT as u64)
        .map_err(|e| backend::RenderError::new("grid instances", e.to_string()))?;
    buffer::write(&storage, 0, &instances);
    pipelines.bind_with_fill_bindings(&grid_geo, camera, &storage, COUNT as u32, std::slice::from_ref(light))
}
