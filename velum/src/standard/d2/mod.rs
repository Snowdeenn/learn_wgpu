// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Optional 2D shaders and specialized GPU payloads on the public backend.
//!
//! Enable Cargo feature `standard` to use this module. Each rendering module
//! exposes a static shader, its matching payload and `create_pipeline`.
//! Upload and submit through [`crate::backend::instances`] and
//! [`crate::backend::sprite`]; this layer has no separate preparation path.
//! Bindings are fixed by [`Slots`]; custom shaders remain free to choose theirs.
use crate::backend::{
    BindingSchema, InstanceBinding,
    PipelineDescriptor, RenderError,
    RenderResult, bindings,
};
use crate::backend::{
    context::Context,
};
use crate::backend::pipeline;
use crate::geometry::VertexFormat;

mod cameras;
pub mod mesh;
pub mod sprite;
pub mod sprite_array;

pub use cameras::Cameras;
pub use mesh::MeshInstance;
pub use sprite::SpriteInstance;
pub use sprite_array::SpriteArrayInstance;

/// Fixed locations declared by the bundled WGSL. Custom layouts use backend APIs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Slots;
impl Slots
{
    pub const INSTANCES: (u32, u32) = (0, 0);
    pub const CAMERA:    (u32, u32) = (1, 0);
    pub const TEXTURE:   (u32, u32) = (2, 0);
    pub const SAMPLER:   (u32, u32) = (2, 1);
    pub const VERTICES:  u32        = 0;
    pub fn instance_binding(self) -> InstanceBinding
    {
        InstanceBinding::Storage
        {
            group:   Self::INSTANCES.0,
            binding: Self::INSTANCES.1
        }
    }
}
fn create_pipeline(
    context: &Context,
    format: wgpu::TextureFormat,
    source: &str,
    stride: u64,
    texture_dimension: Option<wgpu::TextureViewDimension>,
    blend: Option<wgpu::BlendState>,
    depth: Option<wgpu::DepthStencilState>,
) -> RenderResult<pipeline::RenderPipeline>
{
    let shader = crate::backend::shader::from_wgsl(context, Some("Velum standard material"), source)
        .map_err(|error| RenderError::new("standard material", error.to_string()))?;
    let mut groups = vec![
        crate::backend::GroupSchema {
            index: Slots::INSTANCES.0,
            entries: vec![bindings::buffer_entry(Slots::INSTANCES.1,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true }, stride, false)],
        },
        crate::backend::GroupSchema {
            index: Slots::CAMERA.0,
            entries: vec![bindings::buffer_entry(Slots::CAMERA.1,
                wgpu::ShaderStages::VERTEX, wgpu::BufferBindingType::Uniform, 64, false)],
        },
    ];
    if let Some(dimension) = texture_dimension
    {
        groups.push(bindings::sampled_texture_group(Slots::TEXTURE.0, dimension));
    }
    let mut template =
        PipelineDescriptor::fullscreen("Velum standard material", shader, format);
    template.schema = BindingSchema
    {
        groups
    }
        .into();
    template.vertex_layouts                     = vec![Some(crate::geometry::Vertex::layout().into())];
    template.targets[0].as_mut().unwrap().blend = blend;
    template.depth_stencil                      = depth;
    crate::backend::pipeline::create_render(context, template)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod ownership_tests;
