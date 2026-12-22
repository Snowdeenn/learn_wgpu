// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! 2D textures and atlases: tint, transform, depth and UV rectangle.
use crate::backend::{GpuInstance, InstanceBinding, InstanceSource, instances::Instance};

/// Static WGSL paired with this module's GPU payload.
pub const SHADER: &str = include_str!("sprite.wgsl");

/// GPU payload for the associated standard shader; CPU representations remain free.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpriteInstance {
    pub color: [f32; 4],
    pub offset: [f32; 2],
    pub scale: [f32; 2],
    pub rotation: f32,
    pub depth: f32,
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub _padding: [u32; 2],
}
impl Instance for SpriteInstance
{
}
impl GpuInstance for SpriteInstance
{
    fn binding() -> InstanceBinding
    {
        super::Slots.instance_binding()
    }
}
impl InstanceSource for SpriteInstance
{
    type Gpu = Self;
    fn gpu_data(&self) -> Self
    {
        *self
    }
    fn binding() -> InstanceBinding
    {
        <Self as GpuInstance>::binding()
    }
}

impl crate::backend::instances::ResolvedInstanceSource<crate::backend::sprite::ResolvedSprite> for SpriteInstance
{
    type Gpu = Self;
    fn gpu_data(&self, resolved: &crate::backend::sprite::ResolvedSprite) -> Self
    {
        let mut value = *self;
        value.uv_min = resolved.uv_min;
        value.uv_max = resolved.uv_max;
        value
    }
    fn binding() -> InstanceBinding
    {
        <Self as GpuInstance>::binding()
    }
}

use crate::backend::{BindingResource, Material, RenderError, RenderResult, pipeline};
use super::Slots;
/// Retain a sprite asset using the pipeline's context and fixed texture bindings.
/// Supports 2D/atlas and array assets when the pipeline declares the matching view.
pub fn create_material(
    template: pipeline::RenderPipeline,
    texture: crate::backend::texture::TextureAsset,
) -> RenderResult<Material>
{
    let context = template.context();
    if !context.same_device(texture.context())
    {
        return Err(RenderError::new("sprite material", "texture belongs to a different device"));
    }
    // TextureAsset fixes its view dimension, including single-layer D2Array views.
    let dimension = match texture.resource()
    {
        crate::backend::texture::TextureResource::Array(_) => wgpu::TextureViewDimension::D2Array,
        _ => wgpu::TextureViewDimension::D2,
    };
    let entry = template
        .schema()
        .groups
        .iter()
        .find(|group| group.index == Slots::TEXTURE.0)
        .and_then(|group| group.entries.iter().find(|entry| entry.binding == Slots::TEXTURE.1));
    if !matches!(entry.map(|entry| entry.ty),
        Some(wgpu::BindingType::Texture { view_dimension, .. }) if view_dimension == dimension)
    {
        return Err(RenderError::new("sprite material", "texture view dimension differs from pipeline schema"));
    }
    let set = crate::backend::bindings::create(context, Slots::TEXTURE.0, vec![
        (Slots::TEXTURE.1, BindingResource::Texture(texture.data().view.clone())),
        (Slots::SAMPLER.1, BindingResource::Sampler(texture.data().sampler.clone())),
    ])?;
    crate::backend::material::create(template, vec![set])
}


/// Build the pipeline matching this module's payload and geometry vertex layout.
pub fn create_pipeline(
    context: &crate::backend::context::Context,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    depth: Option<wgpu::DepthStencilState>,
) -> crate::backend::RenderResult<crate::backend::pipeline::RenderPipeline>
{
    super::create_pipeline(context, format, SHADER,
        std::mem::size_of::<SpriteInstance>() as u64, Some(wgpu::TextureViewDimension::D2), blend, depth)
}
