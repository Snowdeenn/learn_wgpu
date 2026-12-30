// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Custom sprite payloads exercise the generic backend with no optional feature.
use std::{cell::Cell, sync::Arc};
use velum::backend::{self as backend, instances, sprite, texture};

struct CustomSprite
{
    sprite:      sprite::Sprite,
    token:       u32,
    projections: Cell<usize>
}
impl instances::ResolvedInstanceSource<sprite::ResolvedSprite> for CustomSprite
{
    type Gpu = [u32; 4];
    fn binding() -> backend::InstanceBinding
    {
        backend::InstanceBinding::Storage
        {
            group:   3,
            binding: 7
        }
    }
    fn gpu_data(&self, resolved: &sprite::ResolvedSprite) -> Self::Gpu
    {
        self.projections.set(self.projections.get() + 1);
        [self.token, resolved.layer, resolved.uv_min[0].to_bits(), resolved.uv_max[0].to_bits()]
    }
}
impl sprite::SpriteInstance for CustomSprite
{
    fn sprite(&self) -> &sprite::Sprite
    {
        &self.sprite
    }
    fn sprite_mut(&mut self) -> &mut sprite::Sprite
    {
        &mut self.sprite
    }
}
fn test_texture(gpu: &backend::context::Context, layers: u32) -> texture::Texture
{
    let raw = gpu
        .device()
        .create_texture(&wgpu::TextureDescriptor
        {
            label: None,
            size: wgpu::Extent3d
            {
                width:                 1,
                height:                1,
                depth_or_array_layers: layers
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage:           wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats:    &[],
        });
    texture::Texture::from_raw(gpu, raw)
}

#[test]
fn animation_only_advances_the_selected_slice()
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu = backend::context::from_raw(device, queue);
    let array = texture::TextureArray::from_texture(test_texture(&gpu, 4)).unwrap();
    let texture = texture::sprite_array(array).unwrap();
    let mut sprites: [CustomSprite; 3] = std::array::from_fn(|_| CustomSprite
    {
        sprite: sprite::Sprite::Animated
        {
            texture: texture.clone(),
            layers: 0..4,
            current_layer: 0,
            elapsed: 0.0,
            indices: 0..3,
        },
        token: 0,
        projections: Cell::new(0),
    });

    sprite::run_animated(&mut sprites[1..2], 0.5);
    let layers = sprites.map(|item| sprite::resolve_sprite(&item.sprite).unwrap().layer);
    assert_eq!(layers, [0, 2, 0]);
}

#[test]
fn custom_sprites_resolve_prepare_chunk_and_submit_without_standard()
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = backend::context::from_raw(device, queue);
    let allocator       = backend::buffer::BufferAllocator::new(&gpu);
    let texture = texture::sprite_texture(test_texture(&gpu, 1)).unwrap();
    let items: Vec<_> = (0..5)
        .map(|token| CustomSprite
        {
            sprite: sprite::Sprite::Separate
            {
                texture: texture.clone(),
                indices: 0..3
            },
            token,
            projections: Cell::new(0),
        })
        .collect();
    let shader = backend::shader::from_wgsl(&gpu, None, r#"
        @group(3) @binding(7) var<storage, read> tokens: array<vec4u>;
        @vertex fn vs_main(@builtin(instance_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(tokens[i].x),0.,0.,1.); }
        @fragment fn fs_main() -> @location(0) vec4f { return vec4f(1.); }
    "#)
        .unwrap();
    let pipeline = backend::pipeline::create_render(&gpu,
        backend::PipelineDescriptor::fullscreen("custom sprite tokens", shader, wgpu::TextureFormat::Rgba8Unorm))
        .unwrap();
    let material = backend::material::create(pipeline, vec![]).unwrap();
    let object = backend::RenderObject::new(Arc::new(backend::Geometry::generated(0..3)), material);
    let mut uploader = instances::InstanceUploader::<_, velum::memory::Elements<velum::validation::Const<2>>>::new(&allocator);
    let prepared = sprite::prepare_sprites(&mut uploader, &items, |_| Ok(object.clone())).unwrap();
    assert!(items.iter().all(|item| item.projections.get() == 1));
    let mut phase = backend::RenderPhase::new(backend::PhaseId::OPAQUE, backend::SortPolicy::PreserveOrder);
    instances::submit_prepared(prepared, &mut phase);
    assert_eq!(phase.objects().len(), 5);
    assert_eq!(phase.objects().iter().map(|object| object.instance_stream.as_ref().unwrap().count()).collect::<Vec<_>>(), [2,2,2,2,1]);
    for object in phase.objects()
    {
        assert_eq!(object.instance_stream.as_ref().unwrap().binding(), &backend::InstanceBinding::Storage { group: 3, binding: 7 });
    }
    phase.clear();
    // Resolution failure after a complete chunk must leave the phase unchanged.
    let mut invalid = items;
    invalid[3].sprite = sprite::Sprite::Array
    {
        texture,
        layer:   0,
        indices: 0..3
    };
    assert!(sprite::submit_sprites(&mut uploader, &invalid, &mut phase, |_| Ok(object.clone())).is_err());
    assert!(phase.objects().is_empty());
    // The fallible iterator path projects incrementally using the same uploader.
    let visited = Cell::new(0);
    let prepared = instances::try_prepare_batch_iter(&mut uploader, invalid[..3]
        .iter()
        .map(|item|
            {
                visited.set(visited.get()+1);
                instances::resolve(item, |source| sprite::resolve_sprite(&source.sprite))
            }), object)
        .unwrap();
    assert_eq!(visited.get(), 3);
    instances::submit_prepared(prepared, &mut phase);
    assert_eq!(phase.objects().len(), 2);
}
