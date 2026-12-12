use crate::api::scene::RenderData;
use crate::api::scene_renderer;
use crate::api::scene_renderer::EffectSource;
use crate::core::OwnedResource;
use crate::core::ResourceHandle;
use crate::effects::blur::BlurEffect;
use std::{sync::Arc, vec};

use crate::effects::{RenderEffect, composite::CompositionOperation, present::PresentOperation};
use super::render::{ParticleOperation, SceneOperation, SceneTextOperation};

use super::{instance::Dummy, resources::*};
use crate::api::Velum;
use crate::api::scene::Scene;
use crate::backend::target::{self, RenderTargetDescriptor, TargetSize};
use crate::{
    backend::{self, buffer, pass, pass::PassTarget, context,},
    camera::Camera2D,
    core::Resources,
    geometry::{Vertex, VertexFormat},
    particle::{
        self, EffectDescription, EmitterSettings,
        modules::{
            ColorOverLifetime, ConeVelocity, Drag, Gravity, InitAngularVelocity, InitPosition,
            InitRotation, IntegratePosition, IntegrateRotation, NoiseForce, PositionShape,
            RandomLifetime, RenderShape, ScaleOverLifetime, SpawnRegion, UpdateAge, WithRotation,
        },
    },
};

pub fn initialize(velum: &mut Velum, resources: &mut Resources, format: wgpu::TextureFormat, resolution: [u32; 2],)
{
    let mut data           = RenderData::new();
    let mut scene_textures = Vec::new();
    let texture_shader = backend::try_shader(
        None,
        "Texture Shader",
        include_str!("../../../velum/assets/shaders/texture.wgsl"),
    )
        .unwrap();
    let mesh_shader = backend::try_shader(
        None,
        "Mesh Shader",
        include_str!("../../../velum/assets/shaders/mesh.wgsl"),
    )
        .unwrap();

    let tex_array_shader = backend::try_shader(
        None,
        "Texture array",
        include_str!("../../../velum/assets/shaders/texture_array.wgsl"),
    )
        .unwrap();

    let rand = |min: f32, max: f32| rand::random_range(min..max);

    let mut instance_data = Vec::new();

    let texture_a = backend::load_texture(None, "Drole", "assets/textures/image2.webp").unwrap();
    let texture_b =
        backend::load_texture(None, "Drole2", "assets/textures/thats-funny.webp").unwrap();

    let (id_a, _) = backend::register_texture(None, texture_a);
    let id_a      = id_a.share();
    scene_textures.push(id_a.clone());
    let id_a      = id_a.id();
    let (id_b, _) = backend::register_texture(None, texture_b);
    let id_b      = id_b.share();
    scene_textures.push(id_b.clone());
    let id_b = id_b.id();

    let path = vec![
        "assets/textures/idle/IDLE0.png",
        "assets/textures/idle/IDLE1.png",
        "assets/textures/idle/IDLE2.png",
        "assets/textures/idle/IDLE3.png",
        "assets/textures/idle/IDLE4.png",
        "assets/textures/idle/IDLE5.png",
        "assets/textures/idle/IDLE6.png",
    ];
    let texture_array       = backend::load_texture_array(None, "text array", &path).unwrap();
    let (id_tex_array_a, _) = backend::register_texture_array(None, texture_array).unwrap();
    let id_tex_array_a      = id_tex_array_a.share();
    scene_textures.push(id_tex_array_a.clone());
    let id_tex_array_a = id_tex_array_a.id();

    let path_b = vec![
        "assets/textures/run/RUN0.png",
        "assets/textures/run/RUN1.png",
        "assets/textures/run/RUN2.png",
        "assets/textures/run/RUN3.png",
        "assets/textures/run/RUN4.png",
        "assets/textures/run/RUN5.png",
        "assets/textures/run/RUN6.png",
        "assets/textures/run/RUN7.png",
    ];

    let tex_array_b         = backend::load_texture_array(None, "Run", &path_b).unwrap();
    let (id_tex_array_b, _) = backend::register_texture_array(None, tex_array_b).unwrap();
    let id_tex_array_b      = id_tex_array_b.share();
    scene_textures.push(id_tex_array_b.clone());
    let id_tex_array_b = id_tex_array_b.id();

    let path_c = vec![
        "assets/textures/attack/ATTACK2_0.png",
        "assets/textures/attack/ATTACK2_1.png",
        "assets/textures/attack/ATTACK2_2.png",
        "assets/textures/attack/ATTACK2_3.png",
        "assets/textures/attack/ATTACK2_4.png",
    ];

    let tex_array_c         = backend::load_texture_array(None, "Attack", &path_c).unwrap();
    let (id_tex_array_c, _) = backend::register_texture_array(None, tex_array_c).unwrap();
    let id_tex_array_c      = id_tex_array_c.share();
    scene_textures.push(id_tex_array_c.clone());
    let id_tex_array_c = id_tex_array_c.id();

    let (rect_mesh, _) = crate::geometry::create_rect_vertices();
    let (circle_mesh, _) =
        crate::geometry::create_circle_vertices(crate::geometry::CircleOptions::default());
    let (triangle_mesh, _) = crate::geometry::create_triangle_vertices();
    let rectangle          = backend::shape::register(None, rect_mesh.clone());
    let rectangle          = keep(&mut data, rectangle);
    let circle             = backend::shape::register(None, circle_mesh.clone());
    let circle             = keep(&mut data, circle);
    let triangle           = backend::shape::register(None, triangle_mesh);
    let triangle           = keep(&mut data, triangle);

    let inst_1 = Dummy
    {
        ground_y: 0.0,
        mesh:     rectangle,
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Separate
        {
            texture: id_a,
            indices: 0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_1);

    let inst_2 = Dummy
    {
        ground_y: 0.0,
        mesh:     rectangle,
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Separate
        {
            texture: id_b,
            indices: 0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_2);

    let inst_3 = Dummy
    {
        ground_y: 0.0,
        mesh:     rectangle,
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Animated
        {
            texture:       id_tex_array_a,
            layers:        0..7,
            current_layer: 0,
            elapsed:       0.0,
            indices:       0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_3);

    let inst_4 = Dummy
    {
        ground_y: 0.0,
        mesh:     rectangle,
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Animated
        {
            texture:       id_tex_array_b,
            layers:        0..8,
            current_layer: 0,
            elapsed:       0.0,
            indices:       0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_4);

    let inst_5 = Dummy
    {
        ground_y: 0.0,
        mesh:     rectangle,
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Animated
        {
            texture:       id_tex_array_c,
            layers:        0..5,
            current_layer: 0,
            elapsed:       0.0,
            indices:       0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_5);

    let atlas =
        backend::load_texture(None, "Atlas player", "assets/textures/spritesheet.png").unwrap();
    let regions = backend::build_atlas_region(
        "assets/textures/sprites.json",
        [atlas.width(), atlas.height()],
    )
        .unwrap();

    let (id_atlas, ids_regions) = backend::register_atlas(None, atlas, regions);
    let id_atlas                = id_atlas.share();
    scene_textures.push(id_atlas.clone());
    let id_atlas = id_atlas.id();

    let inst_6 = Dummy
    {
        ground_y: 0.0,
        mesh:     rectangle,
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Atlas
        {
            texture: id_atlas,
            region:  ids_regions[0],
            indices: 0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_6);

    for instance in &mut instance_data
    {
        instance.ground_y = instance.scale[1] * 0.5;
    }

    let allocator = buffer::BufferAllocator::new(&context::context(None));
    let instance_buffer =
        buffer::storage::<backend::RenderInstance>(&allocator, instance_data.len() as u64)
            .expect("Impossible d'allouer le buffer d'instances");
    data.insert(instance_buffer.clone());

    let vertex_buffer = buffer::storage_vertex::<Vertex>(&allocator, 50)
        .expect("Impossible d'allouer le buffer de sommets");
    data.insert(vertex_buffer.clone());
    let index_buffer =
        buffer::index::<u32>(&allocator, 144).expect("Impossible d'allouer le buffer d'indices");
    data.insert(index_buffer.clone());

    let render_instances: Vec<_> = instance_data
        .iter()
        .map(backend::SpriteInstance::render_instance)
        .collect();

    backend::write_buffer(&instance_buffer, 0, &render_instances);
    backend::write_buffer(&vertex_buffer, 0, rect_mesh.vertices());
    backend::write_buffer(&index_buffer, 0, rect_mesh.indices());

    let index_count = rect_mesh.indices().len() as u32;

    let cam_buff =
        buffer::uniform::<math::Mat4>(&allocator, 1).expect("Impossible d'allouer le buffer de caméra");
    let cam_shared = cam_buff.clone();
    let cam_buff   = cam_shared.clone();
    data.insert(cam_shared.clone());

    let camera = backend::bindings::try_register(backend::BindingSet
        {
            context: None,
            group:   1,
            entries: vec![(
            0,
            backend::BindingResource::buffer(
                backend::BufferRegion::from_buffer(&cam_shared).expect("Valid camera allocation"),
            ),
        )],
        })
        .expect("Valid camera binding")
        .share();
    let mesh_pipe_ctx = scene_context(
        format,
        mesh_shader.clone(),
        None,
        false,
        vec![camera.clone()],
    );
    let texture_pipe_ctx = scene_context(
        format,
        texture_shader.clone(),
        Some(false),
        false,
        vec![camera.clone()],
    );
    let tex_array_pipe_ctx = scene_context(
        format,
        tex_array_shader.clone(),
        Some(true),
        false,
        vec![camera.clone()],
    );
    let cam = Camera2D::new();

    resources.insert(InstanceBuffer(instance_buffer));
    resources.insert(IndexBuffer(index_buffer));
    resources.insert(VertexBuffer(vertex_buffer));
    resources.insert(ScenePipeline::default());
    let particle_pipelines = ScenePipelines
    {
        mesh:          mesh_pipe_ctx.id(),
        texture:       texture_pipe_ctx.id(),
        texture_array: tex_array_pipe_ctx.id(),
    };
    data.insert((mesh_pipe_ctx, texture_pipe_ctx, tex_array_pipe_ctx));
    let mesh_template = scene_context(format, mesh_shader, None, true, vec![camera.clone()]);
    let texture_template = scene_context(
        format,
        texture_shader,
        Some(false),
        true,
        vec![camera.clone()],
    );
    let array_template = scene_context(format, tex_array_shader, Some(true), true, vec![camera]);
    let mesh_material = keep(
        &mut data,
        backend::material::try_register(backend::Material
            {
                context:  mesh_template,
                bindings: vec![],
            })
            .expect("Valid scene material"),
    );
    let mut sprite_materials = std::collections::HashMap::new();
    for texture in scene_textures
    {
        let is_array = matches!(
            backend::texture::get(texture.id()).unwrap().as_ref(),
            backend::texture::TextureResource::Array(_)
        );
        let template = if is_array
        {
            array_template.clone()
        }
        else
        {
            texture_template.clone()
        };
        let id = texture.id();
        let material = backend::standard::try_sprite_material(
            template,
            texture,
            backend::standard::Slots::default(),
        )
            .expect("Valid scene sprite material");
        sprite_materials.insert(id, keep(&mut data, material));
    }
    let materials = SceneMaterials
    {
        mesh:    mesh_material,
        sprites: sprite_materials,
    };
    let geometry    = backend::shape::geometry(rectangle).expect("Registered quad");
    let geometry_id = geometry.id();
    data.insert(geometry);

    resources.insert(CamBuffer(cam_buff));
    resources.insert(cam);

    let instances = data.insert(InstanceData
        {
            data: instance_data,
        });

    resources.insert(IndexCount(index_count));
    resources.insert(RectMesh(rectangle));
    resources.insert(CircleMesh(circle));
    resources.insert(TriangleMesh(triangle));

    let world_label = backend::text::register(backend::text::TextDescription
        {
            content:     "Origine du monde",
            font_size:   18.0,
            line_height: 24.0,
            ..Default::default()
        })
        .expect("Impossible de creer le texte monde");
    let world_label = keep(&mut data, world_label);

    let hud_label = backend::text::register(backend::text::TextDescription
        {
            content:     "WASD : deplacer la camera",
            font_size:   18.0,
            line_height: 24.0,
            ..Default::default()
        })
        .expect("Impossible de creer le texte ecran");
    let hud_label = keep(&mut data, hud_label);

    let mut world_text = backend::text::Text::new(world_label, backend::text::TextSpace::World);
    world_text.position = [0.0, -40.0];
    world_text.anchor   = [0.5, 1.0];
    world_text.color    = [1.0, 0.85, 0.3, 1.0];

    let mut hud_text = backend::text::Text::new(hud_label, backend::text::TextSpace::Screen);
    hud_text.position = [20.0, 20.0];

    let texts            = data.insert(vec![world_text, hud_text]);
    let text_batch_owner = backend::text::create_batch().expect("Text batch");
    let text_batch       = text_batch_owner.id();
    data.insert(text_batch_owner);

    let target = target::register(
        None,
        RenderTargetDescriptor
        {
            label: "Scene",
            size: TargetSize::Window
            {
                width:  resolution[0],
                height: resolution[1],
            },
            format,
            usage:        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            sample_count: 1,
        },
    );
    let target = keep(&mut data, target);

    let particle_target = target::register(
        None,
        RenderTargetDescriptor
        {
            label: "Particles source",
            size: TargetSize::Window
            {
                width:  resolution[0],
                height: resolution[1],
            },
            format,
            usage:        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            sample_count: 1,
        },
    );
    let particle_target = keep(&mut data, particle_target);
    let mut blur        = crate::effects::blur::BlurEffect::new(format, resolution);
    blur
        .set_input(crate::effects::blur::BlurEffect::SOURCE, particle_target)
        .expect("Valid blur input");
    let present     = crate::effects::present::PresentEffect::new(target, format);
    let composition = crate::effects::composite::CompositeEffect::new(blur.output(), format);

    let mode = data.insert(*resources.read_resource::<ScenePipeline>());

    let operation = SceneOperation
    {
        phase: backend::RenderPhase::new(
            backend::PhaseId::OPAQUE,
            backend::SortPolicy::PreserveOrder,
        ),
        mode,
        materials,
        geometry:  geometry_id,
        instances: instances,
    };

    let present_operation = PresentOperation
    {
        pipeline: present.pipeline.id(),
        source:   present.source.id(),
    };

    let particle_op = ParticleOperation
    {
        pipelines: particle_pipelines,
        geometry:  geometry_id,
    };

    let composition_op = CompositionOperation
    {
        pipeline: composition.pipeline.id(),
        source:   composition.source.id(),
    };

    let depth = backend::depth::DepthTarget::new(resolution);

    let mut renderer = scene_renderer::renderer();
    renderer.add_pass(
        pass::render(
            Some("Scene objects"),
            PassTarget::Offscreen(target),
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            operation,
            true,
        )
            .with_depth(depth.id()),
    );
    renderer.add_pass(pass::render(
            Some("Scene text"),
            PassTarget::Offscreen(target),
            wgpu::LoadOp::Load,
            SceneTextOperation
            {
                batch: text_batch
            },
            true,
        ));
    renderer.add_pass(pass::render(
            Some("Particles"),
            PassTarget::Offscreen(particle_target),
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            particle_op,
            true,
        ));
    let mut renderer = renderer.build();
    let blur_id      = renderer.add_effect(blur);
    renderer
        .connect(
        blur_id,
        BlurEffect::SOURCE,
        EffectSource::Target(particle_target),
    )
        .expect("Valid blur connection");
    renderer
        .append_effect(blur_id)
        .expect("Valid blur schedule");
    renderer.add_pass(pass::render(
            Some("Particle composition"),
            PassTarget::Offscreen(target),
            wgpu::LoadOp::Load,
            composition_op,
            true,
        ));
    renderer.add_pass(pass::render(
            Some("Present"),
            PassTarget::Surface,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            present_operation,
            true,
        ));

    data.insert(depth);
    data.insert(present);
    let composition = data.insert(composition);
    let scene = Scene
    {
        renderer,
        data
    };
    let scene = velum.add_scene(scene);
    velum.activate(scene).expect("Scene must be registered");

    resources.insert(SceneRendering
        {
            scene,
            mode,
            instances,
            texts,
            text_batch,
            blur: blur_id,
            composition,
        });

    let bubble = backend::load_texture(
        None,
        "bubble",
        "assets/textures/Bubbles/Coloured/128x128/bubble_4.png",
    )
        .unwrap();

    let (bubble_owner, _) = backend::register_texture(None, bubble);
    velum.scene_mut(scene).unwrap().data.insert(bubble_owner);

    let effect = particle::spawn_effect(
        Arc::new(EffectDescription
            {
                // Une seconde d'émission par bouffée, puis une pause avant la suivante.
                emitter: EmitterSettings::burst(10_000, 4.5),
                init_modules: vec![
                Box::new(InitPosition {
                    shape: PositionShape::Circle {
                        center: [0.0; 2],
                        radius: 18.0,
                    },
                    region: SpawnRegion::Volume,
                }),
                Box::new(ConeVelocity {
                    // L'axe Y de la caméra pointe vers le bas.
                    direction: -std::f32::consts::FRAC_PI_2,
                    spread: 0.45,
                    min_speed: 65.0,
                    max_speed: 110.0,
                }),
                Box::new(InitRotation {
                    min: -0.3,
                    max: 0.3,
                }),
                Box::new(InitAngularVelocity {
                    min: -0.4,
                    max: 0.4,
                }),
                Box::new(RandomLifetime { min: 2.2, max: 3.2 }),
            ],
                update_modules: vec![
                Box::new(UpdateAge),
                // Une poussée vers le haut et du bruit simulent la flottabilité.
                Box::new(Gravity {
                    acceleration: [0.0, -24.0],
                }),
                Box::new(NoiseForce {
                    strength: 28.0,
                    frequency: 0.025,
                    seed: 42,
                }),
                Box::new(Drag { coefficient: 0.35 }),
                Box::new(IntegratePosition),
                Box::new(IntegrateRotation),
                Box::new(ScaleOverLifetime {
                    start: [5.0; 2],
                    end: [15.0; 2],
                }),
                Box::new(ColorOverLifetime {
                    start: [0.5, 0.5, 0.5, 0.85],
                    end: [0.75, 0.9, 1.0, 0.0],
                }),
            ],
                render_modules: vec![Box::new(WithRotation(RenderShape {
                mesh: rectangle,
                indices: 0..index_count,
            }))],
            }),
        [30.0, 200.0],
    );
    resources.insert(super::resources::ParticleControls
        {
            effect: effect.id(),
            paused: false,
        });
    velum.scene_mut(scene).unwrap().data.insert(effect);
}

fn keep<H: ResourceHandle>(data: &mut RenderData, owner: OwnedResource<H>) -> H
{
    let id = owner.id();
    data.insert(owner);
    id
}

/// Opaque scene objects retain their cutout shader and depth behavior.
fn scene_context(
    format: wgpu::TextureFormat,
    shader: wgpu::ShaderModule,
    array: Option<bool>,
    cutout: bool,
    bindings: Vec<crate::core::SharedResource<backend::BindingSetId>>,
) -> crate::core::SharedResource<backend::PipelineId>
{
    use backend::{BindingSchema, GroupSchema, bindings};
    let mut template =
        backend::PipelineDescriptor::fullscreen(None, "Scene cutout", shader, format);
    if cutout
    {
        template.fragment.as_mut().unwrap().entry_point = "fs_cutout".into();
    }
    else
    {
        template.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);
    }
    template.vertex_layouts = vec![Some(Vertex::layout().into())];
    template.depth_stencil  = cutout.then(backend::depth::opaque_state);
    template.schema = BindingSchema
    {
        groups: vec![
            GroupSchema {
                index: 0,
                entries: vec![bindings::buffer_entry(
                    0,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BufferBindingType::Storage { read_only: true },
                    if cutout {
                        std::mem::size_of::<backend::RenderInstance>() as u64
                    } else {
                        0
                    },
                    false,
                )],
            },
            GroupSchema {
                index: 1,
                entries: vec![bindings::buffer_entry(
                    0,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    wgpu::BufferBindingType::Uniform,
                    64,
                    false,
                )],
            },
        ],
    };
    if let Some(array) = array
    {
        template
            .schema
            .groups
            .push(GroupSchema
            {
                index: 2,
                entries: vec![
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: if array {
                            wgpu::TextureViewDimension::D2Array
                        } else {
                            wgpu::TextureViewDimension::D2
                        },
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
            });
    }
    backend::pipeline::try_register(template, bindings)
        .expect("Valid scene template")
        .share()
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    #[ignore = "Requires a GPU adapter and demo assets"]
    fn scene_object_phase_renders_meshes_and_all_sprite_kinds() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        backend::context::init_with_adapter(&adapter).unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        backend::text::init(format).unwrap();
        let resolution = [320, 180];
        let mut velum = Velum::new();
        let mut resources = Resources::new();
        initialize(&mut velum, &mut resources, format, resolution);
        particle::update_effects(1.0 / 60.0);
        let rendering = resources.read_resource::<SceneRendering>();
        let scene = velum.scene_mut(rendering.scene).unwrap();
        let camera = resources.read_resource::<Camera2D>();
        let camera_buffer = resources.read_resource::<CamBuffer>();
        backend::write_buffer(&**camera_buffer, 0, &[camera.get_view_proj(320., 180.)]);
        let output = backend::context::device(None).create_texture(&wgpu::TextureDescriptor {
            label: Some("Scene migration regression"),
            size: wgpu::Extent3d {
                width: 320,
                height: 180,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        for mode in [ScenePipeline::Mesh, ScenePipeline::Texture] {
            let mut frame = backend::renderer::OffscreenFrame::new(
                None,
                output.create_view(&Default::default()),
            )
            .unwrap();
            *scene.data.require_mut(rendering.mode).unwrap() = mode;
            particle::prepare_registered_effects();
            backend::text::prepare(
                rendering.text_batch,
                scene.data.require(rendering.texts).unwrap(),
                &backend::text::TextView {
                    resolution,
                    scale_factor: 1.,
                    camera: &camera,
                },
            )
            .unwrap();
            frame.execute(&mut scene.renderer, &mut scene.data).unwrap();
            let report = frame.finish();
            assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
            assert!(
                report.instances > 6,
                "Scene objects and emitted particles must be submitted"
            );
        }
    }
}
