// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::*;
use crate::backend::{bindings, context, BindingResource, BindingSet};

#[test]
fn mip_options_reject_invalid_or_unimplemented_chains()
{
    assert_eq!(Mipmaps::None.level_count(7, 3).unwrap(), 1);
    assert_eq!(Mipmaps::Levels(1).level_count(7, 3).unwrap(), 1);
    assert_eq!(Mipmaps::FullChain.level_count(1, 1).unwrap(), 1);
    for count in [0, 4, u32::MAX]
    {
        assert!(matches!(Mipmaps::Levels(count).level_count(7, 3), Err(TextureError::InvalidMipLevelCount { .. })));
    }
    for option in [Mipmaps::FullChain, Mipmaps::Levels(2), Mipmaps::Levels(3)]
    {
        assert!(matches!(option.level_count(7, 3), Err(TextureError::UnsupportedMipmaps { .. })));
    }
    assert!(matches!(Mipmaps::None.level_count(0, 1), Err(TextureError::InvalidDimensions)));
    assert!(matches!(LoadOptions::default().validate(8, 1, 4), Err(TextureError::TextureDimensionTooBig { .. })));
}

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
fn owned_views_keep_resources_alive_and_validate_devices()
{
    let gpu        = test_context();
    let other      = test_context();
    let registered = context::register(gpu.device().clone(), gpu.queue().clone());
    // Distinct context registrations of one device must remain compatible.
    let alias   = context::register(gpu.device().clone(), gpu.queue().clone());
    let foreign = context::register(other.device().clone(), other.queue().clone());
    let texture = create(&gpu, &descriptor());
    let weak    = std::sync::Arc::downgrade(&texture.inner);
    let view    = view(&texture, &Default::default());
    let set = |context_id, resource| BindingSet
    {
        context: Some(context_id),
        group:   0,
        entries: vec![(0, resource)]
    };
    assert!(bindings::try_register(set(foreign.id(), BindingResource::Texture(view.clone()))).is_err());
    assert!(bindings::try_register(set(foreign.id(), BindingResource::TextureArray(vec![view.clone()]))).is_err());
    let owner = bindings::try_register(set(alias.id(), BindingResource::Texture(view.clone()))).unwrap();
    drop(texture);
    drop(view);
    drop(registered);
    drop(gpu);
    assert!(weak.upgrade().is_some());
    drop(owner);
    assert!(weak.upgrade().is_none());
}

#[test]
fn arrays_atlases_and_load_options_are_owned_and_checked()
{
    let gpu     = test_context();
    let texture = create(&gpu, &descriptor());
    // One-layer arrays still require a D2Array view and layout.
    let array = TextureArray::from_texture(texture.clone()).unwrap();
    assert_eq!(array.layers(), 1);
    let sprite = sprite_array(array).unwrap();
    assert!(matches!(sprite.resource(), TextureResource::Array(_)));
    let owned_atlas = atlas(texture.clone(), [AtlasRect
        {
            name:   "sprite".into(),
            x:      1,
            y:      0,
            width:  1,
            height: 2
        }])
        .unwrap();
    let handle = atlas_region(&owned_atlas, "sprite").unwrap();
    assert_eq!(handle.region().uv_min, [0.5, 0.0]);
    drop(owned_atlas);
    drop(texture);
    assert_eq!(handle.texture().as_raw().width(), 2);
    assert!(atlas_region(handle.atlas(), "missing").is_none());
    assert!(matches!(atlas(handle.texture().clone(), [AtlasRect { name: "bad".into(), x: u32::MAX, y: 0, width: 2, height: 1 }]), Err(AtlasError::InvalidRectangle { .. })));
    let path = std::env::temp_dir().join(format!("velum-texture-{}-{}.png", std::process::id(), context::next_id()));
    image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255])).save(&path).unwrap();
    let options = || LoadOptions
    {
        mipmaps: Mipmaps::FullChain,
        ..Default::default()
    };
    assert!(matches!(load_with(&gpu, &path, options()), Err(TextureError::UnsupportedMipmaps { .. })));
    assert!(matches!(load_array_with(&gpu, &[&path], options()), Err(TextureError::UnsupportedMipmaps { .. })));
    let loaded = load_array(&gpu, &[&path]).unwrap();
    assert_eq!(loaded.texture().as_raw().mip_level_count(), 1);
    assert!(sprite_array(loaded).is_ok());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn sprite_materials_retain_views_and_use_the_pipeline_device()
{
    use crate::backend::standard;
    let gpu        = test_context();
    let foreign    = test_context();
    let registered = context::register(gpu.device().clone(), gpu.queue().clone());
    let pipeline = standard::try_context(Some(registered.id()), wgpu::TextureFormat::Rgba8Unorm, standard::Slots::default(), Some(false), None, None)
        .unwrap()
        .share();
    let foreign_sprite = sprite_texture(create(&foreign, &descriptor())).unwrap();
    assert!(standard::try_sprite_material(pipeline.clone(), foreign_sprite, standard::Slots::default()).is_err());
    let texture  = create(&gpu, &descriptor());
    let weak     = std::sync::Arc::downgrade(&texture.inner);
    let sprite   = sprite_texture(texture).unwrap();
    let material = standard::try_sprite_material(pipeline, sprite, standard::Slots::default()).unwrap();
    assert!(weak.upgrade().is_some());
    drop(material);
    assert!(weak.upgrade().is_none());
}


#[test]
fn group_schemas_assemble_texture_sets_and_retain_views()
{
    let gpu        = test_context();
    let context    = context::register(gpu.device().clone(), gpu.queue().clone());
    let texture    = create(&gpu, &descriptor());
    let weak       = std::sync::Arc::downgrade(&texture.inner);
    let sprite     = sprite_texture(texture).unwrap();
    let mut schema = bindings::sampled_texture_group(2, wgpu::TextureViewDimension::D2);
    let mut set = BindingSet
    {
        context: Some(context.id()),
        group:   2,
        entries: vec![
            (0, BindingResource::Texture(sprite.data().view.clone())),
            (1, BindingResource::Sampler(sprite.data().sampler.clone())),
        ],
    };
    let first = schema.try_resolve(&set).unwrap();
    assert_eq!(first.index, 2);
    // The same texture can be assembled at unrelated shader locations.
    schema.index = 3;
    assert!(schema.try_resolve(&set).is_err());
    set.group                 = 3;
    schema.entries[0].binding = 7;
    schema.entries[1].binding = 11;
    set.entries[0].0          = 7;
    set.entries[1].0          = 11;
    let second = schema.try_resolve(&set).unwrap();
    assert_eq!(second.index, 3);
    let missing = set.entries.pop().unwrap();
    assert!(schema.try_resolve(&set).is_err());
    set.entries.push(missing);
    if let wgpu::BindingType::Texture { view_dimension, .. } = &mut schema.entries[0].ty
    {
        *view_dimension = wgpu::TextureViewDimension::D2Array;
    }
    assert!(schema.try_resolve(&set).is_err());
    drop(set);
    drop(sprite);
    assert!(weak.upgrade().is_some());
    drop(first);
    assert!(weak.upgrade().is_some());
    drop(second);
    assert!(weak.upgrade().is_none());
}
