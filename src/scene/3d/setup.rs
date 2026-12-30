use velum::api::scene::RenderDataId;
use glam::{Mat4, Vec3};
use velum::{backend::{buffer::BufferAllocator}, camera::Camera3d};
use new_collection::Id;
use velum::{
    RenderData, backend::{self, context, buffer::{self, BufferRegion, Uniform},
    }
};
use velum::backend::graph::{RenderGraph, GraphError};
use velum::backend::graph::{GraphOperation, RenderNode};
use velum::backend::pass::{ColorAttachement, DepthAttachement, GraphPassContext, PassTarget, RenderAttachement};

use crate::{core::Resources, scene::{SceneResult, d3::sphere::{self, Sphere}}};
use super::grid;
use velum::standard::d3::{Mesh3dPipelines, MeshOperation, MeshVariants, RasterMode};

pub struct Scene3dData
{
    pub(super) resolution: [u32; 2],
    pub scene_id:          Id<velum::Scene>,
    pub cam:               Camera,
    pub sphere:            Sphere,
    pub grid:              RenderDataId<MeshVariants>,
    pub mode:              RenderDataId<RasterMode>,
    pub sphere_obj:        RenderDataId<MeshVariants>,
}

impl Scene3dData
{
    pub(super) fn build_graph(&self) -> Result<RenderGraph, GraphError>
    {
        build_grid_graph(&self.cam.uniform.region()?, self.grid, self.sphere_obj, self.mode)
    }
}

fn build_grid_graph(
    camera: &BufferRegion,
    grid: RenderDataId<MeshVariants>,
    sphere: RenderDataId<MeshVariants>,
    mode: RenderDataId<RasterMode>,
) -> Result<RenderGraph, GraphError>
{
    let mut graph = RenderGraph::new(camera.context());
    build_cube_pass(&mut graph, camera, grid, sphere, mode);
    Ok(graph)
}
fn build_cube_pass(
    graph: &mut RenderGraph,
    camera: &BufferRegion,
    grid: RenderDataId<MeshVariants>,
    sphere: RenderDataId<MeshVariants>,
    mode: RenderDataId<RasterMode>,
)
{
    let cam  = graph.import_buffer(camera.clone());
    let size = wgpu::Extent3d::default();
    let depth = graph.create_surface_texture(
        wgpu::TextureDescriptor
        {
            label: Some("3D depth"),
            size,
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          backend::depth::FORMAT,
            usage:           wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats:    &[],
        },
        [1.0; 2],
    );
    let attachement = RenderAttachement
    {
        colors: vec![Some(ColorAttachement { target: PassTarget::Surface, ops: wgpu::Operations {load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store}})],
        depth: Some(DepthAttachement
            {
                target: depth,
                ops:   wgpu::Operations
                {
                    load:  wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }
            })
    };
    let op = MeshOperation
    {
        meshes: vec![grid, sphere],
        mode,
    };
    let pass_desc = GraphPassContext::Render
    {
        label:       "Cube Pass".into(),
        attachement,
        operation:   GraphOperation::Ready(Box::new(op)),
    };
    let node = RenderNode
    {
        label:          "Cube Node".into(),
        read:           vec![cam],
        write:          vec![depth],
        always_execute: false,
        pass:           pass_desc
    };
    graph.add(node);
}
pub struct Camera
{
    pub cam:     Camera3d,
    pub uniform: buffer::Buffer<Mat4, Uniform>,
}
pub fn build_camera(allocator: &BufferAllocator, resolution: [u32; 2]) -> Camera
{
    let cam = Camera3d
    {
        eye:    Vec3::new(0.0, 1.0, 3.0),
        target: Vec3::ZERO,
        up:     Vec3::new(0.0, 1.0, 0.0),
        aspect: resolution [0] as f32 / resolution[1] as f32,
        fovy:   45.0_f32.to_radians(),
        znear:  0.1,
        zfar:   100.0
    };

    let uniform       = buffer::uniform::<Mat4>(&allocator, 1).unwrap();

    Camera
    {
        cam,
        uniform
    }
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
    let mut data  = RenderData::new();
    let allocator = buffer::BufferAllocator::new(context);

    let mode = data.insert(RasterMode::Fill);
    let cam = build_camera(&allocator, resolution);
    let cam_region = cam.uniform.region()?;
    buffer::write(&cam.uniform, 0, &[cam.cam.build_view_proj()]);

    let pipelines = Mesh3dPipelines::new(
        context, format, Some(wgpu::BlendState::ALPHA_BLENDING), Some(backend::depth::opaque_state()),
    )?;
    let grid_object = data.insert(grid::build_grid(&allocator, &pipelines, &cam.uniform)?);
    let sphere = sphere::create_sphere(&allocator)?;
    let sphere_object = data.insert(pipelines.bind(
        sphere.geometry(), &cam.uniform, &sphere.transform_buffer, 1,
    )?);

    let mut renderer = velum::SceneRenderer::new();
    renderer.resize_graph(resolution, || build_grid_graph(&cam_region, grid_object, sphere_object, mode))?;

    let cube_scene = velum.add_scene(velum::Scene
        {
            renderer,
            data,
        });

    velum.activate(cube_scene)?;

    resources.insert(Scene3dData
        {
            resolution,
            scene_id: cube_scene,
            cam,
            sphere,
            grid:       grid_object,
            sphere_obj: sphere_object,
            mode,
        });

    Ok(())
}
