// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::{MeshGeometry, MeshVariants};
use crate::backend::{
    self, BindingResource, PipelineDescriptor, RenderError, RenderObject, RenderResult,
    buffer::{Buffer, StorageRead, Uniform}, context::Context, pipeline::ShaderEntry,
};
use crate::geometry::{Vertex3D, VertexFormat};
use crate::backend::{InstanceBinding, InstanceSource, transform::{Transform3d, d3}};
use crate::backend::pipeline::RenderPipeline;

#[derive(Debug, Clone, Copy)]
pub struct MeshInstance
{
    pub transform: Transform3d,
    pub color:     [f32; 4]
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshGpu
{
    pub model: glam::Mat4,
    pub normal: [[f32; 4]; 3],
    pub color: [f32; 4],
}

impl InstanceSource for MeshInstance
{
    type Gpu = MeshGpu;

    fn gpu_data(&self) -> Self::Gpu
    {
        let model = d3::to_mat4(&self.transform);

        let normal = glam::Mat3::from_mat4(model)
            .inverse()
            .transpose();
        MeshGpu
        {
            model: d3::to_mat4(&self.transform),
            normal: [
              normal.x_axis.extend(0.0).to_array(),
              normal.y_axis.extend(0.0).to_array(),
              normal.z_axis.extend(0.0).to_array(),
            ],
            color: self.color,
        }
    }
    fn binding() -> InstanceBinding
    {
        InstanceBinding::Storage
        {
            group:   1,
            binding: 0
        }
    }
}

pub struct Mesh3dPipelines
{
    pub fill:      RenderPipeline,
    pub wireframe: RenderPipeline,
    pub overlay:   RenderPipeline,
}

pub const SHADER: &str = include_str!("mesh.wgsl");

impl Mesh3dPipelines
{
    /// Create once per target configuration and share across indexed triangle meshes.

    /// Overlay depth bias assumes conventional depth (near = 0, far = 1).

    pub fn new(
        context: &Context,
        format: wgpu::TextureFormat,
        blend: Option<wgpu::BlendState>,
        depth: Option<wgpu::DepthStencilState>,
    ) -> RenderResult<Self>
    {
        let shader = backend::shader::from_wgsl(context, Some("Mesh 3D"), SHADER)
            .map_err(|e| RenderError::new("mesh shader", e.to_string()))?;
        let edges = backend::shader::from_wgsl(context, Some("Mesh edges"), include_str!("wireframe.wgsl"))
            .map_err(|e| RenderError::new("mesh edges", e.to_string()))?;
        let mut desc = PipelineDescriptor::new(shader, format);
        desc.label                              = "Mesh 3D".into();
        desc.vertex_layouts                     = vec![Some(Vertex3D::layout().into())];
        desc.depth_stencil                      = depth;
        desc.targets[0].as_mut().unwrap().blend = blend;
        let fill = backend::pipeline::create_render(context, desc.clone())?;

        if context.device().features().contains(wgpu::Features::POLYGON_MODE_LINE)
        {
            desc.primitive.polygon_mode = wgpu::PolygonMode::Line;
        }
        else
        {
            desc.primitive.topology = wgpu::PrimitiveTopology::LineList;
        }
        desc.label    = "Mesh wireframe".into();
        desc.fragment = Some(ShaderEntry::new(edges.clone(), "wire"));
        let wireframe = backend::pipeline::create_render(context, desc.clone())?;

        let entry = if let Some(depth) = &mut desc.depth_stencil
        {
            depth.depth_write_enabled = Some(false);
            depth.depth_compare       = Some(wgpu::CompareFunction::LessEqual);
            "overlay"
        }
        else
        {
            "overlay_no_depth"
        };
        desc.label    = "Mesh overlay".into();
        desc.fragment = Some(ShaderEntry::new(edges, entry));
        let overlay = backend::pipeline::create_render(context, desc)?;
        Ok(Self
            {
                fill,
                wireframe,
                overlay
            })
    }

    /// Bind the first count instances. Updates to the buffers apply to all three modes.

    pub fn bind(
        &self,
        mesh: &MeshGeometry,
        camera: &Buffer<glam::Mat4, Uniform>,
        instances: &Buffer<MeshGpu, StorageRead>,
        count: u32,
    ) -> RenderResult<MeshVariants>
    {
        self.bind_with_fill_bindings(mesh, camera, instances, count, &[])
    }

    /// Additional groups (2 and above) are only bound for the fill fragment shader.

    pub fn bind_with_fill_bindings(
        &self,
        mesh: &MeshGeometry,
        camera: &Buffer<glam::Mat4, Uniform>,
        instances: &Buffer<MeshGpu, StorageRead>,
        count: u32,
        extra: &[backend::BindingSet],
    ) -> RenderResult<MeshVariants>
    {
        let context = self.fill.context();
        let region  = instances.region()?;
        if count == 0
            || u64::from(count) * size_of::<MeshGpu>() as u64 > region.len()
        {
            return Err(RenderError::new("mesh instances", "invalid instance count"));
        }
        let camera = camera.region()?;
        let view = crate::try_binding_set! {
            context: context, group: 0, entries: [0 => BindingResource::buffer(camera)]
        }?;
        let models = crate::try_binding_set! {
            context: context, group: 1, entries: [0 => BindingResource::buffer(region)]
        }?;
        let make = |
            pipeline: &RenderPipeline,
            geometry,
            additional: &[backend::BindingSet]
        | -> RenderResult<RenderObject>
        {
            let mut bindings = Vec::with_capacity(2 + additional.len());
            bindings.extend([view.clone(), models.clone()]);
            bindings.extend_from_slice(additional);
            let material   = backend::material::create(pipeline.clone(), bindings)?;
            let mut object = RenderObject::new(geometry, material);
            object.instances = 0..count;
            Ok(object)
        };
        Ok(MeshVariants
            {
                fill:    make(&self.fill, mesh.fill.clone(), extra)?,
                wire:    make(&self.wireframe, mesh.lines.clone(), &[])?,
                overlay: make(&self.overlay, mesh.lines.clone(), &[])?,
            })
    }
}

#[test]
fn instanced_quad_without_depth()
{
    use crate::backend::{buffer, context};
    use crate::geometry::Mesh;
    use bytemuck::Zeroable;

    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu             = context::from_raw(device, queue);
    let allocator       = buffer::BufferAllocator::new(&gpu);
    let mut quad        = Mesh::<Vertex3D>::new();
    for _ in 0..4
    {
        quad.push_vertex(Vertex3D::zeroed());
    }
    quad.push_triangle(0, 1, 2);
    quad.push_triangle(0, 2, 3);
    let mesh = MeshGeometry::new(&allocator, &quad).unwrap();
    assert_eq!(mesh.lines.elements, 0..10);
    let pipelines = Mesh3dPipelines::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, None, None).unwrap();
    let camera    = buffer::uniform(&allocator, 1).unwrap();
    let instances = buffer::storage(&allocator, 2).unwrap();
    let objects   = pipelines.bind(&mesh, &camera, &instances, 2).unwrap();
    for object in [&objects.fill, &objects.wire, &objects.overlay]
    {
        assert_eq!(object.instances, 0..2);
        assert!(object.material.pipeline().description().depth_stencil.is_none());
    }
    assert!(pipelines.bind(&mesh, &camera, &instances, 3).is_err());
}
