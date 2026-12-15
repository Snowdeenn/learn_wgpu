//! Differential checks against wgpu-core 30, without a window or surface.
use super::*;
use crate::backend::{context, shader};

fn check(context: &context::Context, gpu: bool)
{
    let limits = context.device().limits();
    // Vertex fetch accepts any component count with the same scalar kind.
    for (format, valid) in [
        (wgpu::VertexFormat::Float32, true),
        (wgpu::VertexFormat::Float32x2, true),
        (wgpu::VertexFormat::Float32x4, true),
        (wgpu::VertexFormat::Unorm8x4, true),
        (wgpu::VertexFormat::Uint32x4, false),
        (wgpu::VertexFormat::Sint32x4, false),
    ]
    {
        let source = "@vertex fn vs_main(@location(0) v: vec3f) -> @builtin(position) vec4f { return vec4f(v, 1.); } @fragment fn fs_main() -> @location(0) vec4f { return vec4f(1.); }";
        let shader = shader::from_wgsl(context, None, source).unwrap();
        let mut desc = PipelineDescriptor::new(shader, wgpu::TextureFormat::Rgba8Unorm);
        desc.vertex_layouts = vec![Some(VertexLayout {
            stride: 16,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: vec![wgpu::VertexAttribute {
                format,
                offset: 0,
                shader_location: 0,
            }],
        })];
        assert_eq!(
            vertex::validate_vertex_layouts(&desc.vertex, &desc.vertex_layouts, &limits).is_ok(),
            valid,
            "{format:?}"
        );
        if gpu
        {
            compare_raw(context, &desc, valid);
        }
        let layout = desc.vertex_layouts[0].as_mut().unwrap();
        layout.attributes.push(layout.attributes[0]);
        assert!(
            vertex::validate_vertex_layouts(&desc.vertex, &desc.vertex_layouts, &limits).is_err()
        );
        desc.vertex_layouts[0]
            .as_mut()
            .unwrap()
            .attributes
            .truncate(1);
        desc.vertex_layouts[0].as_mut().unwrap().attributes[0].offset = 1;
        assert!(
            vertex::validate_vertex_layouts(&desc.vertex, &desc.vertex_layouts, &limits).is_err()
        );
    }
    for (out, input, interpolation, valid) in [
        ("vec4f", "vec4f", "perspective", true),
        ("vec4f", "vec2f", "perspective", true),
        ("vec4f", "f32", "perspective", true),
        ("vec2f", "vec4f", "perspective", false),
        ("f32", "vec2f", "perspective", false),
        ("vec4f", "vec4f", "linear", false),
    ]
    {
        let source = format!(
            "struct Out {{ @builtin(position) p: vec4f, @location(0) v: {out} }} @vertex fn vs_main() -> Out {{ return Out(vec4f(0.,0.,0.,1.), {out}(1.)); }} @fragment fn fs_main(@location(0) @interpolate({interpolation}, center) v: {input}) -> @location(0) vec4f {{ return vec4f(1.); }}"
        );
        let shader = shader::from_wgsl(context, None, &source).unwrap();
        let desc   = PipelineDescriptor::new(shader, wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(
            io::validate_stage_interfaces(&desc.vertex, desc.fragment.as_ref()).is_ok(),
            valid,
            "{out} -> {input}, {interpolation}"
        );
        if gpu
        {
            compare_raw(context, &desc, valid);
        }
    }
    for (output, format, valid) in [
        ("vec4f", wgpu::TextureFormat::Rgba8Unorm, true),
        ("vec2f", wgpu::TextureFormat::Rgba8Unorm, false),
        ("f32", wgpu::TextureFormat::Rgba8Unorm, false),
        ("vec4f", wgpu::TextureFormat::R32Float, true),
        ("f32", wgpu::TextureFormat::R32Float, true),
        ("vec4u", wgpu::TextureFormat::Rgba8Unorm, false),
        ("vec4u", wgpu::TextureFormat::Rgba8Uint, true),
    ]
    {
        let source = format!(
            "@vertex fn vs_main() -> @builtin(position) vec4f {{ return vec4f(0.,0.,0.,1.); }} @fragment fn fs_main() -> @location(0) {output} {{ return {output}(1); }}"
        );
        let shader = shader::from_wgsl(context, None, &source).unwrap();
        let desc   = PipelineDescriptor::new(shader, format);
        assert_eq!(
            io::validate_fragment_outputs(desc.fragment.as_ref(), &desc.targets, None, &limits)
                .is_ok(),
            valid,
            "{output} -> {format:?}"
        );
        if gpu
        {
            compare_raw(context, &desc, valid);
        }
    }

    // wgpu permits an attachment without a corresponding fragment output.
    let source = "@vertex fn vs_main() -> @builtin(position) vec4f { return vec4f(0.,0.,0.,1.); } @fragment fn fs_main() {}";
    let shader = shader::from_wgsl(context, None, source).unwrap();
    let desc = PipelineDescriptor::new(shader, wgpu::TextureFormat::Rgba8Unorm);
    assert!(
        io::validate_fragment_outputs(desc.fragment.as_ref(), &desc.targets, None, &limits).is_ok()
    );
    if gpu
    {
        compare_raw(context, &desc, true);
    }
}

fn compare_raw(context: &context::Context, desc: &PipelineDescriptor, expected: bool)
{
    let device = context.device();
    let buffers: Vec<_> = desc
        .vertex_layouts
        .iter()
        .map(|l|
        {
            l
                .as_ref()
                .map(|l| wgpu::VertexBufferLayout
                {
                    array_stride: l.stride,
                    step_mode:    l.step_mode,
                    attributes:   &l.attributes,
                })
        })
        .collect();
    let vertex_module   = desc.vertex.shader.module();
    let fragment_module = desc.fragment.as_ref().map(|f| f.shader.module());
    let scope           = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor
        {
            label:  Some("compatibility oracle"),
            layout: None,
            vertex: wgpu::VertexState
            {
                module:              &vertex_module,
                entry_point:         Some(&desc.vertex.entry_point),
                compilation_options: Default::default(),
                buffers:             &buffers,
            },
            fragment: desc
                .fragment
                .as_ref()
                .map(|f| wgpu::FragmentState
                {
                    module:              fragment_module.as_ref().unwrap(),
                    entry_point:         Some(&f.entry_point),
                    compilation_options: Default::default(),
                    targets:             &desc.targets,
                }),
            primitive:      desc.primitive,
            depth_stencil:  desc.depth_stencil.clone(),
            multisample:    desc.multisample,
            multiview_mask: None,
            cache:          None,
        });
    let error = pollster::block_on(scope.pop());
    assert_eq!(error.is_none(), expected, "raw wgpu: {error:?}");
    assert_eq!(
        create_render(context, desc.clone()).is_ok(),
        expected,
        "Velum pipeline"
    );
}

#[test]
fn cpu_pipeline_compatibility()
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    check(&context::from_raw(device, queue), false);
}

#[test]
#[ignore = "requires a real GPU adapter; run with --ignored"]
fn gpu_pipeline_compatibility() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("GPU adapter required");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    check(&context::from_raw(device, queue), true);
}
