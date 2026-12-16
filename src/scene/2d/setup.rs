use velum::backend::shader;

use crate::api::scene::RenderData;
use crate::api::scene_renderer;
use crate::api::scene_renderer::EffectSource;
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
            RandomLifetime, RenderGeometry, ScaleOverLifetime, SpawnRegion, UpdateAge,
        },
    },
};

pub fn initialize(context: &context::Context, velum: &mut Velum, resources: &mut Resources, format: wgpu::TextureFormat, resolution: [u32; 2],)
{
    let mut data           = RenderData::new();
    let mut scene_textures = Vec::new();
    let texture_shader = shader::from_wgsl(
        context,
        Some("Texture Shader"),
        include_str!("../../../velum/assets/shaders/texture.wgsl")
    )
        .expect("Failed to load texture shader");
    let mesh_shader = shader::from_wgsl(
        context,
        Some("Texture Shader"),
        include_str!("../../../velum/assets/shaders/mesh.wgsl")
    )
        .expect("Failed to load mesh shader");
    let tex_array_shader = shader::from_wgsl(
        context,
        Some("Texture Array"),
        include_str!("../../../velum/assets/shaders/texture_array.wgsl")
    )
        .expect("Failed to load texture array shader");

    let rand = |min: f32, max: f32| rand::random_range(min..max);

    let mut instance_data = Vec::new();

    let texture_a = backend::texture::load(context, "assets/textures/image2.webp").unwrap();
    let texture_b =
        backend::texture::load(context, "assets/textures/thats-funny.webp").unwrap();

    let id_a = backend::sprite_texture(texture_a).unwrap();
    scene_textures.push(id_a.clone());
    let id_b = backend::sprite_texture(texture_b).unwrap();
    scene_textures.push(id_b.clone());

    let path = vec![
        "assets/textures/idle/IDLE0.png",
        "assets/textures/idle/IDLE1.png",
        "assets/textures/idle/IDLE2.png",
        "assets/textures/idle/IDLE3.png",
        "assets/textures/idle/IDLE4.png",
        "assets/textures/idle/IDLE5.png",
        "assets/textures/idle/IDLE6.png",
    ];
    let texture_array  = backend::texture::load_array(context, &path).unwrap();
    let id_tex_array_a = backend::sprite_array(texture_array).unwrap();
    scene_textures.push(id_tex_array_a.clone());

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

    let tex_array_b    = backend::texture::load_array(context, &path_b).unwrap();
    let id_tex_array_b = backend::sprite_array(tex_array_b).unwrap();
    scene_textures.push(id_tex_array_b.clone());

    let path_c = vec![
        "assets/textures/attack/ATTACK2_0.png",
        "assets/textures/attack/ATTACK2_1.png",
        "assets/textures/attack/ATTACK2_2.png",
        "assets/textures/attack/ATTACK2_3.png",
        "assets/textures/attack/ATTACK2_4.png",
    ];

    let tex_array_c    = backend::texture::load_array(context, &path_c).unwrap();
    let id_tex_array_c = backend::sprite_array(tex_array_c).unwrap();
    scene_textures.push(id_tex_array_c.clone());

    let (rect_mesh, _) = crate::geometry::create_rect_vertices();
    let (circle_mesh, _) =
        crate::geometry::create_circle_vertices(crate::geometry::CircleOptions::default());
    let (triangle_mesh, _) = crate::geometry::create_triangle_vertices();
    let mesh_allocator = buffer::BufferAllocator::new(context);
    let rectangle = Arc::new(backend::geometry::from_mesh(&mesh_allocator, &rect_mesh).expect("Valid quad"));
    let circle = Arc::new(backend::geometry::from_mesh(&mesh_allocator, &circle_mesh).expect("Valid circle"));
    let triangle = Arc::new(backend::geometry::from_mesh(&mesh_allocator, &triangle_mesh).expect("Valid triangle"));

    let inst_1 = Dummy
    {
        ground_y: 0.0,
        geometry: rectangle.clone(),
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Separate
        {
            texture: id_a.clone(),
            indices: 0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_1);

    let inst_2 = Dummy
    {
        ground_y: 0.0,
        geometry: rectangle.clone(),
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Separate
        {
            texture: id_b.clone(),
            indices: 0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_2);

    let inst_3 = Dummy
    {
        ground_y: 0.0,
        geometry: rectangle.clone(),
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Animated
        {
            texture:       id_tex_array_a.clone(),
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
        geometry: rectangle.clone(),
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Animated
        {
            texture:       id_tex_array_b.clone(),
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
        geometry: rectangle.clone(),
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Animated
        {
            texture:       id_tex_array_c.clone(),
            layers:        0..5,
            current_layer: 0,
            elapsed:       0.0,
            indices:       0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_5);

    let atlas = backend::texture::load_atlas(context, "assets/textures/spritesheet.png", "assets/textures/sprites.json")
        .unwrap();
    let atlas_region = atlas.region_at(0).unwrap();
    let id_atlas     = backend::sprite_atlas(atlas).unwrap();
    scene_textures.push(id_atlas.clone());

    let inst_6 = Dummy
    {
        ground_y: 0.0,
        geometry: rectangle.clone(),
        color:    [rand(0.0, 1.0), rand(0.0, 1.0), rand(0.0, 1.0), 1.0],
        scale:    [100.0, 100.0],
        offset:   [rand(-300.0, 300.0), rand(-200.0, 200.0)],
        sprite: backend::Sprite::Atlas
        {
            texture: id_atlas.clone(),
            region:  atlas_region,
            indices: 0..rect_mesh.indices().len() as u32,
        },
    };
    instance_data.push(inst_6);

    for instance in &mut instance_data
    {
        instance.ground_y = instance.scale[1] * 0.5;
    }

    let allocator = buffer::BufferAllocator::new(context);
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

    backend::write(&instance_buffer, 0, &render_instances);
    backend::write(&vertex_buffer, 0, rect_mesh.vertices());
    backend::write(&index_buffer, 0, rect_mesh.indices());

    let index_count = rect_mesh.indices().len() as u32;

    let cam_buff =
        buffer::uniform::<math::Mat4>(&allocator, 1).expect("Impossible d'allouer le buffer de caméra");
    let cam_shared = cam_buff.clone();
    let cam_buff   = cam_shared.clone();
    data.insert(cam_shared.clone());

    let camera = backend::bindings::create(context, 1, vec![(
            0,
            backend::BindingResource::buffer(
                backend::BufferRegion::from_buffer(&cam_shared).expect("Valid camera allocation"),
            ),
        )])
        .expect("Valid camera binding");
    let mesh_pipe_ctx = scene_context(
        format,
        mesh_shader.clone(),
        false,
    );
    let texture_pipe_ctx = scene_context(
        format,
        texture_shader.clone(),
        false,
    );
    let tex_array_pipe_ctx = scene_context(
        format,
        tex_array_shader.clone(),
        false,
    );
    let cam = Camera2D::new();

    resources.insert(InstanceBuffer(instance_buffer));
    resources.insert(IndexBuffer(index_buffer));
    resources.insert(VertexBuffer(vertex_buffer));
    resources.insert(ScenePipeline::default());
    let particle_pipelines = ScenePipelines
    {
        camera:        camera.clone(),
        mesh:          mesh_pipe_ctx.clone(),
        texture:       texture_pipe_ctx.clone(),
        texture_array: tex_array_pipe_ctx.clone(),
    };
    data.insert((mesh_pipe_ctx, texture_pipe_ctx, tex_array_pipe_ctx));
    let mesh_template = scene_context(format, mesh_shader.clone(), true);
    let texture_template = scene_context(
        format,
        texture_shader.clone(),
        true,
    );
    let array_template = scene_context(format, tex_array_shader.clone(), true);
    let mesh_material = backend::material::create(mesh_template, vec![camera.clone()])
        .expect("Valid scene material");
    let mut sprite_materials = std::collections::HashMap::new();
    for texture in scene_textures
    {
        let is_array = matches!(
            texture.resource(),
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
        let id = texture.clone();
        let mut material = backend::standard::try_sprite_material(
            template,
            texture,
            backend::standard::Slots::default(),
        )
            .expect("Valid scene sprite material");
        let mut bindings = material.bindings().to_vec();
        bindings.push(camera.clone());
        let pipeline = material.pipeline().clone();
        backend::material::try_update(&mut material, pipeline, bindings).expect("Valid camera bindings");
        sprite_materials.insert(id, material);
    }
    let materials = SceneMaterials
    {
        mesh:    mesh_material,
        sprites: sprite_materials,
    };
    let geometry = rectangle.clone();

    resources.insert(CamBuffer(cam_buff));
    resources.insert(cam);

    let instances = data.insert(InstanceData
        {
            data: instance_data,
        });

    resources.insert(IndexCount(index_count));
    resources.insert(RectGeometry(rectangle.clone()));
    resources.insert(CircleGeometry(circle));
    resources.insert(TriangleGeometry(triangle));

    let text_system = backend::text::TextSystem::new(context, format);
    let world_label = backend::text::create(&text_system, backend::text::TextDescription
        {
            content:     "Origine du monde",
            font_size:   18.0,
            line_height: 24.0,
            ..Default::default()
        })
        .expect("Impossible de creer le texte monde");

    let hud_label = backend::text::create(&text_system, backend::text::TextDescription
        {
            content:     "WASD : deplacer la camera",
            font_size:   18.0,
            line_height: 24.0,
            ..Default::default()
        })
        .expect("Impossible de creer le texte ecran");

    let mut world_text = backend::text::Text::new(world_label, backend::text::TextSpace::World);
    world_text.position = [0.0, -40.0];
    world_text.anchor   = [0.5, 1.0];
    world_text.color    = [1.0, 0.85, 0.3, 1.0];

    let mut hud_text = backend::text::Text::new(hud_label, backend::text::TextSpace::Screen);
    hud_text.position = [20.0, 20.0];

    let texts            = data.insert(vec![world_text, hud_text]);
    let text_batch_owner = backend::text::create_batch(&text_system).expect("Text batch");
    let text_batch       = text_batch_owner.clone();
    data.insert(text_batch_owner);

    let target = target::create_target(context, &RenderTargetDescriptor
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
        }).expect("Invalid render target");


    let particle_target = target::create_target(context, &RenderTargetDescriptor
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
        }).expect("Invalid render target");

    let mut blur        = crate::effects::blur::BlurEffect::new(context, format, resolution);
    blur
        .set_input(crate::effects::blur::BlurEffect::SOURCE, particle_target.clone())
        .expect("Valid blur input");
    let present     = crate::effects::present::PresentEffect::new(target.clone(), format);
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
        geometry:  geometry.clone(),
        instances: instances,
    };

    let present_operation = PresentOperation
    {
        pipeline: present.pipeline.clone(),
        source:   present.source.clone(),
    };

    let particles = data.insert(particle::ParticleSystem::default());
    let particle_material = backend::material::create(particle_pipelines.mesh.clone(), vec![camera.clone()])
        .expect("Valid particle material");
    let particle_op = ParticleOperation
    {
        system: particles,
        phase: backend::RenderPhase::new(backend::PhaseId::TRANSPARENT, backend::SortPolicy::PreserveOrder),
    };

    let composition_op = CompositionOperation
    {
        pipeline: composition.pipeline.clone(),
        source:   composition.source.clone(),
    };

    let depth = backend::depth::DepthTarget::new(context, resolution);

    let window_targets = vec![target.clone(), particle_target.clone(), depth.target(), blur.target_a.clone(), blur.target_b.clone()];
    let mut renderer = scene_renderer::renderer();
    renderer.add_pass(
        pass::render(
            Some("Scene objects"),
            PassTarget::from(target.clone()),
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            operation,
            true,
        )
            .with_depth(depth.target()),
    );
    renderer.add_pass(pass::render(
            Some("Scene text"),
            PassTarget::from(target.clone()),
            wgpu::LoadOp::Load,
            SceneTextOperation
            {
                batch: text_batch.clone()
            },
            true,
        ));
    renderer.add_pass(pass::render(
            Some("Particles"),
            PassTarget::from(particle_target.clone()),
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
            PassTarget::from(target.clone()),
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
            window_targets,
            blur: blur_id,
            composition,
            particles,
        });

    let bubble = backend::texture::load(
        context,
        "assets/textures/Bubbles/Coloured/128x128/bubble_4.png",
    )
        .unwrap();

    let bubble_owner = backend::sprite_texture(bubble).unwrap();
    velum.scene_mut(scene).unwrap().data.insert(bubble_owner);

    let effect = particle::spawn_effect(
        velum.scene_mut(scene).unwrap().data.get_mut(particles).unwrap(),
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
                render_modules: vec![Box::new(RenderGeometry {
                object: backend::RenderObject::new(rectangle.clone(), particle_material),
                encode: particle_gpu_data,
            })],
            }),
        [30.0, 200.0],
    );
    resources.insert(super::resources::ParticleControls
        {
            effect,
        });
}

/// Opaque scene objects retain their cutout shader and depth behavior.
fn scene_context(
    format: wgpu::TextureFormat,
    shader: shader::Shader,
    cutout: bool,
) -> backend::pipeline::RenderPipeline
{
    let context = shader.context().clone();
    let mut template =
        backend::PipelineDescriptor::fullscreen("Scene cutout", shader, format);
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
    backend::pipeline::create_render(&context, template)
        .expect("Valid scene template")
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
        let context = pollster::block_on(context::create(&adapter, &Default::default())).unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let resolution = [320, 180];
        let mut velum = Velum::new();
        let mut resources = Resources::new();
        initialize(&context, &mut velum, &mut resources, format, resolution);
        let rendering = resources.read_resource::<SceneRendering>();
        let scene = velum.scene_mut(rendering.scene).unwrap();
        particle::update_effects(scene.data.get_mut(rendering.particles).unwrap(), 1.0 / 60.0);
        let camera = resources.read_resource::<Camera2D>();
        let camera_buffer = resources.read_resource::<CamBuffer>();
        backend::write(&**camera_buffer, 0, &[camera.get_view_proj(320., 180.)]);
        let output = context.device().create_texture(&wgpu::TextureDescriptor {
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
                &context,
                output.create_view(&Default::default()),
            )
            .unwrap();
            *scene.data.require_mut(rendering.mode).unwrap() = mode;
            particle::prepare_effects(scene.data.get_mut(rendering.particles).unwrap());
            backend::text::prepare(
                frame.render_parts().0.retention_mut(),
                &rendering.text_batch,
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

fn particle_gpu_data(sample: particle::modules::ParticleSample) -> backend::standard::RenderInstance
{
    backend::standard::RenderInstance {
        color: sample.color, offset: sample.position, scale: sample.scale,
        rotation: sample.rotation, layer: sample.layer, depth: 0.0,
        _padding: 0, uv_min: [0.0; 2], uv_max: [1.0; 2],
    }
}
