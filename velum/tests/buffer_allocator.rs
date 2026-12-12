// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use velum::backend::{buffer::{self, BufferAllocator, BufferKind, BufferRegion}, context::{self, Context}};

struct Readback;
impl BufferKind for Readback
{
    const USAGE: wgpu::BufferUsages = wgpu::BufferUsages::COPY_SRC;
}

fn adapter() -> wgpu::Adapter
{
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    pollster::block_on(instance.request_adapter(&Default::default())).expect("GPU adapter")
}

fn read(context: &Context, buffer: &wgpu::Buffer, bytes: u64) -> Vec<u32>
{
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, ..bytes, move |result| tx.send(result).unwrap());
    context.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    let view   = buffer.get_mapped_range(..bytes).unwrap();
    let values = bytemuck::cast_slice(&view).to_vec();
    drop(view);
    buffer.unmap();
    values
}

#[test]
#[ignore = "Requires a GPU adapter"]
fn allocation_owners_devices_and_imports()
{
    let adapter = adapter();
    let gpu = Context::new(&adapter).unwrap();
    let alias = Context::from_device(gpu.device.clone(), gpu.queue.clone());
    let foreign = Context::new(&adapter).unwrap();
    let allocator = BufferAllocator::new(&gpu);
    let second = BufferAllocator::new(&alias);
    let vertices = buffer::vertex::<u32>(&allocator, 4).unwrap();
    let indices = buffer::index::<u32>(&second, 4).unwrap();
    let region = vertices.region().unwrap();
    let subregion = region.subregion(4..12).unwrap();
    assert!(region.subregion(0..17).is_err());
    assert!(region.subregion(4..4).is_err());
    assert_eq!(subregion.len(), 8);
    region.validate_device(&alias, wgpu::BufferUsages::VERTEX).unwrap();
    indices.region().unwrap().validate_device(&gpu, wgpu::BufferUsages::INDEX).unwrap();
    assert!(region.validate_device(&foreign, wgpu::BufferUsages::VERTEX).is_err());
    assert!(region.validate_device(&gpu, wgpu::BufferUsages::UNIFORM).is_err());
    let clone = vertices.clone();
    drop(vertices);
    clone.write(0, &[1, 2, 3, 4]).unwrap();
    assert!(clone.write(4, &[1, 2, 3, 4]).is_err());
    assert!(clone.write(1, &[1]).is_err());
    assert!(clone.write(u64::MAX, &[1]).is_err());
    drop(clone);
    drop(region);
    assert_eq!(allocator.memory_stats().active_allocations, 1);
    drop(subregion);
    assert_eq!(allocator.memory_stats().active_allocations, 0);
    assert_eq!(second.memory_stats().active_allocations, 1);
    assert!(buffer::uniform::<u32>(&allocator, 0).is_err());
    assert!(buffer::uniform::<u32>(&allocator, u64::MAX).is_err());

    for usage in [wgpu::BufferUsages::COPY_SRC, wgpu::BufferUsages::COPY_DST,
        wgpu::BufferUsages::UNIFORM, wgpu::BufferUsages::STORAGE,
        wgpu::BufferUsages::VERTEX, wgpu::BufferUsages::INDEX]
    {
        let external = gpu.device.create_buffer(&wgpu::BufferDescriptor
            { label: None, size: 16, usage, mapped_at_creation: false });
        let imported = BufferRegion::import(&gpu, external.clone(), 0..16).unwrap();
        imported.validate_device(&alias, usage).unwrap();
        assert!(BufferRegion::import(&foreign, external.clone(), 0..16).is_err());
        assert!(BufferRegion::import(&gpu, external.clone(), 4..20).is_err());
        assert!(BufferRegion::import(&gpu, external, 8..8).is_err());
    }

    // Composition réelle de régions issues d'arenas différentes sur un device.
    let registered = context::register(gpu.device.clone(), gpu.queue.clone());
    let foreign_id = context::register(foreign.device.clone(), foreign.queue.clone());
    let vertex = buffer::vertex::<u32>(&allocator, 4).unwrap();
    let geometry = velum::backend::geometry::Geometry
    {
        context: Some(registered.id()),
        vertices: vec![velum::backend::VertexBuffer { slot: 0, region: vertex.region().unwrap() }],
        indices: Some(velum::backend::IndexBuffer { region: indices.region().unwrap(), format: wgpu::IndexFormat::Uint32 }),
        elements: 0..4,
        base_vertex: 0,
    };
    geometry.validate().unwrap();
    let uniform = buffer::uniform::<u32>(&allocator, 1).unwrap();
    assert!(velum::try_bind_group! { context_id: Some(registered.id()), wgpu::ShaderStages::VERTEX => uniform }.is_ok());
    assert!(velum::try_bind_group! { context_id: Some(foreign_id.id()), wgpu::ShaderStages::VERTEX => uniform }.is_err());
    let mut invalid = geometry.clone();
    invalid.context = Some(foreign_id.id());
    assert!(invalid.validate().is_err());

    // Aucun registre : l'allocation conserve seule l'allocateur et le contexte.
    let survivor = {
        let local = Context::new(&adapter).unwrap();
        let allocator = BufferAllocator::new(&local);
        buffer::uniform::<u32>(&allocator, 1).unwrap()
    };
    survivor.write(0, &[7]).unwrap();
    let region = survivor.region().unwrap();
    drop(survivor);
    assert_eq!(region.len(), 4);

    // La suppression d'un ancien ContextId n'invalide pas les buffers créés.
    let registered = context::register(gpu.device.clone(), gpu.queue.clone());
    let retained = {
        let gpu = context::context(Some(registered.id()));
        buffer::uniform::<u32>(&BufferAllocator::new(&gpu), 1).unwrap()
    };
    drop(registered);
    retained.write(0, &[9]).unwrap();
}

