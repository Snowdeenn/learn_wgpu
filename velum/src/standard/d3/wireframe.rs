// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use std::{collections::HashSet, sync::Arc};
use crate::backend::{
    self, Geometry, IndexBuffer, RenderError, RenderObject, RenderResult,
    buffer::{self, BufferAllocator},
};
use crate::geometry::{Mesh, Vertex3D};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum RasterMode
{
    #[default]
    Fill,
    Wireframe,
    Overlay,
}

pub struct MeshGeometry
{
    pub fill:  Arc<Geometry>,
    pub lines: Arc<Geometry>,
}

impl MeshGeometry
{
    pub fn new(allocator: &BufferAllocator, mesh: &Mesh<Vertex3D>) -> RenderResult<Self>
    {
        if !mesh.indices().len().is_multiple_of(3)
        {
            return Err(RenderError::new("mesh", "expected complete indexed triangles"));
        }
        let fill = Arc::new(backend::geometry::from_mesh(allocator, mesh)?);
        let lines = if allocator.context().device().features().contains(wgpu::Features::POLYGON_MODE_LINE)
        {
            fill.clone()
        }
        else
        {
            // Portable LineList fallback: share the vertex buffer and upload edges once.
            let mut seen  = HashSet::new();
            let mut edges = Vec::new();
            for &[a, b, c] in mesh.indices().as_chunks::<3>().0
            {
                for (u, v) in [(a, b), (b, c), (c, a)]
                {
                    if seen.insert((u.min(v),u.max(v)))
                    {
                        edges.extend([u, v]);
                    }
                }
            }
            let indices = buffer::index::<u32>(allocator, edges.len() as u64)
                .map_err(|e| RenderError::new("wireframe indices", e.to_string()))?;
            buffer::write(&indices, 0, &edges);
            Arc::new(Geometry
                {
                    vertices: fill.vertices.clone(),
                    indices: Some(IndexBuffer
                        {
                            region: indices.region()?,
                            format: wgpu::IndexFormat::Uint32
                        }),
                    elements:    0..edges.len() as u32,
                    base_vertex: 0,
                })
        };
        Ok(Self
            {
                fill,
                lines
            })
    }
}

/// Each material retains its pipeline and shares the original mesh bindings.
#[derive(Clone)]
pub struct MeshVariants
{
    pub fill:    RenderObject,
    pub wire:    RenderObject,
    pub overlay: RenderObject,
}

impl MeshVariants
{
    pub fn set_geometry(&mut self, mesh: &MeshGeometry)
    {
        self.fill.geometry    = mesh.fill.clone();
        self.wire.geometry    = mesh.lines.clone();
        self.overlay.geometry = mesh.lines.clone();
    }
}
