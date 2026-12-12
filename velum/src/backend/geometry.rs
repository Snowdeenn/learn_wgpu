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
    storage::{self, ResourceId},
};
use crate::{backend::{
    buffer::{self, BufferRegion},
    context::ContextId,
}, geometry::VertexFormat};
use crate::OwnedResource;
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
    pub context:     Option<ContextId>,
    pub vertices:    Vec<VertexBuffer>,
    pub indices:     Option<IndexBuffer>,
    pub elements:    Range<u32>,
    pub base_vertex: i32,
}
pub type GeometryId = ResourceId<Geometry>;
storage::stored!(Geometry);
pub use storage::{get, remove};

impl Geometry
{
    pub fn generated(context: Option<ContextId>, elements: Range<u32>) -> Self
    {
        Self
        {
            context,
            vertices: vec![],
            indices:  None,
            elements,
            base_vertex: 0,
        }
    }
    pub fn validate(&self) -> RenderResult<()>
    {
        let gpu    = super::gpu(self.context)?;
        let device = &gpu.device;
        if self.elements.start > self.elements.end
        {
            return Err(RenderError::new("geometry", "reversed element range"));
        }
        let mut slots = std::collections::BTreeSet::new();
        for vertex in &self.vertices
        {
            vertex
                .region
                .validate_device(&gpu, wgpu::BufferUsages::VERTEX)?;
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
                .validate_device(&gpu, wgpu::BufferUsages::INDEX)?;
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
pub fn try_register(geometry: Geometry) -> RenderResult<OwnedResource<GeometryId>>
{
    geometry.validate()?;
    Ok(storage::insert(geometry))
}
pub fn try_update(id: GeometryId, geometry: Geometry) -> RenderResult<()>
{
    geometry.validate()?;
    if !storage::replace(id, geometry)
    {
        return Err(RenderError::new("geometry", "missing resource"));
    }
    Ok(())
}

/// Meshes use Velum's established vertex format, shared by sprites and tessellation.
pub fn try_mesh<V>(
    context: Option<ContextId>,
    mesh: &crate::geometry::Mesh<V>
) -> RenderResult<OwnedResource<GeometryId>>
where
    V: bytemuck::Pod + bytemuck::Zeroable + Send + Sync + VertexFormat
{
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
    let allocator = buffer::BufferAllocator::new(super::gpu(context)?.as_ref());
    let vertices = buffer::allocate_in::<V, buffer::Vertex>(&allocator,
        mesh.vertices().len() as u64,
    )
        .map_err(|e| RenderError::new("mesh vertices", e.to_string()))?;
    let indices = buffer::allocate_in::<u32, buffer::Index>(&allocator, mesh.indices().len() as u64)
        .map_err(|e| RenderError::new("mesh indices", e.to_string()))?;
    buffer::write_buffer(&vertices, 0, mesh.vertices());
    buffer::write_buffer(&indices, 0, mesh.indices());
    try_register(Geometry
        {
            context,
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
