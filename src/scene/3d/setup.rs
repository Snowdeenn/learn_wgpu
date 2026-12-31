use velum::api::scene::RenderDataId;
use glam::{Mat4, Vec3};
use velum::{backend::{buffer::BufferAllocator}, camera::Camera3d};
use new_collection::Id;
use velum::{
    RenderData, backend::{self, context, buffer::{self, Uniform},
    }
};
use velum::backend::graph::{RenderGraph, GraphError};
use velum::backend::graph::{GraphOperation, RenderNode};
use velum::backend::pass::{ColorAttachement, DepthAttachement, GraphPassContext, PassTarget, RenderAttachement};

use crate::{core::Resources, scene::{SceneResult, d3::{light, sphere::{self, Sphere}}}};
use super::{grid, normals::Normals};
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
    pub normals:           Normals,
    pub light:             light::Light,
    pub angle:             f32,
}

impl Scene3dData
{
    pub(super) fn build_3d_graph(&self) -> Result<RenderGraph, GraphError>
    {
        build_graph(&self.cam, [self.grid, self.sphere_obj], &self.light, &self.normals, self.mode)
    }
}

fn build_graph(
    camera: &Camera,
    meshes: [RenderDataId<MeshVariants>; 2],
    light: &light::Light,
    normals: &Normals,
    mode: RenderDataId<RasterMode>,
) -> Result<RenderGraph, GraphError>
{
    let mut graph = RenderGraph::new(camera.uniform.context());
    let cam       = graph.import_buffer(camera.uniform.region()?);
    let view = graph.import_buffer(camera.view.region()?);
    let style     = graph.import_buffer(normals.uniform.region()?);
    let lighting  = graph.import_buffer(light.uniform.region()?);
    let size      = wgpu::Extent3d::default();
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
        meshes: vec![meshes[0], meshes[1], light.object],
        mode,
    };
    let mut sequence = backend::pass::RenderSequence::new(vec![Box::new(op)]);
    sequence.push(normals.operation());
    let pass_desc = GraphPassContext::Render
    {
        label:       "Cube Pass".into(),
        attachement,
        operation:   GraphOperation::Ready(Box::new(sequence)),
    };
    let node = RenderNode
    {
        label:          "Cube Node".into(),
        read:           vec![cam, view, lighting, style],
        write:          vec![depth],
        always_execute: false,
        pass:           pass_desc
    };
    graph.add(node);
    Ok(graph)
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct View
{
    eye: [f32; 3],
    specular_strength: f32,
}

pub struct Camera
{
    pub cam:     Camera3d,
    pub uniform: buffer::Buffer<Mat4, Uniform>,
    pub specular_strength: f32,
    view: buffer::Buffer<View, Uniform>,
}

impl Camera
{
    pub fn upload(&self)
    {
        buffer::write(&self.uniform, 0, &[self.cam.build_view_proj()]);
        buffer::write(&self.view, 0, &[View {
            eye: self.cam.eye.to_array(),
            specular_strength: self.specular_strength,
        }]);
    }
}

pub fn build_camera(allocator: &BufferAllocator, resolution: [u32; 2]) -> Result<Camera, Box<dyn std::error::Error>>
{
    let cam = Camera3d
    {
        eye:    Vec3::new(0.0, 1.0, 3.0),
        target: Vec3::ZERO,
        up:     Vec3::new(0.0, 1.0, 0.0),
        aspect: resolution[0].max(1) as f32 / resolution[1].max(1) as f32,
        fovy:   45.0_f32.to_radians(),
        znear:  0.1,
        zfar:   100.0
    };

    Ok(Camera {
        cam,
        uniform: buffer::uniform(allocator, 1)?,
        view: buffer::uniform(allocator, 1)?,
        specular_strength: 0.5,
    })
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
    let cam  = build_camera(&allocator, resolution)?;
    cam.upload();

    let mut pipelines = Mesh3dPipelines::new(
        context, format, Some(wgpu::BlendState::ALPHA_BLENDING), Some(backend::depth::opaque_state()),
    )?;
    // The marker keeps the original unlit material, including its wireframe variants.
    let light = light::create_light(&allocator, &cam.uniform, &pipelines, &mut data, light::LightUniform
        {
            position:  [4.0, 2.5, 8.0],
            intensity: 3.0,
            color:     [1.0; 3],
            radius:    24.0,
        })?;
    let shader = backend::shader::from_wgsl(context, Some("Point light"), include_str!("../../../assets/shaders/light.wgsl"))?;

    let mut desc = pipelines.fill.description().clone();
    desc.label     = "Mesh with light uniform".into();
    desc.fragment  = Some(backend::pipeline::ShaderEntry::new(shader, "fs_main"));
    pipelines.fill = backend::pipeline::create_render(context, desc)?;

    let region = light.uniform.region()?;
    let view = cam.view.region()?;
    let binding = velum::try_binding_set! {
        context: context, group: 2, entries: [
            0 => backend::BindingResource::buffer(region),
            1 => backend::BindingResource::buffer(view),
        ]
    }?;

    let grid_object = data.insert(grid::build_grid(&allocator, &pipelines, &cam.uniform, &binding)?);
    let sphere      = sphere::create_sphere(&allocator)?;
    let sphere_object = data.insert(pipelines.bind_with_fill_bindings(
            sphere.geometry(), &cam.uniform, &sphere.transform_buffer, 1, &[binding],
        )?);

    let normals      = Normals::new(&allocator, format, &mut data, &[grid_object, sphere_object, light.object])?;
    let mut renderer = velum::SceneRenderer::new();
    renderer.resize_graph(resolution, || build_graph(&cam, [grid_object, sphere_object], &light, &normals, mode))?;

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
            light,
            normals,
            angle: 0.0
        });

    Ok(())
}
