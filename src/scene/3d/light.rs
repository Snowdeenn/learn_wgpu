use glam::Vec3;
use velum::api::scene::RenderDataId;
use velum::backend::{
    self, InstanceSource, RenderResult, buffer::{self, Buffer, BufferAllocator, StorageRead, Uniform},
    transform::d3,
};
use velum::geometry::{Mesh, Vertex3D};
use velum::standard::d3::{Mesh3dPipelines, MeshGeometry, MeshGpu, MeshInstance, MeshVariants};

const fn cube_vertex(pos: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Vertex3D
{
    Vertex3D
    {
        pos,
        normal,
        uv,
        color: [1.0; 4]
    }
}

// Cube unitaire centré à l'origine. Chaque face a ses propres normales et UV.
// Ordre antihoraire vu de l'extérieur, triangles locaux (0, 1, 2) et (0, 2, 3).
const CUBE_VERTICES: [Vertex3D; 24] = [
    // +X
    cube_vertex([0.5, -0.5, -0.5], [1.0, 0.0, 0.0], [0.0, 1.0]),
    cube_vertex([0.5, 0.5, -0.5], [1.0, 0.0, 0.0], [1.0, 1.0]),
    cube_vertex([0.5, 0.5, 0.5], [1.0, 0.0, 0.0], [1.0, 0.0]),
    cube_vertex([0.5, -0.5, 0.5], [1.0, 0.0, 0.0], [0.0, 0.0]),
    // -X
    cube_vertex([-0.5, 0.5, -0.5], [-1.0, 0.0, 0.0], [0.0, 1.0]),
    cube_vertex([-0.5, -0.5, -0.5], [-1.0, 0.0, 0.0], [1.0, 1.0]),
    cube_vertex([-0.5, -0.5, 0.5], [-1.0, 0.0, 0.0], [1.0, 0.0]),
    cube_vertex([-0.5, 0.5, 0.5], [-1.0, 0.0, 0.0], [0.0, 0.0]),
    // +Y
    cube_vertex([-0.5, 0.5, -0.5], [0.0, 1.0, 0.0], [0.0, 1.0]),
    cube_vertex([-0.5, 0.5, 0.5], [0.0, 1.0, 0.0], [1.0, 1.0]),
    cube_vertex([0.5, 0.5, 0.5], [0.0, 1.0, 0.0], [1.0, 0.0]),
    cube_vertex([0.5, 0.5, -0.5], [0.0, 1.0, 0.0], [0.0, 0.0]),
    // -Y
    cube_vertex([-0.5, -0.5, 0.5], [0.0, -1.0, 0.0], [0.0, 1.0]),
    cube_vertex([-0.5, -0.5, -0.5], [0.0, -1.0, 0.0], [1.0, 1.0]),
    cube_vertex([0.5, -0.5, -0.5], [0.0, -1.0, 0.0], [1.0, 0.0]),
    cube_vertex([0.5, -0.5, 0.5], [0.0, -1.0, 0.0], [0.0, 0.0]),
    // +Z
    cube_vertex([-0.5, -0.5, 0.5], [0.0, 0.0, 1.0], [0.0, 1.0]),
    cube_vertex([0.5, -0.5, 0.5], [0.0, 0.0, 1.0], [1.0, 1.0]),
    cube_vertex([0.5, 0.5, 0.5], [0.0, 0.0, 1.0], [1.0, 0.0]),
    cube_vertex([-0.5, 0.5, 0.5], [0.0, 0.0, 1.0], [0.0, 0.0]),
    // -Z
    cube_vertex([0.5, -0.5, -0.5], [0.0, 0.0, -1.0], [0.0, 1.0]),
    cube_vertex([-0.5, -0.5, -0.5], [0.0, 0.0, -1.0], [1.0, 1.0]),
    cube_vertex([-0.5, 0.5, -0.5], [0.0, 0.0, -1.0], [1.0, 0.0]),
    cube_vertex([0.5, 0.5, -0.5], [0.0, 0.0, -1.0], [0.0, 0.0]),
];

const NUM_VERTICES: usize = CUBE_VERTICES.len();

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LightUniform
{
    pub position:  [f32; 3],
    pub intensity: f32,
    pub color:     [f32; 3],
    pub radius:    f32,
}

impl LightUniform
{
    fn cube(self) -> MeshGpu
    {
        MeshInstance
        {
            transform: d3::from_translation(self.position.into()),
            color:     [self.color[0], self.color[1], self.color[2], 1.0],
        }
            .gpu_data()
    }
}

pub struct Light
{
    pub object:  RenderDataId<MeshVariants>,
    pub uniform: Buffer<LightUniform, Uniform>,
    storage:     Buffer<MeshGpu, StorageRead>,
    settings:    LightUniform,
}

impl Light
{
    pub fn settings(&self) -> LightUniform
    {
        self.settings
    }

    pub fn update(&mut self, settings: LightUniform)
    {
        if self.settings == settings
        {
            return;
        }
        if self.settings.position  != settings.position
            || self.settings.color != settings.color
        {
            buffer::write(&self.storage, 0, &[settings.cube()]);
        }
        buffer::write(&self.uniform, 0, &[settings]);
        self.settings = settings;
    }
    pub fn position(&self) -> glam::Vec3
    {
        Vec3::new(self.settings().position[0], self.settings().position[1], self.settings().position[2])
    }
}

pub fn create_light(
    allocator: &BufferAllocator,
    cam: &Buffer<glam::Mat4, Uniform>,
    pipelines: &Mesh3dPipelines,
    data: &mut velum::RenderData,
    settings: LightUniform,
) -> RenderResult<Light>
{
    let mut light_mesh = Mesh::new();
    CUBE_VERTICES
        .into_iter()
        .for_each(|v|
        {
            let _ = light_mesh.push_vertex(v);
        });

    for face in 0..(NUM_VERTICES / 4) as u32
    {
        let base = face * 4;
        light_mesh.push_triangle(base, base + 1, base + 2);
        light_mesh.push_triangle(base, base + 2, base + 3);
    }

    let geo = MeshGeometry::new(allocator, &light_mesh)?;
    let storage = buffer::storage(allocator, 1)
        .map_err(|e| backend::RenderError::new("light instance", e.to_string()))?;
    let uniform = buffer::uniform(allocator, 1)
        .map_err(|e| backend::RenderError::new("light uniform", e.to_string()))?;
    buffer::write(&storage, 0, &[settings.cube()]);
    buffer::write(&uniform, 0, &[settings]);
    let object = data.insert(pipelines.bind(&geo, cam, &storage, 1)?);
    Ok(Light
        {
            object,
            uniform,
            storage,
            settings
        })
}
