// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Descriptions de géométrie GPU.
//!
//! Une géométrie décrit les vertices, indices ou plages générées à dessiner.
//! Le layout des buffers doit correspondre au pipeline ; les primitives CPU
//! sont disponibles dans [`crate::geometry`].

use super::{
    RenderError, RenderResult,
};
use crate::{backend::{
    buffer::{self, BufferAllocator, BufferRegion},
    context::Context,
}, geometry::VertexFormat, profile_scope};
use std::ops::Range;

#[derive(Clone)]
pub struct VertexBuffer
{
    pub slot:   u32,
    pub region: BufferRegion,
}
#[derive(Clone)]
pub struct IndexBuffer
{
    pub region: BufferRegion,
    pub format: wgpu::IndexFormat,
}
#[derive(Clone)]
pub struct Geometry
{
    pub vertices:    Vec<VertexBuffer>,
    pub indices:     Option<IndexBuffer>,
    pub elements:    Range<u32>,
    pub base_vertex: i32,
}

impl Geometry
{
    pub fn generated(elements: Range<u32>) -> Self
    {
        Self
        {
            vertices: vec![],
            indices:  None,
            elements,
            base_vertex: 0,
        }
    }
    pub fn validate_for(&self, context: &Context) -> RenderResult<()>
    {
        let _scope = profile_scope!("geometry.validate");
        let device = &context.device;
        if self.elements.start > self.elements.end
        {
            return Err(RenderError::new("geometry", "reversed element range"));
        }
        let mut slots = std::collections::BTreeSet::new();
        for vertex in &self.vertices
        {
            vertex
                .region
                .validate_device(context, wgpu::BufferUsages::VERTEX)?;
            if vertex.slot >= device.limits().max_vertex_buffers
                || !slots.insert(vertex.slot)
                || vertex.region.bytes.start % 4 != 0
            {
                return Err(RenderError::new(
                        "geometry",
                        "duplicate, unaligned or out-of-bounds vertex slot",
                    ));
            }
        }
        if let Some(index) = &self.indices
        {
            index
                .region
                .validate_device(context, wgpu::BufferUsages::INDEX)?;
            let stride = match index.format
            {
                wgpu::IndexFormat::Uint16 => 2,
                wgpu::IndexFormat::Uint32 => 4,
            };
            if index.region.bytes.start % stride != 0
                || self.elements.end as u64 * stride > index.region.len()
            {
                return Err(RenderError::new(
                        "geometry",
                        "index range exceeds allocation or is unaligned",
                    ));
            }
        }
        else if self.base_vertex != 0
        {
            return Err(RenderError::new(
                    "geometry",
                    "base vertex requires indexed drawing",
                ));
        }
        Ok(())
    }
}

pub fn from_regions(
    vertices: Vec<VertexBuffer>,
    indices: Option<IndexBuffer>,
    elements: Range<u32>,
    base_vertex: i32,
) -> Geometry
{
    Geometry
    {
        vertices,
        indices,
        elements,
        base_vertex
    }
}


/// Meshes use Velum's established vertex format, shared by sprites and tessellation.
pub fn from_mesh<V>(allocator: &BufferAllocator, mesh: &crate::geometry::Mesh<V>) -> RenderResult<Geometry>
where
    V: bytemuck::Pod + bytemuck::Zeroable + Send + Sync + VertexFormat
{
    let _scope = profile_scope!("geometry.from_mesh");
    if mesh.vertices().is_empty()
        || mesh.indices().is_empty()
        || mesh
            .indices()
            .iter()
            .any(|&i| i as usize >= mesh.vertices().len())
    {
        return Err(RenderError::new(
                "mesh",
                "empty mesh or invalid vertex index",
            ));
    }
    let vertices = buffer::vertex::<V>(allocator, mesh.vertices().len() as u64)
        .map_err(|e| RenderError::new("mesh vertices", e.to_string()))?;

    let indices = buffer::index::<u32>(allocator, mesh.indices().len() as u64)
        .map_err(|e| RenderError::new("mesh indices", e.to_string()))?;

    buffer::write(&vertices, 0, mesh.vertices());
    buffer::write(&indices, 0, mesh.indices());

    Ok(Geometry
        {
            vertices: vec![VertexBuffer {
            slot: 0,
            region: BufferRegion::from_buffer(&vertices)?,
        }],
            indices: Some(IndexBuffer
                {
                    region: BufferRegion::from_buffer(&indices)?,
                    format: wgpu::IndexFormat::Uint32,
                }),
            elements: 0..u32::try_from(mesh.indices().len())
                .map_err(|_| RenderError::new("mesh", "too many indices"))?,
            base_vertex: 0,
        })
}