#[test]
#[ignore = "Requires a GPU adapter"]
fn pending_encoders_and_submissions_never_reuse_retired_storage()
{
    let gpu = Context::new(&adapter()).unwrap();
    let allocator = BufferAllocator::new(&gpu);
    let source = buffer::allocate_in::<u32, Readback>(&allocator, 4).unwrap();
    source.write(0, &[11, 22, 33, 44]).unwrap();
    let (raw, bytes) = source.raw_region();
    let output = gpu.device.create_buffer(&wgpu::BufferDescriptor
        {
            label: None,
            size: 48,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
    let mut first = gpu.device.create_command_encoder(&Default::default());
    let mut second = gpu.device.create_command_encoder(&Default::default());
    let mut abandoned = gpu.device.create_command_encoder(&Default::default());
    first.copy_buffer_to_buffer(&raw, bytes.start, &output, 0, 16);
    second.copy_buffer_to_buffer(&raw, bytes.start, &output, 16, 16);
    abandoned.copy_buffer_to_buffer(&raw, bytes.start, &output, 32, 16);
    let first = first.finish();
    drop(raw);
    drop(source);
    assert_eq!(allocator.memory_stats().active_allocations, 0);

    // Even an unsubmitted command buffer must keep its original bytes.
    let replacement = buffer::allocate_in::<u32, Readback>(&allocator, 4).unwrap();
    replacement.write(0, &[99; 4]).unwrap();
    gpu.queue.submit([first]);
    drop(replacement);
    let third = buffer::allocate_in::<u32, Readback>(&allocator, 4).unwrap();
    third.write(0, &[88; 4]).unwrap();
    drop(third);
    // The second encoder finishes after two generations of its page were retired.
    let second = second.finish();
    drop(abandoned);
    drop(allocator);
    gpu.queue.submit([second]);
    assert_eq!(read(&gpu, &output, 48), vec![11, 22, 33, 44, 11, 22, 33, 44, 0, 0, 0, 0]);
}
