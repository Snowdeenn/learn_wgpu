use math::Mat4;
use velum::{backend::shader, camera::Camera3d};
use new_collection::Id;
use super::render::CubeOperation;
use velum::{
    RenderData, backend::{self, context, PhaseId, buffer::{self, BufferRegion, Uniform}, pass::{self, PassTarget}}, geometry::{Mesh, Vertex3D, VertexFormat}, scene_renderer::PassId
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

pub struct Scene3dData
{
    pub depth: backend::target::RenderTarget,
    pub scene_id:       Id<velum::Scene>,
    pub pass_id:        PassId,
    pub cam:            Camera3d,
    pub cam_uniform:    buffer::Buffer<Mat4, Uniform>,
    pub cube_transform: buffer::Buffer<Mat4, Uniform>,
    pub cube_angle:     f32,
}

/// Called once on the first selection of 3D. Register its resources here.
pub fn setup_3d_scene(
    context: &context::Context,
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

    let allocator = buffer::BufferAllocator::new(context);
    let cube_geo  = backend::geometry::from_mesh(&allocator, &cube_mesh).unwrap();
    let cube_geo  = std::sync::Arc::new(cube_geo);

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

    let allocator   = buffer::BufferAllocator::new(context);
    let cam_uniform = buffer::uniform::<math::Mat4>(&allocator, 1).unwrap();
    let transform   = buffer::uniform::<math::Mat4>(&allocator, 1).unwrap();

    buffer::write(&cam_uniform, 0, &[cam.build_view_proj()]);
    buffer::write(&transform, 0, &[Mat4::identity()]);

    let cam_buffer_region       = BufferRegion::from_buffer(&cam_uniform).unwrap();
    let transform_buffer_region = BufferRegion::from_buffer(&transform).unwrap();

    data.insert(cam_buffer_region.clone());
    data.insert(transform_buffer_region.clone());

    let shader = shader::from_file(context, Some("Cube Shader"), "assets/shaders/cube.wgsl").unwrap();

    let mut pipeline = backend::PipelineDescriptor::new(shader, format);

    pipeline.vertex_layouts                     = vec![Some(Vertex3D::layout().into())];
    pipeline.depth_stencil                      = Some(backend::depth::opaque_state());
    pipeline.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);
    // Le schéma des bindings est généré depuis cube.wgsl (mode Auto par défaut).

    let pipeline_ctx = backend::pipeline::create_render(context, pipeline).unwrap();
    let cube_binding_set = velum::binding_set! {
        context: context,
        group: 0,
        entries: [
            0 => backend::BindingResource::buffer(cam_buffer_region),
            1 => backend::BindingResource::buffer(transform_buffer_region),
        ],
    };

    data.insert(cube_binding_set.clone());

    let material = backend::material::create(pipeline_ctx, vec![cube_binding_set]).unwrap();

    let cube_objet = velum::backend::RenderObject
    {
        geometry:        cube_geo,
        material:        material,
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


    let depth_target = backend::depth::DepthTarget::new(context, resolution);
    let pass = pass::render(Some("Cube Pass"),
        PassTarget::Surface,
        wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        cube_op,
        true
    )
        .with_depth(depth_target.target());
    let pass_id = sc_renderer.add_pass(pass);
    let depth = depth_target.target();

    let cube_scene = velum.add_scene(velum::Scene
        {
            renderer: sc_renderer.build(),
            data
        });

    velum.activate(cube_scene)?;

    resources.insert(Scene3dData
        {
            depth,
            scene_id: cube_scene,
            pass_id,
            cam,
            cam_uniform,
            cube_transform: transform,
            cube_angle:     0.0
        });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Requires a GPU adapter and demo shader"]
    fn scene_3d_uses_explicit_context_for_setup_and_render() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let context = pollster::block_on(context::create(&adapter, &Default::default())).unwrap();
        let mut velum = velum::Velum::new();
        let mut resources = Resources::new();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        setup_3d_scene(&context, &mut velum, &mut resources, format, [64, 64]).unwrap();
        let data = resources.read_resource::<Scene3dData>();
        assert!(data.depth.context().same_device(&context));
        assert!(data.cam_uniform.context().same_device(&context));
        let scene = velum.scene_mut(data.scene_id).unwrap();
        let output = context.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("Explicit-context 3D regression"),
            size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        });
        let mut frame = backend::renderer::OffscreenFrame::new(&context, output.create_view(&Default::default())).unwrap();
        frame.execute(&mut scene.renderer, &mut scene.data).unwrap();
        let report = frame.finish();
        assert_eq!(report.draw_calls, 1);
        assert!(report.diagnostics.is_empty());
    }
}
