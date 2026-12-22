// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::context;
fn test_context() -> context::Context
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    context::from_raw(device, queue)
}

fn descriptor() -> wgpu::TextureDescriptor<'static>
{
    wgpu::TextureDescriptor
    {
        label: Some("Owned texture regression"),
        size: wgpu::Extent3d
        {
            width:                 2,
            height:                2,
            depth_or_array_layers: 1
        },
        mip_level_count: 1,
        sample_count:    1,
        dimension:       wgpu::TextureDimension::D2,
        format:          wgpu::TextureFormat::Rgba8Unorm,
        usage:           wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats:    &[],
    }
}

#[test]
fn sprite_materials_retain_views_and_use_the_pipeline_device()
{
    use crate::standard;
    use crate::backend::texture::*;
    let gpu        = test_context();
    let foreign    = test_context();
    let registered = context::from_raw(gpu.device().clone(), gpu.queue().clone());
    let pipeline = standard::sprite::create_pipeline(&registered, wgpu::TextureFormat::Rgba8Unorm, None, None)
        .unwrap();
    let foreign_sprite = sprite_texture(create(&foreign, &descriptor())).unwrap();
    assert!(standard::sprite::create_material(pipeline.clone(), foreign_sprite).is_err());
    let texture  = create(&gpu, &descriptor());
    let sprite   = sprite_texture(texture).unwrap();
    let material = standard::sprite::create_material(pipeline, sprite).unwrap();
    drop(registered);
    drop(gpu);
    let schema   = &material.pipeline().schema().groups[2];
    let retained = schema.try_resolve(&material.bindings()[0]).unwrap();
    drop(material);
    // The resolved group owns its views and device independently of the material.
    drop(retained);
}
