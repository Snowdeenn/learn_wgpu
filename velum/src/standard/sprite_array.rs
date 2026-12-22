// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Array textures and animations: tint, transform, depth and layer.
use crate::backend::{GpuInstance, InstanceBinding, InstanceSource, instances::Instance};

/// Static WGSL paired with this module's GPU payload.
pub const SHADER: &str = include_str!("sprite_array.wgsl");

/// GPU payload for the associated standard shader; CPU representations remain free.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpriteArrayInstance {
    pub color: [f32; 4],
    pub offset: [f32; 2],
    pub scale: [f32; 2],
    pub layer: u32,
    pub rotation: f32,
    pub depth: f32,
    pub _padding: u32,
}
impl Instance for SpriteArrayInstance
{
}
impl GpuInstance for SpriteArrayInstance
{
    fn binding() -> InstanceBinding
    {
        super::Slots.instance_binding()
    }
}
impl InstanceSource for SpriteArrayInstance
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

impl crate::backend::instances::ResolvedInstanceSource<crate::backend::sprite::ResolvedSprite> for SpriteArrayInstance
{
    type Gpu = Self;
    fn gpu_data(&self, resolved: &crate::backend::sprite::ResolvedSprite) -> Self
    {
        let mut value = *self;
        value.layer = resolved.layer;
        value
    }
    fn binding() -> InstanceBinding
    {
        <Self as GpuInstance>::binding()
    }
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
        std::mem::size_of::<SpriteArrayInstance>() as u64, Some(wgpu::TextureViewDimension::D2Array), blend, depth)
}

/// The backend validates the array view against this pipeline's texture schema.
pub use super::sprite::create_material;
