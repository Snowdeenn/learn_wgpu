// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::Texture;
use crate::{backend::context::Context, core};
use std::sync::Arc;
/// Shared ownership of a sprite texture, sampler and atlas metadata. No registry lookup.
#[derive(Debug, Clone)]
pub struct TextureAsset
{
    inner: Arc<AssetInner>
}
#[derive(Debug)]
struct AssetInner
{
    context:  Context,
    resource: TextureResource,
    key:      u64
}
impl TextureAsset
{
    pub fn context(&self) -> &Context
    {
        &self.inner.context
    }
    pub fn resource(&self) -> &TextureResource
    {
        &self.inner.resource
    }
    pub fn texture(&self) -> &Texture
    {
        &self.data().texture
    }
    pub fn data(&self) -> &Resource
    {
        match self.resource()
        {
            TextureResource::Separate(r) | TextureResource::Array(r) | TextureResource::Atlas { resource: r, .. } => r
        }
    }
}
impl PartialEq for TextureAsset
{
    fn eq(&self, other: &Self) -> bool
    {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}
impl Eq for TextureAsset
{
}
impl std::hash::Hash for TextureAsset
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H)
    {
        self.inner.key.hash(state)
    }
}
impl PartialOrd for TextureAsset
{
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering>
    {
        Some(self.cmp(other))
    }
}
impl Ord for TextureAsset
{
    fn cmp(&self, other: &Self) -> std::cmp::Ordering
    {
        self.inner.key.cmp(&other.inner.key)
    }
}

#[derive(Debug)]
pub enum TextureResource
{
    Separate(Resource),
    Array(Resource),
    Atlas
    {
        resource: Resource,
        atlas:    super::TextureAtlas
    },
}
#[derive(Debug)]
pub struct Resource
{
    pub texture: Texture,
    pub view:    super::TextureView,
    pub sampler: wgpu::Sampler,
}

#[cfg(test)]
pub(crate) fn test_asset() -> TextureAsset
{
    static CONTEXT: std::sync::OnceLock<Context> = std::sync::OnceLock::new();
    let context = CONTEXT.get_or_init(||
        {
            let (device, queue) = wgpu::Device::noop(&Default::default());
            crate::backend::context::from_raw(device, queue)
        });
    let texture = super::create(context, &wgpu::TextureDescriptor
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
    sprite_texture(texture).unwrap()
}

fn make_resource(texture: Texture, array: bool, filter: wgpu::FilterMode) -> crate::backend::RenderResult<Resource>
{
    use crate::backend::RenderError;
    let raw = texture.as_raw();
    if raw.dimension()        != wgpu::TextureDimension::D2
        || raw.sample_count() != 1
        || !raw.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
    {
        return Err(RenderError::new("sprite texture", "requires a sampleable, single-sample D2 texture"));
    }
    let dimension = if array
    {
        wgpu::TextureViewDimension::D2Array
    }
    else
    {
        wgpu::TextureViewDimension::D2
    };
    let view = super::view(&texture, &wgpu::TextureViewDescriptor
        {
            dimension: Some(dimension),
            ..Default::default()
        });
    let gpu = texture.context();
    let sampler = gpu
        .device()
        .create_sampler(&wgpu::SamplerDescriptor
        {
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: if filter == wgpu::FilterMode::Linear
            {
                wgpu::MipmapFilterMode::Linear
            }
            else
            {
                wgpu::MipmapFilterMode::Nearest
            },
            ..crate::backend::sampler::SamplerBuilder::DEFAULT_DESCRIPTOR
        });
    Ok(Resource
        {
            texture,
            view,
            sampler
        })
}
fn own(resource: TextureResource) -> TextureAsset
{
    let context = match &resource
    {
        TextureResource::Separate(r) 
            | TextureResource::Array(r) 
            | TextureResource::Atlas { resource: r, .. } => r
                .texture
                .context()
                .clone()
    };
    TextureAsset
    {
        inner: Arc::new(AssetInner
            {
                context,
                resource,
                key: core::next_id()
            })
    }
}
pub fn sprite_texture(texture: Texture) -> crate::backend::RenderResult<TextureAsset>
{
    if texture.as_raw().depth_or_array_layers() != 1
    {
        return Err(crate::backend::RenderError::new("sprite texture", "expected one layer"));
    }
    Ok(own(TextureResource::Separate(make_resource(texture, false, wgpu::FilterMode::Linear)?)))
}
pub fn sprite_array(array: super::TextureArray) -> crate::backend::RenderResult<TextureAsset>
{
    Ok(own(TextureResource::Array(make_resource(array.texture().clone(), true, wgpu::FilterMode::Nearest)?)))
}
pub fn sprite_atlas(atlas: super::TextureAtlas) -> crate::backend::RenderResult<TextureAsset>
{
    Ok(own(TextureResource::Atlas
            {
                resource: make_resource(atlas.texture().clone(), false, wgpu::FilterMode::Nearest)?,
                atlas
            }))
}
