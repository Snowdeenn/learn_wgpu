use math::{Mat4, Vec3};
use velum::{backend::{InstanceSource, buffer::StorageRead, shader}, camera::Camera3d};
use new_collection::Id;
use super::render::CubeOperation;
use velum::{
    RenderData, backend::{self, context, PhaseId, buffer::{self, BufferRegion, Uniform},
    pass::{PassTarget, RenderAttachement, ColorAttachement, DepthAttachement, PassContext}}, geometry::{Mesh, Vertex3D, VertexFormat}
};
use velum::backend::graph::{RenderGraph, RenderNode, GraphOperation};

use crate::{core::Resources, scene::SceneResult};

// Cube centré à l'origine, de côté 1. Quatre sommets par face pour les normales et UV.
// Chaque face est ordonnée pour les triangles (0, 1, 2) et (0, 2, 3), vus de l'extérieur.
const CUBE_VERTICES: [Vertex3D; 24] = [
    // Avant (+Z)
    Vertex3D
{
    pos:    [-0.5, 0., 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., 0.5],
    normal: [0.0, 0.0, 1.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 1.0, 1.0, 1.0],
},
    // Arrière (-Z)
    Vertex3D
{
    pos:    [0.5, 0., -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [0.0, 1.0],
    color:  [1.0, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [1.0, 1.0],
    color:  [0.1, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [1.0, 0.0],
    color:  [0.1, 1.0, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., -0.5],
    normal: [0.0, 0.0, -1.0],
    uv:     [0.0, 0.0],
    color:  [1.0, 1.0, 0.1, 1.0],
},
    // Droite (+X)
    Vertex3D
{
    pos:    [0.5, 0., 0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [1.0, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., -0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., -0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 1.0, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., 0.5],
    normal: [1.0, 0.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [1.0, 1.0, 1.0, 1.0],
},
    // Gauche (-X)
    Vertex3D
{
    pos:    [-0.5, 0., -0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., 0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [0.1, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., 0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [0.1, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., -0.5],
    normal: [-1.0, 0.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 1.0, 0.1, 1.0],
},
    // Dessus (+Y)
    Vertex3D
{
    pos:    [-0.5, 0., 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., 0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 1.0, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 1.0, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., -0.5],
    normal: [0.0, 1.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 1.0, 0.1, 1.0],
},
    // Dessous (-Y)
    Vertex3D
{
    pos:    [-0.5, 0., -0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [0.0, 1.0],
    color:  [0.1, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., -0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [1.0, 1.0],
    color:  [1.0, 0.1, 0.1, 1.0],
},
    Vertex3D
{
    pos:    [0.5, 0., 0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [1.0, 0.0],
    color:  [1.0, 0.1, 1.0, 1.0],
},
    Vertex3D
{
    pos:    [-0.5, 0., 0.5],
    normal: [0.0, -1.0, 0.0],
    uv:     [0.0, 0.0],
    color:  [0.1, 0.1, 1.0, 1.0],
},
];

const NUM_CUBE_VERTICES: usize = CUBE_VERTICES.len();

pub struct Scene3dData
{
    pub(super) definition: Definition,
    pub(super) resolution: [u32; 2],
    pub scene_id:          Id<velum::Scene>,
    pub cam:               Camera3d,
    pub cam_uniform:       buffer::Buffer<Mat4, Uniform>,
    pub cube_transforms:   buffer::Buffer<Mat4, StorageRead>,
    pub cube_angle:        f32,
    pub cube_pos:          Vec3,
}

pub struct GpuCube
{
    transform: math::Mat4,
}

impl InstanceSource for GpuCube
{
    type Gpu = math::Mat4;

    fn gpu_data(&self) -> Self::Gpu
    {
        self.transform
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

/// Called once on the first selection of 3D. Register its resources here.
pub fn setup_3d_scene(
    context: &context::Context,
    velum: &mut velum::Velum,
    resources: &mut Resources,
    format: wgpu::TextureFormat,
    resolution: [u32; 2]
) -> SceneResult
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

    let allocator         = buffer::BufferAllocator::new(context);
    let cam_uniform       = buffer::uniform::<math::Mat4>(&allocator, 1).unwrap();
    let cam_buffer_region = BufferRegion::from_buffer(&cam_uniform).unwrap();

    let mut transforms = Vec::new();

    for _ in 0..100
    {
        transforms.push(Mat4::identity());
    }
    let transform_storage        = buffer::storage::<Mat4>(&allocator, 100).unwrap();
    let transform_storage_region = BufferRegion::from_buffer(&transform_storage).unwrap();

    buffer::write(&cam_uniform, 0, &[cam.build_view_proj()]);
    buffer::write(&transform_storage, 0, &transforms);

    data.insert(cam_buffer_region.clone());
    data.insert(transform_storage_region.clone());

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
            0 => backend::BindingResource::buffer(cam_buffer_region.clone()),
            1 => backend::BindingResource::buffer(transform_storage_region),
        ],
    };

    let texture = backend::texture::load(context, "assets/textures/thats-funny.webp").unwrap();
    let view    = backend::texture::view(&texture, &wgpu::TextureViewDescriptor::default());
    let sampler = backend::sampler::filtering(context, "Cube Texture Sampler").unwrap();
    // let cube_texture_bindings = velum::binding_set! {
    //     context: context,
    //     group: 1,
    //     entries: [
    //         0 => backend::BindingResource::Texture(view),
    //         1 => backend::BindingResource::Sampler(sampler.as_raw().clone())
    //     ],
    // };

    data.insert(cube_binding_set.clone());
    //     data.insert(cube_texture_bindings.clone());
    //
    let material = backend::material::create(pipeline_ctx, vec![cube_binding_set, /*cube_texture_bindings*/]).unwrap();

    let cube_objet = velum::backend::RenderObject
    {
        geometry:        cube_geo,
        material:        material,
        instances:       0..100,
        instance_stream: None,
        bindings:        vec![],
        phase:           PhaseId::OPAQUE,
        sort_key: backend::DrawSortKey
        {
            draw_order: 1,
            depth:      1.0
        }
    };

    let definition   = definition(context, format, cube_objet, cam_buffer_region)?;
    let mut renderer = velum::SceneRenderer::new();
    renderer.resize_graph(resolution, || definition.build())?;

    let cube_scene = velum.add_scene(velum::Scene
        {
            renderer,
            data,
        });

    velum.activate(cube_scene)?;

    resources.insert(Scene3dData
        {
            definition,
            resolution,
            scene_id: cube_scene,
            cam,
            cam_uniform,
            cube_transforms: transform_storage,
            cube_angle:      0.0,
            cube_pos:        Vec3::zero(),
        });

    Ok(())
}


use backend::graph::GraphError;
use backend::pipeline::{ComputePipeline, RenderPipeline};

velum::define_compute_operation! {
    Probe {
        pipeline: ComputePipeline,
        bindings: backend::bindings::BindingSet,
    }
    execute(this, pass, _data) {
        backend::pipeline::dispatch(&this.pipeline, &[this.bindings.clone().into()], [1,1,1], pass)?;
        Ok(())
    }
}

pub(super) struct Definition
{
    cube:    backend::RenderObject,
    camera:  BufferRegion,
    format:  wgpu::TextureFormat,
    present: RenderPipeline,
    probe:   ComputePipeline,
    sampler: wgpu::Sampler,
}

fn definition(
    context: &context::Context,
    format: wgpu::TextureFormat,
    cube: backend::RenderObject,
    camera: BufferRegion,
) -> Result<Definition, Box<dyn std::error::Error>>
{
    let present_shader = shader::from_wgsl(
        context,
        Some("Present 3D"),
        include_str!("../../../velum/assets/shaders/present.wgsl"),
    )?;
    let present_pipeline =
        backend::pipeline::create_render(context, backend::PipelineDescriptor::new(present_shader, format))?;
    let sampler = backend::sampler::filtering(context, "3D presentation sampler")
        .map_err(|error| backend::RenderError::new("3D presentation sampler", format!("{error:?}")))?
        .as_raw()
        .clone();

    let probe_shader = shader::from_wgsl(
        context,
        Some("Sample center pixel"),
        r#"
        @group(0) @binding(0) var source: texture_2d<f32>;
        @group(0) @binding(1) var<storage, read_write> pixel: vec4<f32>;
        @compute @workgroup_size(1) fn main() {
            pixel = textureLoad(source, vec2<i32>(textureDimensions(source) / 2u), 0);
        }
    "#,
    )?;
    let probe = backend::pipeline::create_compute(
        context,
        backend::pipeline::ComputePipelineDescriptor::new(backend::pipeline::ShaderEntry::new(
                probe_shader,
                "main",
            )),
    )?;
    Ok(Definition
        {
            cube,
            camera,
            format,
            present: present_pipeline,
            probe,
            sampler,
        })
}

impl Definition
{
    pub(super) fn build(&self) -> Result<RenderGraph, GraphError>
    {
        let context    = self.present.context();
        let format     = self.format;
        let cube_objet = self.cube.clone();
        let mut graph  = RenderGraph::new(context);
        let camera     = graph.import_buffer(self.camera.clone());
        let cube_op = CubeOperation
        {
            object: cube_objet
        };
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
        let color = wgpu::TextureDescriptor
        {
            label: None,
            format,
            dimension:       wgpu::TextureDimension::D2,
            sample_count:    1,
            usage:           wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            mip_level_count: 1,
            size,
            view_formats: &[],
        };
        let interm_texture = graph.create_surface_texture(color.clone(), [1.0; 2]);
        graph.full_overwrite(interm_texture);
        graph.export(depth);

        graph.add(RenderNode
            {
                label:          "Cube Pass".into(),
                read:           vec![camera],
                write:          vec![interm_texture, depth],
                always_execute: false,
                pass: PassContext::Render
                {
                    label: Some("Cube Pass"),
                    attachement: RenderAttachement
                    {
                        colors: vec![Some(ColorAttachement {
                        target: PassTarget::Offscreen(interm_texture),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                        depth: Some(DepthAttachement
                            {
                                target: depth,
                                ops: wgpu::Operations
                                {
                                    load:  wgpu::LoadOp::Clear(1.0),
                                    store: wgpu::StoreOp::Store,
                                },
                            }),
                    },
                    operation: GraphOperation::Ready(Box::new(cube_op)),
                },
            });

        let mut source_id = interm_texture;
        for stage in 0..4
        {
            let interm_texture = source_id;
            if stage     == 0
                || stage == 2
            {
                let buffer = graph.create_buffer(buffer::BufferDescriptor
                    {
                        label: Some("Center pixel".into()),
                        size:  16,
                        usage: wgpu::BufferUsages::STORAGE,
                    });
                graph.full_overwrite(buffer);
                let pipeline = self.probe.clone();
                graph.add(RenderNode
                    {
                        label:          "Probe".into(),
                        read:           vec![source_id],
                        write:          vec![buffer],
                        always_execute: true,
                        pass: PassContext::Compute
                        {
                            label: Some("Probe"),
                            operation: GraphOperation::Deferred(Box::new(move |resources|
                                    {
                                        let bindings = velum::try_binding_set! {
                                context: pipeline.context(), group: 0,
                                entries: [
                                    0 => backend::BindingResource::Texture(backend::texture::view(
                                        resources.texture(interm_texture)?, &Default::default())),
                                    1 => backend::BindingResource::buffer(resources.buffer(buffer)?.clone()),
                                ],
                            }?;
                                        Ok(Box::new(ProbeOperation
                                                {
                                                    pipeline,
                                                    bindings
                                                }))
                                    })),
                        },
                    });
            }
            let present_pipeline = self.present.clone();
            let sampler          = self.sampler.clone();
            let mut write        = vec![];
            let target = if stage == 3
            {
                PassTarget::Surface
            }
            else
            {
                let next = graph.create_surface_texture(color.clone(), [1.0; 2]);
                graph.full_overwrite(next);
                write.push(next);
                if stage != 1
                {
                    source_id = next;
                }
                // stage 1 is deliberately dead
                PassTarget::Offscreen(next)
            };
            graph.add(RenderNode
                {
                    label: "Present 3D".into(),
                    write,
                    read: vec![interm_texture],
                    pass: PassContext::Render
                    {
                        label: Some("Present 3D"),
                        attachement: RenderAttachement
                        {
                            colors: vec![Some(ColorAttachement {
                            target,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                            depth: None,
                        },
                        operation: GraphOperation::Deferred(Box::new(move |resources|
                                {
                                    let source = resources.texture(interm_texture)?;
                                    let bindings = velum::try_binding_set! {
                            context: present_pipeline.context(),
                          group: 0,
                          entries: [
                              0 => backend::BindingResource::Texture(backend::texture::view(
                                  source,
                                  &wgpu::TextureViewDescriptor::default(),
                              )),
                              1 => backend::BindingResource::Sampler(sampler),
                          ],
                        }?;
                                    Ok(Box::new(velum::effects::present::PresentOperation
                                            {
                                                pipeline: present_pipeline,
                                                source:   bindings,
                                            }))
                                })),
                    },
                    always_execute: false,
                });
        }
        Ok(graph)
    }
}

#[cfg(test)]
fn exercise_graph(context: &context::Context, readback: bool)
{
    let mut velum     = velum::Velum::new();
    let mut resources = Resources::new();
    let format        = wgpu::TextureFormat::Rgba8Unorm;
    setup_3d_scene(context, &mut velum, &mut resources, format, [64, 64]).unwrap();
    let scene      = resources.read_resource::<Scene3dData>();
    let entry      = velum.scene_mut(scene.scene_id).unwrap();
    let mut copies = Vec::new();
    for width in [64, 64, 128, 128]
    {
        entry
            .renderer
            .resize_graph([width, 64], || scene.definition.build())
            .unwrap();
        let stats = entry.renderer.graph().unwrap().stats;
        assert_eq!(
            (stats.culled_passes, stats.textures, stats.buffers, stats.reuses),
            (1, 3, 1, 2)
        );
        let target = backend::texture::create(
            context,
            &wgpu::TextureDescriptor
            {
                label: None,
                size: wgpu::Extent3d
                {
                    width,
                    height:                64,
                    depth_or_array_layers: 1,
                },
                dimension: wgpu::TextureDimension::D2,
                format,
                usage:           wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                sample_count:    1,
                mip_level_count: 1,
                view_formats:    &[],
            },
        );
        let mut encoder = backend::encoder::CommandEncoder::new(context, None);
        entry
            .renderer
            .execute_into(&mut encoder, target.view(), &mut entry.data)
            .unwrap();
        backend::encoder::submit(encoder.finish());
        if readback
        {
            let buffer = context
                .device()
                .create_buffer(&wgpu::BufferDescriptor
                {
                    label:              None,
                    size:               u64::from(width) * 64 * 4,
                    usage:              wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            let mut copy = context.device().create_command_encoder(&Default::default());
            copy.copy_texture_to_buffer(
                target.as_raw().as_image_copy(),
                wgpu::TexelCopyBufferInfo
                {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout
                    {
                        offset:         0,
                        bytes_per_row:  Some(width * 4),
                        rows_per_image: None,
                    },
                },
                target.as_raw().size(),
            );
            context.queue().submit([copy.finish()]);
            copies.push(buffer);
        }
    }
    let mut previous = Vec::new();
    for buffer in copies
    {
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| tx.send(r).unwrap());
        context
            .device()
            .poll(wgpu::PollType::Wait
            {
                submission_index: None,
                timeout:          Some(std::time::Duration::from_secs(10)),
            })
            .unwrap();
        rx.recv().unwrap().unwrap();
        let pixels = buffer.get_mapped_range(..).unwrap().to_vec();
        buffer.unmap();
        assert!(pixels.chunks_exact(4).any(|p| p[..3] != [0, 0, 0]));
        if previous.len() == pixels.len()
        {
            assert_eq!(previous, pixels);
        }
        previous = pixels;
    }
}

#[test]
fn graph_demo_noop()
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    exercise_graph(&context::from_raw(device, queue), false);
}

#[test]
#[ignore = "Requires a GPU adapter"]
fn graph_demo_gpu() {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let gpu = pollster::block_on(context::create(&adapter, &Default::default())).unwrap();
    exercise_graph(&gpu, true);
    gpu.device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        })
        .unwrap();
}
