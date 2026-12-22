// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{mesh::MeshInstance, sprite::SpriteInstance, sprite_array::SpriteArrayInstance};
use std::mem::{align_of, offset_of, size_of};
use wgpu::naga;

// Check the complete host/storage contract, including tail padding and array stride.
fn layout<T>(source: &str, name: &str, expected_size: usize, fields: &[(&str, usize)])
{
    let module = naga::front::wgsl::parse_str(source).expect("WGSL parses");
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .expect("WGSL validates, including vertex/fragment interfaces");
    let (handle, ty) = module.types.iter().find(|(_, ty)| ty.name.as_deref() == Some(name)).unwrap();
    let naga::TypeInner::Struct { members, span } = &ty.inner else
    {
        panic!("payload is a struct")
    };
    assert_eq!(size_of::<T>(), expected_size);
    assert_eq!(size_of::<T>(), *span as usize);
    assert_eq!(align_of::<T>(), 16);
    assert_eq!(members.len(), fields.len());
    for (member, &(name, offset)) in members.iter().zip(fields)
    {
        assert_eq!(member.name.as_deref(), Some(name));
        assert_eq!(member.offset as usize, offset, "{name}");
    }
    let mut layouter = naga::proc::Layouter::default();
    layouter.update(module.to_ctx()).unwrap();
    assert_eq!(layouter[handle].alignment.to_string(), "16");
    let (_, instances) = module.global_variables.iter().find(|(_, v)| v.name.as_deref() == Some("dummies")).unwrap();
    assert_eq!(instances.space, naga::AddressSpace::Storage { access: naga::StorageAccess::LOAD });
    assert_eq!(instances.binding, Some(naga::ResourceBinding { group: 0, binding: 0 }));
    let naga::TypeInner::Array { base, stride, .. } = module.types[instances.ty].inner else
    {
        panic!("instances are an array")
    };
    assert_eq!(base, handle);
    assert_eq!(stride as usize, size_of::<T>());
}

macro_rules! offsets {
    ($ty:ty; $($field:ident),+ $(,)?) => { &[$((stringify!($field), offset_of!($ty, $field))),+] };
}
#[test]
fn specialized_payloads_match_all_wgsl_members_alignments_and_strides()
{
    layout::<MeshInstance>(super::mesh::SHADER, "MeshInstance", 48,
        offsets!(MeshInstance; color, offset, scale, rotation, depth, _padding));
    layout::<SpriteInstance>(super::sprite::SHADER, "SpriteInstance", 64,
        offsets!(SpriteInstance; color, offset, scale, rotation, depth, uv_min, uv_max, _padding));
    layout::<SpriteArrayInstance>(super::sprite_array::SHADER, "SpriteArrayInstance", 48,
        offsets!(SpriteArrayInstance; color, offset, scale, layer, rotation, depth, _padding));
}

#[test]
fn material_creation_rejects_texture_dimension_mismatch()
{
    use crate::backend::{context, texture};
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu = context::from_raw(device, queue);
    let d2 = super::sprite::create_pipeline(&gpu, wgpu::TextureFormat::Rgba8Unorm, None, None).unwrap();
    let array = super::sprite_array::create_pipeline(&gpu, wgpu::TextureFormat::Rgba8Unorm, None, None).unwrap();
    let raw = gpu
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: None,
            size: wgpu::Extent3d
            {
                width:                 1,
                height:                1,
                depth_or_array_layers: 1
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage:           wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats:    &[],
        });
    let texture  = texture::Texture::from_raw(&gpu, raw);
    let separate = texture::sprite_texture(texture.clone()).unwrap();
    let layered  = texture::sprite_array(texture::TextureArray::from_texture(texture).unwrap()).unwrap();
    assert!(super::sprite::create_material(d2.clone(), layered.clone()).is_err());
    assert!(super::sprite_array::create_material(array.clone(), separate.clone()).is_err());
    assert!(super::sprite::create_material(d2, separate).is_ok());
    assert!(super::sprite_array::create_material(array, layered).is_ok());
}
