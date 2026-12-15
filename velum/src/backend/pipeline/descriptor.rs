// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use crate::backend::{BindingSchema, context::ContextId, shader::Shader};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VertexLayout
{
    pub stride:     u64,
    pub step_mode:  wgpu::VertexStepMode,
    pub attributes: Vec<wgpu::VertexAttribute>,
}
impl From<wgpu::VertexBufferLayout<'_>> for VertexLayout
{
    fn from(layout: wgpu::VertexBufferLayout<'_>) -> Self
    {
        Self
        {
            stride:     layout.array_stride,
            step_mode:  layout.step_mode,
            attributes: layout.attributes.to_vec(),
        }
    }
}
#[derive(Clone, Debug)]
pub struct ShaderEntry
{
    pub shader:      Shader,
    pub entry_point: String,
    pub constants:   Vec<(String, f64)>,
}

impl ShaderEntry
{
    pub fn new(shader: Shader, entry: impl Into<String>) -> Self
    {
        Self
        {
            shader,
            entry_point: entry.into(),
            constants:   vec![],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum SchemaMode
{
    #[default]
    Auto,
    Manual(BindingSchema),
}

impl From<BindingSchema> for SchemaMode
{
    fn from(schema: BindingSchema) -> Self
    {
        Self::Manual(schema)
    }
}

#[derive(Clone, Debug)]
pub struct PipelineDescriptor
{
    pub label:          String,
    pub vertex:         ShaderEntry,
    pub fragment:       Option<ShaderEntry>,
    pub schema:         SchemaMode,
    pub vertex_layouts: Vec<Option<VertexLayout>>,
    pub primitive:      wgpu::PrimitiveState,
    pub depth_stencil:  Option<wgpu::DepthStencilState>,
    pub targets:        Vec<Option<wgpu::ColorTargetState>>,
    pub multisample:    wgpu::MultisampleState,
}
impl PipelineDescriptor
{
    pub fn new(shader: Shader, format: wgpu::TextureFormat,) -> Self
    {
        Self::fullscreen("Velum pipeline", shader, format)
    }

    pub fn fullscreen(label: impl Into<String>, shader: Shader, format: wgpu::TextureFormat,) -> Self
    {
        Self
        {
            label:          label.into(),
            vertex:         ShaderEntry::new(shader.clone(), "vs_main"),
            fragment:       Some(ShaderEntry::new(shader, "fs_main")),
            schema:         SchemaMode::Auto,
            vertex_layouts: vec![],
            primitive:      Default::default(),
            depth_stencil:  None,
            targets:        vec![Some(format.into())],
            multisample:    Default::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ComputePipelineDescriptor
{
    pub label:  String,
    pub shader: ShaderEntry,
    pub schema: SchemaMode,
}

impl ComputePipelineDescriptor
{
    pub fn new(shader: ShaderEntry) -> Self
    {
        Self
        {
            label:  "Velum compute pipeline".into(),
            shader,
            schema: SchemaMode::Auto,
        }
    }
}
