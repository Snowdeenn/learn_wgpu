use math::{Mat4, Vec3};
use new_collection::Id;
use super::render::CubeOperation;
use velum::{
    OwnedResource, RenderData, RenderDataId, ResourceHandle, backend::{self, PhaseId, buffer::{self, BufferRegion, Uniform}, pass::{self, PassTarget}}, geometry::{Mesh, Vertex3D, VertexFormat}, scene_renderer::PassId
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
    color:  [0.1, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, -0.5, 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.5, 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 1.0, 1.0, 1.0],
},
    // Arrière (-Z)
    Vertex3D
{
    pos:    [0.5, -0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [0.0, 1.0],
    color:  [1.0, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, -0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [1.0, 1.0],
    color:  [0.1, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [1.0, 0.0],
    color:  [0.1, 1.0, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.5, -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [0.0, 0.0],
    color:  [1.0, 1.0, 0.1, 1.0],
},
    // Droite (+X)
    Vertex3D
{
    pos:    [0.5, -0.5, 0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [1.0, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, -0.5, -0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.5, -0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 1.0, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.5, 0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [1.0, 1.0, 1.0, 1.0],
},
    // Gauche (-X)
    Vertex3D
{
    pos:    [-0.5, -0.5, -0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, -0.5, 0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [0.1, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, 0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [0.1, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, -0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 1.0, 0.1, 1.0],
},
    // Dessus (+Y)
    Vertex3D
{
    pos:    [-0.5, 0.5, 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.5, 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0.5, -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 1.0, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0.5, -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 1.0, 0.1, 1.0],
},
    // Dessous (-Y)
    Vertex3D
{
    pos:    [-0.5, -0.5, -0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, -0.5, -0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, -0.5, 0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, -0.5, 0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 0.1, 1.0, 1.0],
},
];

const NUM_CUBE_VERTICES: usize = CUBE_VERTICES.len();

pub struct Camera3d
{
    eye:    Vec3,
    target: Vec3,
    up:     Vec3,
    aspect: f32,
    fovy:   f32,
    znear:  f32,
    zfar:   f32,
}

impl Camera3d
{
    pub fn build_view_proj(&self) -> math::Mat4
    {
        let view = math::Mat4::look_at(self.eye, self.target, self.up);
        let near = self.znear * self.zfar / (2.0 * self.zfar - self.znear);

        let proj = Mat4::perspective(
            self.fovy,
            self.aspect,
            near,
            self.zfar,
        );
        proj.multiply(view)
    }
}

pub struct Scene3dData
{
    pub scene_id:       Id<velum::Scene>,
    pub pass_id:        PassId,
    pub cam:            Camera3d,
    pub cam_uniform:    RenderDataId<BufferRegion>,
    pub cube_transform: buffer::Buffer<Mat4, Uniform>,
    pub cube_angle:     f32,
}

/// Called once on the first selection of 3D. Register its resources here.
pub fn setup_3d_scene(
    velum: &mut velum::Velum,
    resources: &mut Resources,
    format: wgpu::TextureFormat,
    resolution: [u32; 2]
) -> SceneResult
{
    let mut data        = RenderData::new();
    let mut cube_mesh   = Mesh::<Vertex3D>::new();
    let mut sc_renderer = velum::scene_renderer::renderer();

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

    let cube_geo = backend::geometry::try_mesh(None, &cube_mesh).unwrap();
    let cube_geo = keep(&mut data, cube_geo);

    let cam = Camera3d
    {
        eye:    math::Vec3::new(0.0, 1.0, 3.0),
        target: math::Vec3::zero(),
        up:     math::Vec3::new(0.0, 1.0, 0.0),
        aspect: resolution [0] as f32 / resolution[1] as f32,
        fovy:   45.0_f32.to_radians(),
        znear:  0.1,
        zfar:   100.0
    };

    let cam_uniform = backend::buffer::uniform::<math::Mat4>(None, 1).unwrap().share();
    let transform   = backend::buffer::uniform::<math::Mat4>(None, 1).unwrap().share();

    buffer::write_buffer(&cam_uniform.id(), 0, &[cam.build_view_proj()]);
    buffer::write_buffer(&transform.id(), 0, &[Mat4::identity()]);

    let cam_buffer_region       = BufferRegion::from_shared(cam_uniform).unwrap();
    let transform_buffer_region = BufferRegion::from_shared(transform.clone()).unwrap();

    let cam_uniform_id = data.insert(cam_buffer_region.clone());
    data.insert(transform_buffer_region.clone());

    let shader = backend::load_shader(Some("Cube Shader"), "assets/shaders/cube.wgsl").unwrap();

    let mut pipeline = backend::PipelineDescriptor::new(shader, format);

    pipeline.vertex_layouts                     = vec![Some(Vertex3D::layout().into())];
    pipeline.depth_stencil                      = Some(backend::depth::opaque_state());
    pipeline.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);
    pipeline.schema = velum::binding_schema! {
        0 => [
            backend::bindings::buffer_entry( // Cam view proj
                0,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Uniform,
                std::mem::size_of::<math::Mat4>() as u64,
                false,
            ),
            backend::bindings::buffer_entry( // cube transform
                1,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Uniform,
                std::mem::size_of::<math::Mat4>() as u64,
                false
            ),
        ],
    };

    let pipeline_ctx = backend::pipeline::try_register(pipeline, vec![]).unwrap().share();
    let cube_binding_set = velum::binding_set! {
        group: 0,
        entries: [
            0 => backend::BindingResource::buffer(cam_buffer_region),
            1 => backend::BindingResource::buffer(transform_buffer_region),
        ],
    }
        .share();

    data.insert(cube_binding_set.clone());

    let material = velum::backend::Material
    {
        context:  pipeline_ctx,
        bindings: vec![cube_binding_set]
    };

    let material_id = backend::material::try_register(material).unwrap().share();
    let id_mat      = material_id.id();
    data.insert(material_id);

    let cube_objet = velum::backend::RenderObject
    {
        geometry:        cube_geo,
        material:        id_mat,
        instances:       0..1,
        instance_stream: None,
        bindings:        vec![],
        phase:           PhaseId::OPAQUE,
        sort_key: backend::DrawSortKey
        {
            draw_order: 1,
            depth:      1.0
        }
    };

    let cube_op = CubeOperation
    {
        object: cube_objet
    };


    let depth_target = backend::depth::DepthTarget::new(resolution);
    let pass = pass::render(Some("Cube Pass"),
        PassTarget::Surface,
        wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        cube_op,
        true
    )
        .with_depth(depth_target.id());
    let pass_id = sc_renderer.add_pass(pass);
    data.insert(depth_target);

    let cube_scene = velum.add_scene(velum::Scene
        {
            renderer: sc_renderer.build(),
            data
        });

    velum.activate(cube_scene)?;

    resources.insert(Scene3dData
        {
            scene_id: cube_scene,
            pass_id,
            cam,
            cam_uniform:    cam_uniform_id,
            cube_transform: transform.id(),
            cube_angle: 0.0
        });

    Ok(())
}

fn keep<H: ResourceHandle>(data: &mut RenderData, owner: OwnedResource<H>) -> H
{
    let id = owner.id();
    data.insert(owner);
    id
}
