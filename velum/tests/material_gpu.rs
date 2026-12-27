// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! GPU regression suite. Run with `cargo test --test material_gpu -- --include-ignored`.
#[cfg(feature = "standard")]
use velum::standard;
use velum::backend::encoder;
use velum::{
    RenderData, Scene, Velum,
    backend::{buffer, context, object::RenderPhase, pass, renderer::OffscreenFrame, report, *},
};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Tint([f32; 4]);
velum::define_compute_operation! {
    TextureWrite {
        context: pipeline::ComputePipeline,
        bindings: BindingSet,
    }
    execute(this, pass, _data) {
        pipeline::dispatch(&this.context,&[this.bindings.clone().into()],[4,4,1],pass)?;
        Ok(())
    }
}
impl velum::backend::instances::Instance for Tint
{
}
impl GpuInstance for Tint
{
    fn binding() -> InstanceBinding
    {
        InstanceBinding::Storage
        {
            group:   3,
            binding: 7,
        }
    }
}
const SHADER: &str = r#"
@group(3) @binding(7) var<storage, read> colors: array<vec4f>;
@group(0) @binding(5) var<uniform> multiplier: vec4f;
struct Out { @builtin(position) position: vec4f, @location(0) color: vec4f }
@vertex fn vs_main(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Out {
    var positions = array<vec2f, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
    return Out(vec4f(positions[v], 0., 1.), colors[i] * multiplier);
}
@fragment fn fs_main(i: Out) -> @location(0) vec4f { return i.color; }
"#;
fn template(gpu: &context::Context) -> pipeline::RenderPipeline
{
    let shader = shader::from_wgsl(gpu, Some("custom GPU data"), SHADER).unwrap();
    let mut template = PipelineDescriptor::fullscreen(
        "custom GPU data",
        shader,
        wgpu::TextureFormat::Rgba8Unorm,
    );
    template.schema = velum::binding_schema! {
        3 => [bindings::buffer_entry(7, wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Storage { read_only: true }, 16, false)],
        0 => [bindings::buffer_entry(5, wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Uniform, 16, false)],
    }
        .into();
    pipeline::create_render(gpu, template).unwrap()
}
fn output(gpu: &context::Context, width: u32, height: u32) -> wgpu::Texture
{
    gpu
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: Some("Material pixels"),
            size: wgpu::Extent3d
            {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                   | wgpu::TextureUsages::COPY_SRC
                   | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
}
fn noop_context() -> context::Context
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    context::from_raw(device, queue)
}

fn offscreen(gpu: &context::Context) -> OffscreenFrame
{
    OffscreenFrame::new(gpu, output(gpu, 4, 4).create_view(&Default::default())).unwrap()
}

#[test]
fn uploads_before_and_during_render_share_one_period()
{
    let gpu       = noop_context();
    let allocator = buffer::BufferAllocator::new(&gpu);
    let storage   = buffer::storage::<u32>(&allocator, 16384).unwrap();
    let data      = vec![0; 16384];
    buffer::write(&storage, 0, &data);
    let before = report::snapshot_uploads(&gpu);
    let frame  = offscreen(&gpu);
    assert_eq!(report::snapshot_uploads(&gpu), before);
    buffer::write(&storage, 0, &data[..4096]);
    report::record_dispatch();
    let first = frame.finish().statistics;
    assert_eq!(first.render.dispatches, 1);
    assert_eq!(first.uploads.buffer_writes, 2);
    assert_eq!(first.uploads.buffer_bytes, 80 * 1024);
    assert_eq!(report::snapshot_uploads(&gpu), first.uploads);
    assert_eq!(offscreen(&gpu).finish().statistics, Default::default());
}

#[test]
fn updates_accumulate_across_skipped_renders_and_abandon_closes_once()
{
    let gpu   = noop_context();
    let other = noop_context();
    for _ in 0..3
    {
        report::record_buffer_write(&gpu, 64);
    }
    assert_eq!(offscreen(&other).finish().statistics.uploads, Default::default());
    drop(offscreen(&gpu));
    let abandoned = report::snapshot();
    assert_eq!(abandoned.outcome, report::FrameOutcome::Abandoned);
    assert_eq!(abandoned.statistics.uploads.buffer_bytes, 192);
    report::record_buffer_write(&gpu, 16);
    assert_eq!(offscreen(&gpu).finish().statistics.uploads.buffer_bytes, 16);
}

#[test]
fn overlapping_frames_and_extra_encoders_share_the_context_cursor()
{
    let gpu   = noop_context();
    let mut a = offscreen(&gpu);
    let aid   = report::snapshot().frame_id;
    report::record_texture_write(&gpu, 12);
    let b   = offscreen(&gpu);
    let bid = report::snapshot().frame_id;
    #[cfg(feature = "profiling-gpu")]
    let extra = encoder::CommandEncoder::for_frame(a.render_parts().0, None);
    #[cfg(not(feature = "profiling-gpu"))]
    let extra = encoder::CommandEncoder::new(a.render_parts().0.context(), None);
    encoder::submit(extra.finish());
    report::record_texture_write(&gpu, 4);
    let first = a.finish();
    assert_eq!(first.frame_id, aid);
    assert_eq!(first.statistics.uploads.texture_bytes, 16);
    report::record_texture_write(&gpu, 8);
    let second = b.finish();
    assert_eq!(second.frame_id, bid);
    assert_eq!(second.statistics.uploads.texture_bytes, 8);
}

#[test]
fn concurrent_uploads_and_collectors_keep_operations_whole()
{
    let gpu     = noop_context();
    let barrier = std::sync::Barrier::new(6);
    let collected = std::thread::scope(|scope|
        {
            for _ in 0..4
            {
                scope.spawn(||
                    {
                        barrier.wait();
                        for _ in 0..2000
                        {
                            report::record_instance_upload(&gpu, 3, 48);
                        }
                    });
            }
            let collect = ||
            {
                barrier.wait();
                let mut count = 0;
                for _ in 0..500
                {
                    report::begin();
                    report::submitted(&gpu);
                    let u = report::snapshot().statistics.uploads;
                    assert_eq!(u.instance_bytes, 48 * u.instance_writes);
                    assert_eq!(u.uploaded_instances, 3 * u.instance_writes);
                    count += u.instance_writes;
                }
                count
            };
            let a = scope.spawn(collect);
            let b = scope.spawn(collect);
            a.join().unwrap() + b.join().unwrap()
        });
    let last = offscreen(&gpu).finish().statistics.uploads;
    assert_eq!(collected + last.instance_writes, 8000);
    assert_eq!(report::snapshot_uploads(&gpu).instance_bytes, 8000 * 48);
}

#[test]
fn snapshots_are_non_consuming_and_wrap_modulo_u64()
{
    let gpu = noop_context();
    report::record_buffer_write(&gpu, u64::MAX);
    let before = report::snapshot_uploads(&gpu);
    assert_eq!(report::delta_uploads(&before, &report::snapshot_uploads(&gpu)), Default::default());
    report::record_buffer_write(&gpu, 42);
    let after = report::snapshot_uploads(&gpu);
    assert_eq!(report::delta_uploads(&before, &after).buffer_bytes, 42);
    assert_eq!(after.buffer_bytes, 41);
}

#[cfg(feature = "profiling")]
#[test]
fn profile_keeps_uploads_from_logical_close()
{
    use velum::profiling as p;
    let gpu = noop_context();
    p::enable(&gpu).unwrap();
    report::record_buffer_write(&gpu, 64);
    let frame = offscreen(&gpu);
    let id    = frame.profiling_context().unwrap().frame().unwrap();
    let stats = frame.finish().statistics;
    report::record_buffer_write(&gpu, 16);
    #[cfg(feature = "profiling-cpu")]
    p::complete_profiled_frame_cpu(&gpu, id).unwrap();
    let profile = p::pop_completed_frame(&gpu).unwrap().unwrap();
    assert_eq!(profile.frame, id);
    assert_eq!(profile.uploads, stats.uploads);
    assert_eq!(profile.uploads.buffer_bytes, 64);
    assert_eq!(offscreen(&gpu).finish().statistics.uploads.buffer_bytes, 16);
}

fn pixel(gpu: &context::Context, texture: &wgpu::Texture) -> [u8; 4]
{
    let device = gpu.device();
    let read = device.create_buffer(&wgpu::BufferDescriptor
        {
            label:              None,
            size:               256 * texture.height() as u64,
            usage:              wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo
        {
            buffer: &read,
            layout: wgpu::TexelCopyBufferLayout
            {
                offset:         0,
                bytes_per_row:  Some(256),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    gpu.queue().submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    read.map_async(wgpu::MapMode::Read, .., move |r| tx.send(r).unwrap());
    device
        .poll(wgpu::PollType::Wait
        {
            submission_index: None,
            timeout:          Some(std::time::Duration::from_secs(10)),
        })
        .unwrap();
    rx.recv().unwrap().unwrap();
    let result = read.get_mapped_range(..).unwrap()[0..4].try_into().unwrap();
    read.unmap();
    result
}
fn render(gpu: &context::Context, texture: &wgpu::Texture, phase: RenderPhase) -> report::FrameReport
{
    let mut data     = RenderData::new();
    let phase        = data.insert(phase);
    let mut renderer = velum::scene_renderer::renderer();
    renderer.add_pass(pass::render(
            Some("Material test"),
            pass::PassTarget::Surface,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            object::PhaseOperation
            {
                phase
            },
        ));
    let mut frame = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    frame.execute(&mut renderer.build(), &mut data).unwrap();
    frame.finish()
}

#[test]
fn frame_statistics_count_encoded_draws_and_successful_uploads_on_abandon()
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = &context::from_raw(device, queue);
    let texture         = output(gpu, 4, 4);
    let template        = template(gpu);
    let allocator       = buffer::BufferAllocator::new(gpu);
    let mut frame       = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    let frame_id        = report::snapshot().frame_id;
    let uniform         = buffer::uniform::<f32>(&allocator, 4).unwrap();
    assert!(buffer::try_write(&uniform, 4, &[1.0; 4]).is_err());
    assert!(buffer::try_write(&uniform, 1, &[1.0]).is_err());
    buffer::try_write(&uniform, 0, &[]).unwrap();
    buffer::try_write(&uniform, 0, &[1.0; 4]).unwrap();
    let multiplier = velum::try_binding_set! {
        context: gpu, group: 0, entries: [5 => BindingResource::buffer(uniform.region().unwrap())]
    }
        .unwrap();
    let material = material::create(template, vec![multiplier]).unwrap();
    let values   = [Tint([1.0; 4]); 2];
    assert!(instances::upload::<Tint>(&allocator, &[], Tint::binding()).is_err());
    let stream    = instances::upload(&allocator, &values, Tint::binding()).unwrap();
    let geometry  = std::sync::Arc::new(Geometry::generated(0..3));
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    phase.push(RenderObject::new(geometry, material).with_instances(stream, 1..2));
    let (encoder, view) = frame.render_parts();
    {
        let mut pass = pass::RenderPassBuilder::new()
            .with_color_attachment(view, |attachment| attachment.with_load_op(wgpu::LoadOp::Clear(wgpu::Color::BLACK)))
            .begin(encoder);
        phase.execute(&mut pass).unwrap();
    }
    drop(frame);

    let report = report::snapshot();
    assert_eq!(report.frame_id, frame_id);
    assert_eq!(report.outcome, report::FrameOutcome::Abandoned);
    let statistics = report.statistics;
    assert_eq!(statistics.render.render_passes, 1);
    assert_eq!(statistics.render.batches, 1);
    assert_eq!(statistics.render.draw_calls, 1);
    assert_eq!(statistics.render.drawn_instances, 1);
    assert_eq!(statistics.uploads.buffer_writes, 1);
    assert_eq!(statistics.uploads.buffer_bytes, 16);
    assert_eq!(statistics.uploads.instance_allocations, 1);
    assert_eq!(statistics.uploads.instance_writes, 1);
    assert_eq!(statistics.uploads.uploaded_instances, 2);
    assert_eq!(statistics.uploads.instance_bytes, 32);
    assert_eq!(statistics.uploads.total_bytes(), 48);

    let next   = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    let report = next.finish();
    assert_ne!(report.frame_id, frame_id);
    assert_eq!(report.outcome, report::FrameOutcome::Submitted);
    assert_eq!(report.statistics, Default::default());
}

#[test]
#[ignore = "Requires a GPU adapter"]
fn described_rendering_resources_ranges_phases_resize_compute_and_reporting() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("GPU adapter");
    let gpu = &pollster::block_on(context::create(&adapter, &Default::default())).unwrap();
    unified_context_defaults_materials_and_direct_drawing(gpu);
    custom_instances_and_ownership(gpu);
    dynamic_bindings_and_transactional_updates(gpu);
    graphics_dynamic_offsets(gpu);
    geometry_regions_and_vertex_instances(gpu);
    #[cfg(feature = "standard")]
    standard_materials_particles_and_cameras(gpu);
    #[cfg(feature = "standard")]
    standard_sprite_kinds(gpu);
    stable_blending(gpu);
    frame_leases_and_contexts(gpu);
    target_revisions(gpu);
    compute_and_abandon(gpu);
    compute_storage_texture_and_text_cleanup(gpu);
}
fn unified_context_defaults_materials_and_direct_drawing(gpu: &context::Context)
{
    let default = velum::try_binding_set! {
        context: gpu, group: 0,
        entries: [5 => BindingResource::uniform(&buffer::BufferAllocator::new(gpu), &[0.25_f32, 0.5, 1., 1.]).unwrap()],
    }
        .unwrap();
    let appearance = velum::try_binding_set! {
        context: gpu, group: 0,
        entries: [6 => BindingResource::uniform(&buffer::BufferAllocator::new(gpu), &[1.0_f32; 4]).unwrap()],
    }
        .unwrap();
    let shader = shader::from_wgsl(gpu, Some("unified pipeline"),
        &SHADER
            .replace(
            "struct Out",
            "@group(0) @binding(6) var<uniform> tint: vec4f;\nstruct Out",
        )
            .replace("colors[i] * multiplier", "colors[i] * multiplier * tint"),
    )
        .unwrap();
    let evaluations = std::cell::Cell::new(0);
    let schema = velum::binding_schema! {
        0 => [
            bindings::buffer_entry(5, wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Uniform, 16, false),
            bindings::buffer_entry(6, wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Uniform, 16, false),
        ],
        3 => [bindings::buffer_entry(7, wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Storage { read_only: true }, 16, false)],
    };
    let description = PipelineDescriptor
    {
        label: "unified bindings".into(),
        schema:
        {
            evaluations.set(evaluations.get() + 1);
            schema.into()
        },
        ..PipelineDescriptor::new(shader, wgpu::TextureFormat::Rgba8Unorm)
    };
    let pipeline_owner = pipeline::create_render(gpu, description).unwrap();
    assert_eq!(evaluations.get(), 1);
    let context = pipeline_owner.clone();
    // Bindings now belong to materials and draw contributions rather than pipelines.
    assert!(material::create(pipeline_owner.clone(), vec![default.clone(), default.clone()]).is_err());
    let alias = context::from_raw(gpu.device().clone(), gpu.queue().clone());
    assert!(pipeline::create_render(&alias, context.description().clone()).is_ok());

    let material = velum::try_material! {
        context: pipeline_owner.clone(), bindings: [default.clone(), appearance.clone()],
    }
        .unwrap();
    let raw_pipeline = pipeline_owner.as_raw().clone();
    drop(pipeline_owner);
    assert_eq!(context.as_raw(), &raw_pipeline);
    let geometry = std::sync::Arc::new(Geometry::generated(0..3));
    let stream   = instances::upload(&buffer::BufferAllocator::new(gpu), &[Tint([1.; 4])], Tint::binding()).unwrap();
    let object =
        RenderObject::new(geometry.clone(), material.clone()).with_instances(stream.clone(), 0..1);
    let output    = output(gpu, 4, 4);
    let expected  = [64, 128, 255, 255];
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    phase.push(object.clone());
    assert_eq!(render(gpu, &output, phase).statistics.render.draw_calls, 1);
    assert_eq!(pixel(gpu, &output), expected);

    let stream_binding = velum::try_binding_set! {
        context: gpu, group: 3,
        entries: [7 => BindingResource::buffer(stream.region().clone())],
    }
        .unwrap();
    let mut frame = OffscreenFrame::new(gpu, output.create_view(&Default::default())).unwrap();
    {
        let (encoder, view) = frame.render_parts();
        let attachments = [Some(wgpu::RenderPassColorAttachment
            {
                view,
                resolve_target: None,
                depth_slice:    None,
                ops: wgpu::Operations
                {
                    load:  wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor
            {
                color_attachments: &attachments,
                ..Default::default()
            });
        // Direct binding must supply every group declared by the pipeline.
        assert!(pipeline::bind(&context, &[], &mut pass).is_err());
        pipeline::bind(
            &context,
            &[default.clone().into(), appearance.clone().into(), stream_binding.clone().into()],
            &mut pass,
        )
            .unwrap();
        pass.draw(0..3, 0..1);
    }
    frame.finish();
    assert_eq!(pixel(gpu, &output), expected);

    let replacement = velum::try_binding_set! {
        context: gpu, group: 0,
        entries: [5 => BindingResource::uniform(&buffer::BufferAllocator::new(gpu), &[1.0_f32, 0., 0., 1.]).unwrap()],
    }
        .unwrap();
    let mut frame = OffscreenFrame::new(gpu, output.create_view(&Default::default())).unwrap();
    {
        let (encoder, view) = frame.render_parts();
        let attachments = [Some(wgpu::RenderPassColorAttachment
            {
                view,
                resolve_target: None,
                depth_slice:    None,
                ops: wgpu::Operations
                {
                    load:  wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor
            {
                color_attachments: &attachments,
                ..Default::default()
            });
        assert!(object::draw(&object, &[replacement.clone().into()], &mut pass).is_err());
        let mut overridden = object.clone();
        overridden.bindings.push(BindingUse::overriding(replacement.clone()));
        object::draw(&overridden, &[], &mut pass).unwrap();
    }
    assert_eq!(frame.finish().statistics.render.draw_calls, 1);
    assert_eq!(pixel(gpu, &output), [255, 0, 0, 255]);
    drop(material);
    drop(context);
    drop(raw_pipeline);
}
fn custom_instances_and_ownership(gpu: &context::Context)
{
    let template = template(gpu);
    let multiplier = velum::try_binding_set! { context: gpu, group: 0, entries: [5 => BindingResource::uniform(&buffer::BufferAllocator::new(gpu), &[1.0_f32; 4]).unwrap()] }
        .unwrap();
    let material =
        velum::try_material! { context: template.clone(), bindings: [multiplier.clone()] }.unwrap();
    let geometry = std::sync::Arc::new(Geometry::generated(0..3));
    let stream =
        instances::upload(&buffer::BufferAllocator::new(gpu), &[Tint([1., 0., 0., 1.]), Tint([0., 1., 0., 1.])], Tint::binding())
            .unwrap();
    let object      = RenderObject::new(geometry.clone(), material.clone()).with_instances(stream, 1..2);
    let mut invalid = object.clone();
    invalid.instances = 0..3;
    assert!(object::prepare(&invalid, &[]).is_err());
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::DrawOrder);
    phase.push(object.clone());
    let texture = output(gpu, 4, 4);
    let report  = render(gpu, &texture, phase);
    assert_eq!(pixel(gpu, &texture), [0, 255, 0, 255]);
    assert_eq!(
        (
            report.statistics.render.render_passes,
            report.statistics.render.draw_calls,
            report.statistics.render.drawn_instances,
            report.statistics.render.batches
        ),
        (1, 1, 1, 1)
    );
    assert_eq!(report.outcome, report::FrameOutcome::Submitted);
    assert!(report.diagnostics.is_empty());
    let common = [BindingUse::from(multiplier.clone())];
    assert!(
        object::prepare(&object, &common)
            .unwrap_err_string()
            .contains("conflicting")
    );
    assert!(object::prepare(&object, &[BindingUse::overriding(multiplier.clone())]).is_err());
    // common precedes material; substitution is per object
    let mut overridden = object.clone();
    overridden
        .bindings
        .push(BindingUse::overriding(multiplier.clone()));
    assert!(object::prepare(&overridden, &[]).is_ok());
    // Scene owners, without any external owner, survive removal in either order.
    for reverse in [false, true]
    {
        let owned_material = material::create(template.clone(), vec![multiplier.clone()])
            .unwrap();
        let owned_geometry = std::sync::Arc::new(Geometry::generated(0..3));
        let gid            = std::sync::Arc::downgrade(&owned_geometry);
        let mut velum      = Velum::new();
        let scene = ||
        {
            let mut data = RenderData::new();
            data.insert((owned_material.clone(), owned_geometry.clone()));
            Scene
            {
                renderer: velum::scene_renderer::renderer().build(),
                data,
            }
        };
        let a = velum.add_scene(scene());
        let b = velum.add_scene(scene());
        drop(owned_material);
        drop(owned_geometry);
        let (first, last) = if reverse
        {
            (b, a)
        }
        else
        {
            (a, b)
        };
        velum.remove_scene(first).unwrap();
        assert!(gid.upgrade().is_some());
        velum.remove_scene(last).unwrap();
        assert!(gid.upgrade().is_none());
    }
    let mut replacement = material.clone();
    assert!(replacement.same_material(&object.material));
    assert!(material::try_update(
        &mut replacement,
        template.clone(),
        vec![multiplier.clone(), multiplier.clone()],
    ).is_err());
    assert!(replacement.same_material(&object.material));
    material::try_update(&mut replacement, template.clone(), vec![multiplier.clone()]).unwrap();
    assert!(!replacement.same_material(&object.material));
    assert!(material.same_material(&object.material));
    drop(replacement);
    drop(material);
    assert!(object::prepare(&object, &[]).is_ok());
    drop(template);
    drop(multiplier);
    drop(geometry);
}

#[cfg(feature = "standard")]
fn standard_sprite_kinds(gpu: &context::Context)
{
    sprite_kind(gpu, 0, standard::sprite::SpriteInstance
        {
            color: [1.; 4],
            scale: [100.; 2],
            ..bytemuck::Zeroable::zeroed()
        });
    sprite_kind(gpu, 1, standard::sprite_array::SpriteArrayInstance
        {
            color: [1.; 4],
            scale: [100.; 2],
            ..bytemuck::Zeroable::zeroed()
        });
    sprite_kind(gpu, 2, standard::sprite::SpriteInstance
        {
            color: [1.; 4],
            scale: [100.; 2],
            ..bytemuck::Zeroable::zeroed()
        });
}
#[cfg(feature = "standard")]
fn sprite_kind<P>(gpu: &context::Context, kind: u32, seed: P)
where
    P: GpuInstance + velum::backend::instances::ResolvedInstanceSource<velum::backend::sprite::ResolvedSprite, Gpu = P>,
{
    use velum::backend::{Sprite, texture};
    struct TestSpriteInstance<P>
    {
        render: P,
        sprite: Sprite
    }
    impl<P> velum::backend::instances::ResolvedInstanceSource<velum::backend::sprite::ResolvedSprite> for TestSpriteInstance<P>
    where P: velum::backend::instances::ResolvedInstanceSource<velum::backend::sprite::ResolvedSprite>
    {
        type Gpu = P::Gpu;
        fn gpu_data(&self, resolved: &velum::backend::sprite::ResolvedSprite) -> Self::Gpu
        {
            self.render.gpu_data(resolved)
        }
        fn binding() -> InstanceBinding
        {
            P::binding()
        }
    }
    impl<P> velum::backend::SpriteInstance for TestSpriteInstance<P>
    where P: velum::backend::instances::ResolvedInstanceSource<velum::backend::sprite::ResolvedSprite>
    {
        fn sprite(&self) -> &Sprite
        {
            &self.sprite
        }
        fn sprite_mut(&mut self) -> &mut Sprite
        {
            &mut self.sprite
        }
    }
    let cameras = standard::Cameras::new(gpu, standard::Slots::CAMERA).unwrap();
    cameras
        .update(&velum::camera::Camera2D::new(), [4, 4], 1.)
        .unwrap();
    let geometry = std::sync::Arc::new(geometry::from_mesh(
            &buffer::BufferAllocator::new(gpu),
            &velum::geometry::create_rect_vertices().0,
        )
        .unwrap());
    let output   = output(gpu, 4, 4);
    let raw = gpu
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: None,
            size: wgpu::Extent3d
            {
                width:  2,
                height: 1,
                depth_or_array_layers: if kind == 1
                {
                    2
                }
                else
                {
                    1
                },
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage:           wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats:    &[],
        });
    let bytes = if kind == 1
    {
        vec![
            255, 0, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255,
        ]
    }
    else
    {
        vec![255, 0, 0, 255, 0, 0, 255, 255]
    };
    gpu
        .queue()
        .write_texture(
        raw.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout
        {
            offset:         0,
            bytes_per_row:  Some(8),
            rows_per_image: Some(1),
        },
        raw.size(),
    );
    let (owner, sprite) = match kind
    {
        0 =>
        {
            let owner = texture::sprite_texture(texture::Texture::from_raw(gpu, raw)).unwrap();
            let sprite = Sprite::Separate
            {
                texture: owner.clone(),
                indices: 0..6,
            };
            (owner, sprite)
        }
        1 =>
        {
            let owner = texture::sprite_array(texture::TextureArray::from_texture(texture::Texture::from_raw(gpu, raw))
                .unwrap())
                .unwrap();
            let sprite = Sprite::Animated
            {
                texture:       owner.clone(),
                layers:        0..2,
                current_layer: 1,
                elapsed:       0.,
                indices:       0..6,
            };
            (owner, sprite)
        }
        _ =>
        {
            let atlas = texture::atlas(texture::Texture::from_raw(gpu, raw), [texture::AtlasRect
                {
                    name:   "right".into(),
                    x:      1,
                    y:      0,
                    width:  1,
                    height: 1
                }])
                .unwrap();
            let region = texture::atlas_region(&atlas, "right").unwrap();
            let owner  = texture::sprite_atlas(atlas).unwrap();
            let sprite = Sprite::Atlas
            {
                texture: owner.clone(),
                region:  region,
                indices: 0..6,
            };
            (owner, sprite)
        }
    };
    let template = (if kind == 1
    {
        standard::sprite_array::create_pipeline
    }
    else
    {
        standard::sprite::create_pipeline
    })(gpu, wgpu::TextureFormat::Rgba8Unorm, None, None)
        .unwrap();
    let material = standard::sprite::create_material(template, owner).unwrap();
    let instances = [TestSpriteInstance
    {
        sprite,
        render: seed,
    }];
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    phase.common = vec![cameras.world_bindings.clone().into()];
    let allocator = buffer::BufferAllocator::new(gpu);
    let mut uploader = instances::InstanceUploader::<P, velum::memory::Elements<velum::validation::Const<2>>>::new(&allocator);
    velum::backend::sprite::submit_sprites(
        &mut uploader, &instances, &mut phase,
        |_| Ok(RenderObject::new(geometry.clone(), material.clone())),
    )
        .unwrap();
    render(gpu, &output, phase);
    let material_color = pixel(gpu, &output);
    // Sprite batches resolve their texture set through the same group schema.
    let direct_cameras = standard::Cameras::new(gpu, standard::Slots::CAMERA).unwrap();
    direct_cameras.update(&velum::camera::Camera2D::new(), [4, 4], 1.).unwrap();
    let direct_template = (if kind == 1
    {
        standard::sprite_array::create_pipeline
    }
    else
    {
        standard::sprite::create_pipeline
    })(gpu, wgpu::TextureFormat::Rgba8Unorm, None, None)
        .unwrap();
    let mut direct_desc = direct_template.description().clone();
    let pipeline::SchemaMode::Manual(schema) = &mut direct_desc.schema else
    {
        panic!("standard material must use a manual schema");
    };
    schema.groups[0].entries[0] = bindings::buffer_entry(0, wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Storage
        {
            read_only: true
        }, 0, false);
    let direct_context = pipeline::create_render(gpu, direct_desc).unwrap();
    let direct_instances: Vec<_> = instances
        .iter()
        .map(|instance| TestSpriteInstance
        {
            sprite: instance.sprite.clone(),
            render: instance.render,
        })
        .collect();
    let batches = velum::backend::sprite::batch(&direct_instances, 0..direct_instances.len() as u32);
    let allocator = buffer::BufferAllocator::new(gpu);
    let mut uploader = instances::InstanceUploader::<_, velum::memory::Elements<velum::validation::Const<2>>>::new(&allocator);
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    phase.common = vec![direct_cameras.world_bindings.clone().into()];
    velum::backend::sprite::submit_sprite_batches(
        &mut uploader,
        &direct_instances,
        &batches,
        &mut phase,
        |batch|
        {
            let material = standard::sprite::create_material(direct_context.clone(), batch.resource.clone())?;
            Ok(RenderObject::new(geometry.clone(), material))
        },
    )
        .unwrap();
    assert_eq!(phase.objects().len(), batches.len());
    render(gpu, &output, phase);
    assert_eq!(pixel(gpu, &output), material_color);
    let color = pixel(gpu, &output);
    if kind == 1
    {
        assert_eq!(color, [0, 255, 0, 255]);
    }
    else if kind == 2
    {
        assert_eq!(color, [0, 0, 255, 255]);
    }
    else
    {
        assert_eq!(color[3], 255);
    }
}

fn stable_blending(gpu: &context::Context)
{
    let output = output(gpu, 4, 4);
    // Stable ties and adjacent batching must preserve the alpha painter order.
    let mut desc = template(gpu).description().clone();
    desc.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);
    let template = pipeline::create_render(gpu, desc).unwrap();
    let set = velum::backend::bindings::create(gpu, 0, vec![(5, BindingResource::uniform(&buffer::BufferAllocator::new(gpu), &[1.0_f32; 4]).unwrap())])
        .unwrap();
    let material = material::create(template, vec![set])
        .unwrap();
    let geometry = std::sync::Arc::new(Geometry::generated(0..3));
    let stream = instances::upload(&buffer::BufferAllocator::new(gpu),
        &[
            Tint([1., 0., 0., 0.5]),
            Tint([0., 1., 0., 0.5]),
            Tint([0., 0., 1., 0.5]),
        ], Tint::binding())
        .unwrap();
    for (policy, expected, draws) in [
        (SortPolicy::PreserveOrder, [32, 64, 128, 255], 1),
        (SortPolicy::DrawOrder, [64, 32, 128, 255], 3),
        (SortPolicy::BackToFront, [32, 128, 64, 255], 3),
        (SortPolicy::FrontToBack, [64, 32, 128, 255], 3),
    ]
    {
        let mut phase = RenderPhase::new(PhaseId::OPAQUE, policy);
        for i in 0..3
        {
            let mut object = RenderObject::new(geometry.clone(), material.clone())
                .with_instances(stream.clone(), i..i + 1);
            object.sort_key = DrawSortKey
            {
                draw_order: if i == 1
                {
                    1
                }
                else
                {
                    2
                },
                depth: if i == 1
                {
                    0.1
                }
                else
                {
                    0.9
                },
            };
            phase.push(object);
        }
        let report = render(gpu, &output, phase);
        let actual = pixel(gpu, &output);
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(&a, b)| (a as i32 - b as i32).abs() <= 1),
            "{policy:?}: {actual:?}"
        );
        assert_eq!(report.statistics.render.draw_calls, draws);
    }
}

fn frame_leases_and_contexts(gpu: &context::Context)
{
    let mut desc = template(gpu).description().clone();
    desc.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);
    let template = pipeline::create_render(gpu, desc).unwrap();
    let set = velum::backend::bindings::create(gpu, 0, vec![(5, BindingResource::uniform(&buffer::BufferAllocator::new(gpu), &[1.0_f32; 4]).unwrap())])
        .unwrap();
    let material = material::create(template, vec![set])
        .unwrap();
    let geometry  = std::sync::Arc::new(Geometry::generated(0..3));
    let output    = output(gpu, 4, 4);
    let mut frame = OffscreenFrame::new(gpu, output.create_view(&Default::default())).unwrap();
    let mut first = None;
    for color in [[1., 0., 0., 0.5], [0., 1., 0., 0.5]]
    {
        let stream = instances::upload(&buffer::BufferAllocator::new(gpu), &[Tint(color)], Tint::binding()).unwrap();
        let region = (stream.region().raw_region().0.clone(), stream.region().raw_region().1);
        if let Some(ref previous) = first
        {
            assert_ne!(
                previous, &region,
                "previous pass must retain its allocation"
            );
        }
        else
        {
            first = Some(region);
        }
        let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
        phase.push(RenderObject::new(geometry.clone(), material.clone()).with_instances(stream, 0..1));
        let (encoder, view) = frame.render_parts();
        let mut pass = pass::RenderPassBuilder::new()
            .with_color_attachment(view, |a|
            {
                a.with_load_op(if color[0] == 1.
                    {
                        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                    }
                    else
                    {
                        wgpu::LoadOp::Load
                    })
            })
            .begin(encoder);
        phase.execute(&mut pass).unwrap();
        assert!(phase.objects().is_empty());
    }
    let report = frame.finish();
    assert_eq!(
        (report.statistics.render.draw_calls, report.statistics.render.drawn_instances, report.statistics.uploads.total_bytes()),
        (2, 2, 48) // 16 uniform bytes before frame creation, then two 16-byte instances.
    );
    let actual = pixel(gpu, &output);
    assert!(actual[0].abs_diff(64) <= 1 && actual[1].abs_diff(128) <= 1);
    let ctx = context::from_raw(gpu.device().clone(), gpu.queue().clone());
    let shader=shader::from_wgsl(&ctx, Some("explicit context"),r#"
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {var p=array<vec2f,3>(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.));return vec4f(p[i],0.,1.);}
@fragment fn fs_main()->@location(0) vec4f {return vec4f(0.,0.,1.,1.);}
"#)
        .unwrap();
    let template = pipeline::create_render(
        &ctx,
        PipelineDescriptor::fullscreen(
            "explicit context",
            shader,
            wgpu::TextureFormat::Rgba8Unorm,
        ),
    )
        .unwrap();
    let material = material::create(template, vec![])
        .unwrap();
    let geometry = std::sync::Arc::new(Geometry::generated(0..3));
    let mut frame =
        OffscreenFrame::new(&ctx, output.create_view(&Default::default())).unwrap();
    {
        let (encoder, view) = frame.render_parts();
        let mut pass = pass::RenderPassBuilder::new()
            .with_color_attachment(view, |a|
            {
                a.with_load_op(wgpu::LoadOp::Clear(wgpu::Color::BLACK))
            })
            .begin(encoder);
        object::draw(
            &RenderObject::new(geometry.clone(), material.clone()),
            &[],
            &mut pass,
        )
            .unwrap();
    }
    frame.finish();
    assert_eq!(pixel(gpu, &output), [0, 0, 255, 255]);
    let buffer     = buffer::storage::<u32>(&velum::backend::buffer::BufferAllocator::new(&ctx), 4)
        .unwrap();
    assert!(buffer.context().same_device(&ctx));
    let descriptor = target::RenderTargetDescriptor
    {
        label: "context-scoped target",
        size: target::TargetSize::Window
        {
            width:  4,
            height: 4,
        },
        format:       wgpu::TextureFormat::Rgba8Unorm,
        usage:        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        sample_count: 1,
    };
    let default_target  = target::create_target(gpu, &descriptor).expect("Invalid render target");
    let explicit_target = target::create_target(&ctx, &descriptor).expect("Invalid render target");
    target::resize(&explicit_target, 8, 8).unwrap();
    assert_eq!(default_target.clone().size(), [4, 4]);
    let resized = explicit_target.clone();
    assert_eq!(resized.size(), [8, 8]);
    assert!(resized.context().same_device(&ctx));
    let raw        = texture::TextureBuilder::new().build(&ctx);
    let image      = texture::sprite_texture(texture::Texture::from_raw(&ctx, raw)).unwrap();
    let image_view = texture::view(image.texture(), &Default::default());
    assert!(image.context().same_device(&ctx));

    // Registration aliases of one device can share owned texture views.
    assert!(
        velum::try_binding_set! {
            context: gpu,
            group: 0,
            entries: [0 => BindingResource::Texture(image_view.clone())]
        }
        .is_ok()
    );
    assert!(
        velum::try_binding_set! {
            context: &ctx,
            group: 0,
            entries: [0 => BindingResource::Texture(image_view.clone())]
        }
        .is_ok()
    );
    drop(image);
    assert_eq!(image_view.texture().as_raw().width(), 1);
    buffer::try_write(&buffer, 0, &[1, 2, 3, 4]).unwrap();
    assert!(buffer::try_write(&buffer, 4, &[1, 2, 3, 4]).is_err());
    let region = BufferRegion::from_buffer(&buffer).unwrap();
    assert!(
        std::sync::Arc::new(Geometry {
            vertices: vec![VertexBuffer { slot: 0, region }],
            indices: None,
            elements: 0..1,
            base_vertex: 0
        })
        .validate_for(gpu)
        .is_err()
    );
    drop(ctx);
    // Resources retain their connection after the original context handle is dropped.
    assert!(buffer.context().same_device(gpu));
    buffer::try_write(&buffer, 0, &[4, 3, 2, 1]).unwrap();
}
trait ErrorText
{
    fn unwrap_err_string(self) -> String;
}
impl<T> ErrorText for RenderResult<T>
{
    fn unwrap_err_string(self) -> String
    {
        self.err().expect("expected error").to_string()
    }
}

fn dynamic_bindings_and_transactional_updates(gpu: &context::Context)
{
    let allocator = buffer::BufferAllocator::new(gpu);
    let buffer = buffer::uniform::<[f32; 4]>(&allocator, 64)
        .unwrap();
    let region = BufferRegion::from_buffer(&buffer).unwrap();
    let set = velum::backend::bindings::create(gpu, 0, vec![(
            4,
            BindingResource::Buffer {
                region: region.clone(),
                size: 16,
            },
        )])
        .unwrap();
    let schema = velum::binding_schema! { 0 => [bindings::buffer_entry(4, wgpu::ShaderStages::COMPUTE, wgpu::BufferBindingType::Uniform, 16, true)] };
    let shader = shader::from_wgsl(gpu, Some("dynamic"), "@group(0) @binding(4) var<uniform> x:vec4f; @compute @workgroup_size(1) fn cs_main() { let y=x; }")
        .unwrap();
    let ctx = pipeline::create_compute(gpu, pipeline::ComputePipelineDescriptor
        {
            schema: schema.into(),
            ..pipeline::ComputePipelineDescriptor::new(ShaderEntry::new(shader, "cs_main"))
        })
        .unwrap();
    let mut encoder = encoder::CommandEncoder::new(gpu, None);
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        assert!(
            pipeline::dispatch(
                &ctx,
                &[BindingUse::from(set.clone()).with_offsets(vec![1])],
                [1; 3],
                &mut pass
            )
            .is_err()
        );
        assert!(
            pipeline::dispatch(
                &ctx,
                &[BindingUse::from(set.clone()).with_offsets(vec![1024])],
                [1; 3],
                &mut pass
            )
            .is_err()
        );
        pipeline::dispatch(
            &ctx,
            &[BindingUse::from(set.clone()).with_offsets(vec![256])],
            [1; 3],
            &mut pass,
        )
            .unwrap();
    }
    encoder::submit(encoder.finish());
    let result = set.replace_entries(vec![
        (4, BindingResource::buffer(region.clone())),
        (4, BindingResource::buffer(region)),
    ]);
    assert!(result.is_err());
    assert_eq!(set.entries().len(), 1);
}
fn graphics_dynamic_offsets(gpu: &context::Context)
{
    let allocator = buffer::BufferAllocator::new(gpu);
    let alignment = gpu
        .device()
        .limits()
        .min_uniform_buffer_offset_alignment as u64;
    let _prefix = buffer::uniform::<[f32; 4]>(&allocator, 1)
        .unwrap();
    let buffer  = buffer::uniform::<[f32; 4]>(&allocator, (alignment
                                                           + 16)
        .div_ceil(16))
        .unwrap();
    buffer::write(&buffer, 0, &[[1., 0., 0., 1.]]);
    buffer::write(&buffer, alignment, &[[0., 1., 0., 1.]]);
    let region = BufferRegion::from_buffer(&buffer).unwrap();
    assert!(region.raw_region().1.start > 0);
    let set = velum::backend::bindings::create(gpu, 2, vec![(7, BindingResource::Buffer { region, size: 16 })])
        .unwrap();
    let shader = shader::from_wgsl(gpu, Some("graphics dynamic offsets"),
        r#"
@group(2) @binding(7) var<uniform> color: vec4f;
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    var p=array<vec2f,3>(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.));
    return vec4f(p[i],0.,1.);
}
@fragment fn fs_main()->@location(0) vec4f {return color;}
"#,
    )
        .unwrap();
    let mut description = PipelineDescriptor::fullscreen(
        "graphics dynamic offsets",
        shader,
        wgpu::TextureFormat::Rgba8Unorm,
    );
    description.schema = velum::binding_schema! { 2 => [bindings::buffer_entry(7, wgpu::ShaderStages::FRAGMENT, wgpu::BufferBindingType::Uniform, 16, true)] }
        .into();
    let template = pipeline::create_render(gpu, description).unwrap();
    let material = material::create(template, vec![])
        .unwrap();
    let geometry   = std::sync::Arc::new(Geometry::generated(0..3));
    let mut object = RenderObject::new(geometry.clone(), material.clone());
    object
        .bindings
        .push(BindingUse::from(set.clone()).with_offsets(vec![alignment as u32]));
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    phase.push(object);
    let texture = output(gpu, 4, 4);
    assert_eq!(render(gpu, &texture, phase).statistics.render.draw_calls, 1);
    assert_eq!(pixel(gpu, &texture), [0, 255, 0, 255]);
}

