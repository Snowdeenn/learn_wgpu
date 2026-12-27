#[cfg(feature = "standard")]
use velum::standard;
use velum::backend::{
    bindings::BindingSchema,
    context,
    pipeline::{self, ShaderEntry, compute},
    shader,
};

#[test]
fn compute_owns_its_context_and_rejects_foreign_shaders_without_a_registry()
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = context::from_raw(device, queue);
    let shader = shader::from_wgsl(
        &gpu,
        Some("owned compute"),
        "@compute @workgroup_size(1) fn cs_main() {}",
    )
        .unwrap();
    let descriptor =
        pipeline::ComputePipelineDescriptor::new(ShaderEntry::new(shader.clone(), "cs_main"));
    let pipeline        = compute::create_compute(&gpu, descriptor.clone()).unwrap();
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let foreign         = context::from_raw(device, queue);
    assert!(compute::create_compute(&foreign, descriptor).is_err());
    let inferred = velum::try_compute_context! {
        shader: ShaderEntry::new(shader.clone(), "cs_main"), schema: BindingSchema::default(),
    }
        .unwrap();
    let explicit = velum::try_compute_context! {
        context: &gpu, shader: ShaderEntry::new(shader, "cs_main"), schema: BindingSchema::default(),
    }
        .unwrap();
    let owner = pipeline.clone();
    drop(gpu);
    drop(pipeline);
    let mut encoder = velum::backend::encoder::CommandEncoder::new(owner.context(), None);
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let max = owner
            .context()
            .device()
            .limits()
            .max_compute_workgroups_per_dimension;
        assert!(compute::dispatch(&owner, &[], [max + 1, 1, 1], &mut pass).is_err());
        compute::dispatch(&owner, &[], [1, 1, 1], &mut pass).unwrap();
        compute::dispatch(&inferred, &[], [1, 1, 1], &mut pass).unwrap();
        compute::dispatch(&explicit, &[], [1, 1, 1], &mut pass).unwrap();
    }
    velum::backend::encoder::submit(encoder.finish());
}

#[test]
fn builders_and_standard_helpers_use_only_the_supplied_context()
{
    use velum::backend::{
        bind_group::{BindGroupBuilder, BindGroupLayoutBuilder},
        buffer,
        sampler::SamplerBuilder,
        texture::TextureBuilder,
    };
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = context::from_raw(device, queue);
    let _texture        = TextureBuilder::new().build(&gpu);
    let _sampler        = SamplerBuilder::new().build(&gpu);
    let allocator       = buffer::BufferAllocator::new(&gpu);
    let uniform         = buffer::uniform::<[f32; 4]>(&allocator, 1).unwrap();
    let (layout, _group) =
        velum::try_bind_group! { context: &gpu, wgpu::ShaderStages::VERTEX => uniform }.unwrap();
    let _layout =
        velum::try_bind_group_layout! { context: &gpu, wgpu::ShaderStages::VERTEX => uniform }.unwrap();
    let region       = uniform.region().unwrap();
    let (raw, range) = region.raw_region();
    let _group = BindGroupBuilder::new()
        .with_buffer_bytes(
        raw,
        range.start,
        wgpu::BufferSize::new(range.end - range.start),
    )
        .build(&gpu, &layout);
    let empty = BindGroupLayoutBuilder::new().build(&gpu);
    let layout = gpu
        .device()
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor
        {
            label:              None,
            bind_group_layouts: &[Some(&empty)],
            immediate_size:     0,
        });
    let shader = shader::from_wgsl(&gpu, None, "@vertex fn vs_main() -> @builtin(position) vec4f { return vec4f(0.0); } @fragment fn fs_main() -> @location(0) vec4f { return vec4f(1.0); } @compute @workgroup_size(1) fn cs_main() {}")
        .unwrap();
    let module   = shader.module();
    let _compute = compute::ComputePipelineBuilder::from_layout(&layout, &module).build(&gpu);
    let _render = pipeline::RenderPipelineBuilder::from_layout(&layout, &module)
        .with_fragment_shader(&module)
        .with_fragment_entry_point("fs_main")
        .build(&gpu);
    #[cfg(feature = "standard")]
    {
        let cameras = standard::Cameras::new(&gpu, (1, 0)).unwrap();
        for kind in [None, Some(false), Some(true)]
        {
            let pipeline = (match kind
            {
                None        => standard::mesh::create_pipeline,
                Some(false) => standard::sprite::create_pipeline,
                Some(true)  => standard::sprite_array::create_pipeline
            })(&gpu, wgpu::TextureFormat::Rgba8Unorm, None, None)
                .unwrap();
            assert!(pipeline.context().same_device(&gpu));
        }
        drop(gpu);
        cameras
            .update(&velum::camera::Camera2D::new(), [64, 64], 1.0)
            .unwrap();
    }
}
