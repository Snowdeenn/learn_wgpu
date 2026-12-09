use velum::{
    OwnedResource, RenderData, RenderDataId, ResourceHandle,
    backend::{self, BindingSchema, Geometry, GroupSchema},
    geometry::{Mesh, Vertex3D, VertexFormat},
};

use crate::{core::Resources, scene::SceneResult};

// Cube centré à l'origine, de côté 1. Quatre sommets par face pour les normales et UV.
// Chaque face est ordonnée pour les triangles (0, 1, 2) et (0, 2, 3), vus de l'extérieur.
const CUBE_VERTICES: [Vertex3D; 24] = [
    // Avant (+Z)
    Vertex3D
{
    pos:    [-0.5, -0.5, 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [0.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, -0.5, 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [1.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, 0.5, 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [1.0, 0.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [0.0, 0.0],
    color:  [1.0; 4],
},
    // Arrière (-Z)
    Vertex3D
{
    pos:    [0.5, -0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [0.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, -0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [1.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [1.0, 0.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, 0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [0.0, 0.0],
    color:  [1.0; 4],
},
    // Droite (+X)
    Vertex3D
{
    pos:    [0.5, -0.5, 0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, -0.5, -0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, 0.5, -0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, 0.5, 0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [1.0; 4],
},
    // Gauche (-X)
    Vertex3D
{
    pos:    [-0.5, -0.5, -0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, -0.5, 0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, 0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, -0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [1.0; 4],
},
    // Dessus (+Y)
    Vertex3D
{
    pos:    [-0.5, 0.5, 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, 0.5, 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, 0.5, -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [1.0; 4],
},
    // Dessous (-Y)
    Vertex3D
{
    pos:    [-0.5, -0.5, -0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, -0.5, -0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [0.5, -0.5, 0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0; 4],
},
    Vertex3D
{
    pos:    [-0.5, -0.5, 0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [1.0; 4],
},
];

const NUM_CUBE_VERTICES: usize = CUBE_VERTICES.len();

pub struct SceneData
{
}

/// Called once on the first selection of 3D. Register its resources here.
pub fn setup_3d_scene(_resources: &mut Resources, format: wgpu::TextureFormat, _resolution: [u32; 2]) -> SceneResult
{
    let mut data      = RenderData::new();
    let mut cube_mesh = Mesh::<Vertex3D>::new();

    CUBE_VERTICES
        .into_iter()
        .for_each(|v|
        {
            let _ = cube_mesh.push_vertex(v);
        });

    for face in 0..(NUM_CUBE_VERTICES / 4) as u32
    {
        let base = face * 4;
        cube_mesh.push_triangle(base, base + 1, base + 2);
        cube_mesh.push_triangle(base, base + 2, base + 3);
    }

    let vertex_buffer = backend::buffer::vertex::<Vertex3D>(None, cube_mesh.vertices_bytes().len() as u64).unwrap();
    let index_buffer  = backend::buffer::index(None, cube_mesh.indices_bytes().len() as u64).unwrap();

    let vertex_buffer = keep(&mut data, vertex_buffer);
    let index_buffer  = keep(&mut data, index_buffer);

    backend::buffer::write_buffer(&vertex_buffer, 0, cube_mesh.vertices());
    backend::buffer::write_buffer(&index_buffer, 0, cube_mesh.indices());

    let cube_geo = backend::geometry::try_mesh(None, &cube_mesh).unwrap();
    let cube_geo = keep(&mut data, cube_geo);

    let shader = backend::load_shader(Some("Cube Shader"), "assets/shaders/cube.wgsl").unwrap();

    let mut pipeline = backend::PipelineDescriptor::new(shader, format);

    pipeline.depth_stencil                      = Some(backend::depth::opaque_state());
    pipeline.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);

    Ok(())
}

fn keep<H: ResourceHandle>(data: &mut RenderData, owner: OwnedResource<H>) -> H
{
    let id = owner.id();
    data.insert(owner);
    id
}