fn geometry_regions_and_vertex_instances(gpu: &context::Context)
{
    let allocator = buffer::BufferAllocator::new(gpu);
    let poison = buffer::vertex::<[f32; 2]>(&allocator, 3)
        .unwrap();
    buffer::write(&poison, 0, &[[100.; 2]; 3]);
    let vertices = buffer::vertex::<[f32; 2]>(&allocator, 3)
        .unwrap();
    buffer::write(&vertices, 0, &[[-1., -1.], [3., -1.], [-1., 3.]]);
    let indices = buffer::index::<u16>(&allocator, 6)
        .unwrap();
    buffer::write(&indices, 0, &[0, 1, 2, 0, 1, 2]);
    let region = BufferRegion::from_buffer(&vertices).unwrap();
    assert!(region.raw_region().1.start > 0);
    assert!(region.subregion(0..region.len() + 1).is_err());
    let geometry = std::sync::Arc::new(Geometry
        {
            vertices: vec![VertexBuffer { slot: 2, region }],
            indices: Some(IndexBuffer
                {
                    region: BufferRegion::from_buffer(&indices).unwrap(),
                    format: wgpu::IndexFormat::Uint16,
                }),
            elements:    3..6,
            base_vertex: 0,
        });
    let shader = shader::from_wgsl(gpu, Some("vertex instances"), r#"
struct Out { @builtin(position) p:vec4f, @location(0) color:vec4f }
@vertex fn vs_main(@location(4) p:vec2f, @location(8) color:vec4f)->Out {return Out(vec4f(p,0.,1.),color);}
@fragment fn fs_main(o:Out)->@location(0) vec4f {return o.color;}
"#)
        .unwrap();
    let layout = VertexLayout
    {
        stride:     16,
        step_mode:  wgpu::VertexStepMode::Instance,
        attributes: wgpu::vertex_attr_array![8 => Float32x4].to_vec(),
    };
    let mut desc = PipelineDescriptor::fullscreen(
        "vertex instances",
        shader,
        wgpu::TextureFormat::Rgba8Unorm,
    );
    desc.vertex_layouts = vec![
        None,
        None,
        Some(VertexLayout {
            stride: 8,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: wgpu::vertex_attr_array![4 => Float32x2].to_vec(),
        }),
        Some(layout.clone()),
    ];
    let template = pipeline::create_render(gpu, desc).unwrap();
    let material = material::create(template, vec![])
        .unwrap();
    let stream = instances::upload(&buffer::BufferAllocator::new(gpu),
        &[[0.0_f32, 0., 1., 1.]],
        InstanceBinding::Vertex
        {
            slot: 3,
            layout
        },
    )
        .unwrap();
    let object    = RenderObject::new(geometry.clone(), material.clone()).with_instances(stream, 0..1);
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    phase.push(object);
    let texture = output(gpu, 4, 4);
    render(gpu, &texture, phase);
    assert_eq!(pixel(gpu, &texture), [0, 0, 255, 255]);
    let mut invalid = geometry.as_ref().clone();
    invalid.elements = 0..7;
    assert!(invalid.validate_for(gpu).is_err());
    assert_eq!(geometry.elements, 3..6);
}

#[cfg(feature = "standard")]
fn standard_materials_particles_and_cameras(gpu: &context::Context)
{
    // Geometry owns allocations for each vertex format, without mesh IDs.
    let allocator   = buffer::BufferAllocator::new(gpu);
    let geometry_2d = geometry::from_mesh(&allocator, &velum::geometry::create_triangle_vertices().0).unwrap();
    let mut mesh_3d = velum::geometry::Mesh::<velum::geometry::Vertex3D>::new();
    mesh_3d.extend_vertices_from_slice(&[velum::geometry::Vertex3D::default(); 3]);
    mesh_3d.push_triangle(0, 1, 2);
    let geometry_3d = geometry::from_mesh(&allocator, &mesh_3d).unwrap();
    assert_eq!(geometry_2d.vertices[0].region.len(), 3 * std::mem::size_of::<velum::geometry::Vertex2D>() as u64);
    assert_eq!(geometry_3d.vertices[0].region.len(), 3 * std::mem::size_of::<velum::geometry::Vertex3D>() as u64);
    drop(mesh_3d);
    geometry_3d.validate_for(gpu).unwrap();
    drop((geometry_2d, geometry_3d));
    let shape = standard::mesh::create_pipeline(gpu, wgpu::TextureFormat::Rgba8Unorm, Some(wgpu::BlendState::ALPHA_BLENDING), None)
        .unwrap();
    let _sprite = standard::sprite::create_pipeline(gpu, wgpu::TextureFormat::Rgba8Unorm, Some(wgpu::BlendState::ALPHA_BLENDING), None)
        .unwrap();
    let _array = standard::sprite_array::create_pipeline(gpu, wgpu::TextureFormat::Rgba8Unorm, Some(wgpu::BlendState::ALPHA_BLENDING), None)
        .unwrap();
    let material = material::create(shape, vec![])
        .unwrap();
    let cameras = standard::Cameras::new(gpu, standard::Slots::CAMERA).unwrap();
    cameras
        .update(&velum::camera::Camera2D::new(), [4, 4], 2.0)
        .unwrap();
    let geometry = std::sync::Arc::new(geometry::from_mesh(&allocator, &velum::geometry::create_rect_vertices().0)
        .unwrap());
    let particles = [velum::particle::modules::ParticleRenderInstance
    {
        object: RenderObject::new(geometry.clone(), material.clone()),
        render: standard::mesh::MeshInstance
        {
            color:  [1., 0., 0., 1.],
            offset: [0.; 2],
            scale:  [100.; 2],
            ..bytemuck::Zeroable::zeroed()
        },
    }];
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::BackToFront);
    phase.common = vec![cameras.world_bindings.clone().into()];
    let allocator = velum::backend::buffer::BufferAllocator::new(gpu);
    let mut instance_uploader = velum::backend::instances::InstanceUploader::<
        _, velum::memory::Elements<velum::validation::Const<1024>>,
    >::new(&allocator);
    instances::submit_with(&mut instance_uploader, &particles, &mut phase, |instance|
        {
            Ok(instance.object.clone())
        })
        .unwrap();
    drop(particles);
    // The explicitly shared geometry retains its allocations.
    let texture = output(gpu, 4, 4);
    render(gpu, &texture, phase);
    assert_eq!(pixel(gpu, &texture), [255, 0, 0, 255]);
    drop(geometry);
}
fn target_revisions(gpu: &context::Context)
{
    use velum::backend::target;
    let target = target::create_target(gpu, &target::RenderTargetDescriptor
        {
            label: "resize",
            size: target::TargetSize::Window
            {
                width:  2,
                height: 2,
            },
            format:       wgpu::TextureFormat::Rgba8Unorm,
            usage:        wgpu::TextureUsages::RENDER_ATTACHMENT
                          | wgpu::TextureUsages::TEXTURE_BINDING
                          | wgpu::TextureUsages::COPY_DST,
            sample_count: 1,
        })
        .expect("Invalid render target");
    let shader = shader::from_wgsl(gpu, Some("resize sampling"), r#"
@group(3) @binding(11) var t:texture_2d<f32>;
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {var p=array<vec2f,3>(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.));return vec4f(p[i],0.,1.);}
@fragment fn fs_main()->@location(0) vec4f {return textureLoad(t,vec2i(0),0);}
"#)
        .unwrap();
    let mut desc = PipelineDescriptor::fullscreen(
        "resize sampling",
        shader,
        wgpu::TextureFormat::Rgba8Unorm,
    );
    desc.schema = velum::binding_schema! {3 => [BindingEntry {binding:11, visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture {sample_type:wgpu::TextureSampleType::Float {filterable:true}, view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None}]}
        .into();
    let template = pipeline::create_render(gpu, desc).unwrap();
    let set = velum::backend::bindings::create(gpu, 3, vec![(11, BindingResource::Target(target.clone()))])
        .unwrap();
    let material = material::create(template, vec![set])
        .unwrap();
    let geometry = std::sync::Arc::new(Geometry::generated(0..3));
    let texture  = output(gpu, 4, 4);
    for (size, color) in [(2, [255, 0, 0, 255]), (4, [0, 255, 0, 255])]
    {
        target::resize(&target, size, size).unwrap();
        let raw = target.clone();
        gpu
            .queue()
            .write_texture(
            raw.texture().as_raw().as_image_copy(),
            &color.repeat((size * size) as usize),
            wgpu::TexelCopyBufferLayout
            {
                offset:         0,
                bytes_per_row:  Some(size * 4),
                rows_per_image: None,
            },
            raw.texture().as_raw().size(),
        );
        let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
        phase.push(RenderObject::new(geometry.clone(), material.clone()));
        render(gpu, &texture, phase);
        assert_eq!(pixel(gpu, &texture), color);
    }
    assert_eq!(target.clone().revision(), 1);
}
fn compute_and_abandon(gpu: &context::Context)
{
    let allocator = buffer::BufferAllocator::new(gpu);
    let shader = shader::from_wgsl(gpu, Some("compute"), "@group(2) @binding(9) var<storage,read_write> x:array<u32>; @compute @workgroup_size(1) fn cs_main(){x[0]=42u;}")
        .unwrap();
    let schema = velum::binding_schema! {2 => [bindings::buffer_entry(9,wgpu::ShaderStages::COMPUTE,wgpu::BufferBindingType::Storage {read_only:false},4,false)]};
    let ctx = pipeline::create_compute(gpu, pipeline::ComputePipelineDescriptor
        {
            schema: schema.into(),
            ..pipeline::ComputePipelineDescriptor::new(ShaderEntry::new(shader, "cs_main"))
        })
        .unwrap();
    let buffer = buffer::storage_rw::<u32>(&allocator, 1)
        .unwrap();
    let set = velum::backend::bindings::create(gpu, 2, vec![(
            9,
            BindingResource::buffer(BufferRegion::from_buffer(&buffer).unwrap()),
        )])
        .unwrap();
    let texture   = output(gpu, 4, 4);
    let mut frame = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    {
        let (encoder, _) = frame.render_parts();
        let mut pass     = encoder.begin_compute_pass(&Default::default());
        pipeline::dispatch(&ctx, &[set.clone().into()], [1; 3], &mut pass).unwrap();
    }
    drop(frame);
    assert_eq!(report::snapshot().outcome, report::FrameOutcome::Abandoned);
    assert_eq!(report::snapshot().statistics.render.dispatches, 1);
    let frame = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    assert_eq!(report::snapshot().statistics.render.dispatches, 0);
    drop(frame);
}

fn compute_storage_texture_and_text_cleanup(gpu: &context::Context)
{
    let texture = gpu
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: None,
            size: wgpu::Extent3d
            {
                width:                 4,
                height:                4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING
                   | wgpu::TextureUsages::COPY_SRC
                   | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
    let shader=shader::from_wgsl(gpu, Some("storage texture"),r#"
@group(2) @binding(9) var image:texture_storage_2d<rgba8unorm,write>;
@compute @workgroup_size(1) fn cs_main(@builtin(global_invocation_id) id:vec3u) {textureStore(image,vec2i(id.xy),vec4f(1.,0.,1.,1.));}
"#)
        .unwrap();
    let schema = velum::binding_schema! {2 => [BindingEntry {binding:9,visibility:wgpu::ShaderStages::COMPUTE,ty:wgpu::BindingType::StorageTexture {access:wgpu::StorageTextureAccess::WriteOnly,format:wgpu::TextureFormat::Rgba8Unorm,view_dimension:wgpu::TextureViewDimension::D2},count:None}]};
    let context=pipeline::create_compute(gpu, pipeline::ComputePipelineDescriptor
        {
            schema: schema.into(),
            ..pipeline::ComputePipelineDescriptor::new(ShaderEntry::new(shader, "cs_main"))
        })
        .unwrap();
    let bindings=velum::try_binding_set! {context:gpu,group:2,entries:[9 => BindingResource::Texture(velum::backend::texture::view(&velum::backend::texture::Texture::from_raw(gpu, texture.clone()), &Default::default()))]}
        .unwrap();
    let mut renderer = velum::SceneRenderer::new();
    renderer.add_pass(pass::compute(
            Some("Compute test"),
            TextureWriteOperation
            {
                context:  context.clone(),
                bindings: bindings.clone(),
            },
        ));
    let mut data  = RenderData::new();
    let mut frame = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    frame.execute(&mut renderer, &mut data).unwrap();
    let report = frame.finish();
    assert_eq!(
        (
            report.statistics.render.compute_passes,
            report.statistics.render.dispatches,
            report.statistics.render.render_passes
        ),
        (1, 1, 0)
    );
    assert_eq!(pixel(gpu, &texture), [255, 0, 255, 255]);

    use velum::backend::text;
    let text_system = text::TextSystem::new(gpu, wgpu::TextureFormat::Rgba8Unorm);
    let label = text::create(&text_system, text::TextDescription
        {
            content:     "Velum",
            font_size:   12.,
            line_height: 16.,
            ..Default::default()
        })
        .unwrap();
    let batch         = text::create_batch(&text_system).unwrap();
    let second_batch  = text::create_batch(&text_system).unwrap();
    let instance      = text::Text::new(label.clone(), text::TextSpace::Screen);
    let camera        = velum::camera::Camera2D::new();
    let mut abandoned = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    text::prepare(
        abandoned.render_parts().0.retention_mut(),
        &batch,
        std::slice::from_ref(&instance),
        &text::TextView
        {
            resolution:   [4, 4],
            scale_factor: 2.,
            camera:       &camera,
        },
    )
        .unwrap();
    drop(abandoned);
    let mut next = OffscreenFrame::new(gpu, texture.create_view(&Default::default())).unwrap();
    text::prepare(
        next.render_parts().0.retention_mut(),
        &batch,
        std::slice::from_ref(&instance),
        &text::TextView
        {
            resolution:   [4, 4],
            scale_factor: 2.,
            camera:       &camera,
        },
    )
        .unwrap();
    assert!(matches!(
        text::prepare(
            next.render_parts().0.retention_mut(),
            &batch,
            std::slice::from_ref(&instance),
            &text::TextView {
                resolution: [4, 4],
                scale_factor: 1.,
                camera: &camera,
            }
        ),
        Err(text::TextError::FramePending)
    ));
    text::prepare(
        next.render_parts().0.retention_mut(),
        &second_batch,
        std::slice::from_ref(&instance),
        &text::TextView
        {
            resolution:   [4, 4],
            scale_factor: 1.,
            camera:       &camera,
        },
    )
        .unwrap();
    {
        let (encoder, view) = next.render_parts();
        let mut pass = pass::RenderPassBuilder::new()
            .with_color_attachment(view, |a| a.with_load_op(wgpu::LoadOp::Load))
            .begin(encoder);
        text::draw(&batch, &mut pass).unwrap();
        assert!(matches!(
            text::draw(&batch, &mut pass),
            Err(text::TextError::AlreadyDrawn)
        ));
    }
    {
        let (encoder, view) = next.render_parts();
        let mut pass = pass::RenderPassBuilder::new()
            .with_color_attachment(view, |a| a.with_load_op(wgpu::LoadOp::Load))
            .begin(encoder);
        text::draw(&second_batch, &mut pass).unwrap();
    }
    drop(second_batch);
    // Pending batch remains alive through submission.
    assert_eq!(next.finish().statistics.render.text_draws, 2);
    let mut retry = encoder::CommandEncoder::new(gpu, None);
    text::prepare(
        retry.retention_mut(),
        &batch,
        std::slice::from_ref(&instance),
        &text::TextView
        {
            resolution:   [4, 4],
            scale_factor: 1.,
            camera:       &camera,
        },
    )
        .unwrap();
    drop(retry);
}

#[test]
#[ignore = "Requires a GPU adapter"]
fn construction_macros_use_custom_context() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("GPU adapter");
    let ctx = pollster::block_on(context::create(&adapter, &Default::default())).unwrap();
    let foreign = pollster::block_on(context::create(&adapter, &Default::default())).unwrap();
    let uniform = buffer::uniform::<[f32; 4]>(&velum::backend::buffer::BufferAllocator::new(&ctx), 1).unwrap();
    let _layout = velum::bind_group_layout! {
        context: &ctx,
        wgpu::ShaderStages::VERTEX => uniform,
    };
    let (_, _group) = velum::bind_group! {
        context: &ctx,
        wgpu::ShaderStages::VERTEX => uniform,
    };

    let source = r#"
        @vertex fn vs_main() -> @builtin(position) vec4f { return vec4f(0.0); }
        @fragment fn fs_main() -> @location(0) vec4f { return vec4f(1.0); }
        @compute @workgroup_size(1) fn cs_main() {}
    "#;
    let shader = shader::from_wgsl(&ctx, Some("construction macros"), source).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let _bindings = velum::binding_set! {
        context: &ctx,
        group: 0,
        entries: [],
    };
    let connection = ctx.clone();
    let _compute = pipeline::create_compute(
        &connection,
        pipeline::ComputePipelineDescriptor::new(ShaderEntry::new(shader.clone(), "cs_main")),
    ).unwrap();
    let template = pipeline::create_render(
        &connection,
        PipelineDescriptor {
            label: String::from("construction macros"),
            ..PipelineDescriptor::new(shader, format)
        },
    ).unwrap();
    let _material = velum::material! {
        gpu: &ctx,
        context: template.clone(),
        bindings: [],
    };
    assert!(
        velum::try_material! {
            gpu: &foreign,
            context: template.clone(),
            bindings: [],
        }
        .is_err()
    );
}
