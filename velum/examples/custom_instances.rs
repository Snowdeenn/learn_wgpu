// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Application CPU objects and a custom GPU format, without the optional standard module.
use velum::backend::{
    Geometry, InstanceBinding, InstanceSource, Material, ObjectInstance, PhaseId,
    SortPolicy, bindings, context,
    instances::{self, Instance},
    object::{self, RenderPhase},
    pass,
    renderer::OffscreenFrame,
    shader,
};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Payload {
    transform: [f32; 4],
    color: [f32; 4],
}
struct Body
{
    geometry: std::sync::Arc<Geometry>,
    material: Material,
    payload:  Payload,
}
impl Instance for Body
{
}
impl InstanceSource for Body
{
    type Gpu = Payload;
    fn gpu_data(&self) -> Payload
    {
        self.payload
    }
    fn binding() -> InstanceBinding
    {
        InstanceBinding::Storage
        {
            group:   3,
            binding: 7,
        }
    }
}
impl ObjectInstance for Body
{
    fn geometry(&self) -> std::sync::Arc<Geometry>
    {
        self.geometry.clone()
    }
    fn material(&self) -> Material
    {
        self.material.clone()
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>>
{
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter  = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let gpu = &pollster::block_on(context::create(&adapter, &Default::default()))?;
    let shader = shader::from_wgsl(
        gpu,
        Some("application payload"),
        r#"
struct Instance { transform:vec4f, color:vec4f }
@group(3) @binding(7) var<storage,read> objects:array<Instance>;
struct Out { @builtin(position) p:vec4f, @location(0) color:vec4f }
@vertex fn vs_main(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->Out {
    var positions=array<vec2f,3>(vec2f(-1.,-1.),vec2f(1.,-1.),vec2f(0.,1.));
    let object=objects[i];
    return Out(vec4f(positions[v]*object.transform.zw+object.transform.xy,0.,1.),object.color);
}
@fragment fn fs_main(input:Out)->@location(0) vec4f {return input.color;}
"#,
    )?;
    let pipeline_context = velum::try_pipeline_context! {
        shader: shader,
        format: wgpu::TextureFormat::Rgba8Unorm,
        bindings: [],
        label: "application payload".into(),
        schema: velum::binding_schema! {
            3 => [bindings::buffer_entry(
                7, wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true }, 32, false,
            )],
        }.into(),
    }?;
    let material = velum::try_material! {context:pipeline_context,bindings:[]}?;
    let geometry = std::sync::Arc::new(Geometry::generated(0..3));
    let objects = [
        Body
    {
        geometry: geometry.clone(),
        material: material.clone(),
        payload: Payload
        {
            transform: [-0.45, 0., 0.4, 0.7],
            color:     [1., 0.2, 0.1, 1.],
        },
    },
        Body
    {
        geometry: geometry.clone(),
        material: material.clone(),
        payload: Payload
        {
            transform: [0.45, 0., 0.4, 0.7],
            color:     [0.1, 0.8, 0.4, 1.],
        },
    },
    ];
    let output = gpu.device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: Some("custom instance output"),
            size: wgpu::Extent3d
            {
                width:                 64,
                height:                64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage:           wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats:    &[],
        });
    let mut frame = OffscreenFrame::new(gpu, output.create_view(&Default::default()))?;
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    let allocator = velum::backend::buffer::BufferAllocator::new(gpu);
    let mut instance_uploader = velum::backend::instances::InstanceUploader::<
        _, velum::memory::Elements<velum::validation::Const<1024>>,
    >::new(&allocator);
    instances::submit(&mut instance_uploader, &objects, &mut phase)?;
    let mut data     = velum::RenderData::new();
    let phase        = data.insert(phase);
    let mut renderer = velum::SceneRenderer::new();
    renderer.add_pass(pass::render(
            Some("Custom instances"),
            pass::PassTarget::Surface,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            object::PhaseOperation
            {
                phase
            },
            true,
        ));
    frame.execute(&mut renderer, &mut data)?;
    let statistics = frame.finish().statistics;
    assert_eq!((statistics.render.draw_calls, statistics.render.drawn_instances), (1, 2));
    println!(
        "{} draw, {} instances applicatives, {} octets transférés",
        statistics.render.draw_calls, statistics.render.drawn_instances, statistics.uploads.total_bytes()
    );
    Ok(())
}
