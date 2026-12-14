// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::{buffer, context::Context, BufferRegion};

use super::*;

fn context() -> Context
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    super::super::context::from_raw(device, queue)
}

#[test]
fn clones_own_resources_and_updates_are_transactional()
{
    let gpu       = context();
    let allocator = super::super::buffer::BufferAllocator::new(&gpu);
    let buffer    = super::super::buffer::uniform::<[f32; 4]>(&allocator, 1).unwrap();
    let region    = BufferRegion::from_buffer(&buffer).unwrap();
    let set       = create(&gpu, 0, vec![(0, BindingResource::buffer(region.clone()))]).unwrap();
    let retained  = set.clone();
    drop(set);
    drop(buffer);
    drop(allocator);
    drop(gpu);
    let schema = GroupSchema
    {
        index: 0,
        entries: vec![buffer_entry(0,
        wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Uniform, 16, false)]
    };
    assert!(schema.try_resolve(&retained).is_ok());
    assert!(retained.replace_entries(vec![(0, BindingResource::buffer(region.clone())),
        (0, BindingResource::buffer(region.clone()))]).is_err());
    assert_eq!(retained.entries().len(), 1);
    let observer = retained.clone();
    retained.replace_entries(vec![]).unwrap();
    assert!(observer.entries().is_empty());
    assert!(schema.try_resolve(&observer).is_err());
}

#[test]
fn sets_validate_devices_without_registered_contexts()
{
    let gpu       = context();
    let other     = context();
    let alias     = super::super::context::from_raw(gpu.device().clone(), gpu.queue().clone());
    let allocator = buffer::BufferAllocator::new(&gpu);
    let resource  = BindingResource::uniform(&allocator, &[1.0_f32; 4]).unwrap();
    assert!(create(&other, 0, vec![(0, resource.clone())]).is_err());
    assert!(create(&alias, 0, vec![(0, resource)]).is_ok());
}
