use super::wireframe::{MeshGeometry, MeshVariants};

use velum::{backend::{self, InstanceSource, PipelineDescriptor, RenderPipeline, buffer::BufferAllocator, context::Context, pipeline, shader, transform::{Transform3d, d3}}, geometry::{Mesh, Vertex3D, VertexFormat}};
use velum::backend::buffer::{self, Buffer, StorageRead};

pub const MAX_DIVISION: u8 = 4;

pub struct Sphere
{
    allocator: BufferAllocator,
    // Keep only the finest CPU mesh, and one GPU geometry per visited level.
    mesh:                 Mesh<Vertex3D>,
    levels:               Vec<MeshGeometry>,
    active:               u8,
    pub pipeline:         RenderPipeline,
    pub transform:        Transform3d,
    pub division:         u8,
    pub transform_buffer: Buffer<glam::Mat4, StorageRead>,
}

impl Sphere
{
    pub fn set_position(&mut self, position: glam::Vec3)
    {
        if self.transform.translation != position
        {
            self.transform.translation = position;
            buffer::write(&self.transform_buffer, 0, &[self.gpu_data()]);
        }
    }

    pub fn geometry(&self) -> &MeshGeometry
    {
        &self.levels[self.active as usize]
    }

    pub fn needs_update(&self) -> bool
    {
        self.division != self.active
    }

    pub fn update_geometry(&mut self, object: &mut MeshVariants) -> backend::RenderResult<()>
    {
        self.division = self.division.min(MAX_DIVISION);
        let level = self.division;
        if level == self.active
        {
            return Ok(());
        }

        while self.levels.len() <= level as usize
        {
            let mesh     = subdivide_mesh(&self.mesh, 1.0);
            let geometry = MeshGeometry::new(&self.allocator, &mesh)?;
            self.levels.push(geometry);
            self.mesh = mesh;
        }

        self.active     = level;
        object.set_geometry(self.geometry());
        Ok(())
    }
}

impl InstanceSource for Sphere
{
    type Gpu = glam::Mat4;

    fn gpu_data(&self) -> Self::Gpu
    {
        d3::to_mat4(&self.transform)
    }
    fn binding() -> backend::InstanceBinding
    {
        backend::InstanceBinding::Storage
        {
            group:   1,
            binding: 0
        }
    }
}
fn build_sphere_mesh() -> Mesh<Vertex3D>
{
    let mut mesh = Mesh::new();
    let t        = (1.0 + 5.0_f32.sqrt()) / 2.0;

    let i1 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(-1.0, t, 0.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.65, 0.02, 1.00, 1.0],
        });
    let i2 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(1.0, t, 0.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [1.00, 0.04, 0.15, 1.0],
        });
    let i3 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(-1.0, -t, 0.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.00, 0.85, 0.45, 1.0],
        });
    let i4 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(1.0, -t, 0.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [1.00, 0.35, 0.01, 1.0],
        });
    let i5 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(0.0, -1.0, t).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.00, 0.65, 1.00, 1.0],
        });
    let i6 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(0.0, 1.0, t).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [1.00, 0.03, 0.55, 1.0],
        });
    let i7 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(0.0, -1.0, -t).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.55, 1.00, 0.02, 1.0],
        });
    let i8 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(0.0, 1.0, -t).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.20, 0.05, 0.95, 1.0],
        });
    let i9 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(t, 0.0, -1.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.00, 0.95, 0.95, 1.0],
        });
    let i10 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(t, 0.0, 1.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [1.00, 0.85, 0.01, 1.0],
        });
    let i11 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(-t, 0.0, -1.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.95, 0.10, 0.02, 1.0],
        });
    let i12 = mesh.push_vertex(Vertex3D
        {
            pos:    glam::Vec3::new(-t, 0.0, 1.0).normalize().to_array(),
            normal: [0.0; 3],
            uv:     [0.0; 2],
            color:  [0.03, 0.12, 1.00, 1.0],
        });

    // Faces de l'icosaedre en ordre antihoraire vu de l'exterieur.
    mesh.push_triangle(i1, i12, i6);
    mesh.push_triangle(i1, i6, i2);
    mesh.push_triangle(i1, i2, i8);
    mesh.push_triangle(i1, i8, i11);
    mesh.push_triangle(i1, i11, i12);

    mesh.push_triangle(i2, i6, i10);
    mesh.push_triangle(i6, i12, i5);
    mesh.push_triangle(i12, i11, i3);
    mesh.push_triangle(i11, i8, i7);
    mesh.push_triangle(i8, i2, i9);

    mesh.push_triangle(i4, i10, i5);
    mesh.push_triangle(i4, i5, i3);
    mesh.push_triangle(i4, i3, i7);
    mesh.push_triangle(i4, i7, i9);
    mesh.push_triangle(i4, i9, i10);

    mesh.push_triangle(i5, i10, i6);
    mesh.push_triangle(i3, i5, i12);
    mesh.push_triangle(i7, i3, i11);
    mesh.push_triangle(i9, i7, i8);
    mesh.push_triangle(i10, i9, i2);

    mesh
}
pub fn build_sphere_pipeline(context: &Context, format: wgpu::TextureFormat) -> RenderPipeline
{
    let shader = shader::from_file(context, Some("Sphere Shader"), "assets/shaders/sphere.wgsl").unwrap();

    let mut desc   = PipelineDescriptor::new(shader, format);
    desc.vertex_layouts                     = vec![Some(Vertex3D::layout().into())];
    desc.depth_stencil                      = Some(backend::depth::opaque_state());
    desc.targets[0].as_mut().unwrap().blend = Some(wgpu::BlendState::ALPHA_BLENDING);

    let pipeline = pipeline::create_render(context, desc).unwrap();
    pipeline
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Edge
{
    v0: u32,
    v1: u32,
}

impl Edge
{
    pub fn new(v0: u32, v1: u32) -> Self
    {
        Self
        {
            v0: v0.min(v1),
            v1: v0.max(v1),
        }
    }
}

fn midpoint_vertex(a: Vertex3D, b: Vertex3D, radius: f32,) -> Vertex3D
{
    let direction: [f32; 3] =
        std::array::from_fn(|i| a.pos[i] + b.pos[i]);

    let length = direction
        .iter()
        .map(|x| x * x)
        .sum::<f32>()
        .sqrt();

    let normal = direction.map(|x| x / length);

    Vertex3D
    {
        pos: normal.map(|x| x * radius),
        normal,
        uv: [0.0; 2],
        color: std::array::from_fn(|i|
            {
                (a.color[i] + b.color[i]) * 0.5
            }),
    }
}
fn subdivide_edge(
    a: u32,
    b: u32,
    mesh: &mut Mesh<Vertex3D>,
    divisions: &mut std::collections::HashMap<Edge, u32>,
    radius: f32,
) -> u32
{
    let edge = Edge::new(a, b);

    if let Some(&index) = divisions.get(&edge)
    {
        return index;
    }

    let v0 = mesh.vertices()[a as usize];
    let v1 = mesh.vertices()[b as usize];

    let vertex = midpoint_vertex(v0, v1, radius);

    let index = mesh.push_vertex(vertex);

    divisions.insert(edge, index);

    index
}
pub fn subdivide_mesh(input: &Mesh<Vertex3D>, radius: f32,) -> Mesh<Vertex3D>
{
    let mut output = Mesh::new();

    output.extend_vertices_from_slice(input.vertices());

    let mut divisions = std::collections::HashMap::new();

    for triangle in input.indices().chunks_exact(3)
    {
        let f0 = triangle[0];
        let f1 = triangle[1];
        let f2 = triangle[2];

        let f3 = subdivide_edge(
            f0, f1, &mut output, &mut divisions, radius,
        );

        let f4 = subdivide_edge(
            f1, f2, &mut output, &mut divisions, radius,
        );

        let f5 = subdivide_edge(
            f2, f0, &mut output, &mut divisions, radius,
        );

        output.push_triangle(f0, f3, f5);
        output.push_triangle(f3, f1, f4);
        output.push_triangle(f4, f2, f5);
        output.push_triangle(f3, f4, f5);
    }

    output
}
pub fn create_sphere(allocator: &BufferAllocator, format: wgpu::TextureFormat) -> backend::RenderResult<Sphere>
{
    let context          = allocator.context();
    let mesh             = build_sphere_mesh();
    let geo              = MeshGeometry::new(allocator, &mesh)?;
    let pipeline         = build_sphere_pipeline(context, format);
    let transform        = d3::IDENTITY;
    let transform_buffer = buffer::storage::<glam::Mat4>(allocator, 1).unwrap();

    buffer::write(&transform_buffer, 0, &[d3::to_mat4(&transform)]);

    Ok(Sphere
        {
            allocator: allocator.clone(),
            levels:    vec![geo],
            active:    0,
            mesh,
            pipeline,
            transform,
            division: 0,
            transform_buffer,
        })
}

#[test]
#[ignore = "Requires a GPU adapter"]
fn raster_modes_and_sphere_movement()
{
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    for features in [wgpu::Features::empty(), wgpu::Features::POLYGON_MODE_LINE]
    {
        if adapter.features().contains(features)
        {
            eprintln!("Testing {:?} with {features:?}", adapter.get_info().backend);
            let device = wgpu::DeviceDescriptor { required_features: features, ..Default::default() };
            let gpu = pollster::block_on(backend::context::create(&adapter, &device)).unwrap();
            check_raster_modes(&gpu);
        }
    }
}

#[cfg(test)]
fn check_raster_modes(gpu: &Context)
{
    use super::wireframe::RasterMode::{Fill, Wireframe, Overlay};
    use super::setup::{Scene3dData, setup_3d_scene};
    use backend::encoder::{CommandEncoder, submit};

    let mut velum = velum::Velum::new();
    let mut resources = velum::core::Resources::new();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    setup_3d_scene(gpu, &mut velum, &mut resources, format, [64, 64]).unwrap();
    let mut scene = resources.write_resource::<Scene3dData>();
    let entry = velum.scene_mut(scene.scene_id).unwrap();
    let target = backend::texture::create(gpu, &wgpu::TextureDescriptor
    {
        label: None,
        size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        sample_count: 1,
        mip_level_count: 1,
        view_formats: &[],
    });
    let staging = gpu.device().create_buffer(&wgpu::BufferDescriptor
    {
        label: None,
        size: 64 * 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut capture = |position, mode, level|
    {
        *entry.data.require_mut(scene.mode).unwrap() = mode;
        scene.sphere.set_position(position);
        scene.sphere.division = level;
        let object = entry.data.require_mut(scene.sphere_obj).unwrap();
        scene.sphere.update_geometry(object).unwrap();
        let mut encoder = CommandEncoder::new(gpu, None);
        entry.renderer.execute_into(&mut encoder, target.view(), &mut entry.data).unwrap();
        encoder.encoder_mut().copy_texture_to_buffer(
            target.as_raw().as_image_copy(),
            wgpu::TexelCopyBufferInfo
            {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout { bytes_per_row: Some(256), ..Default::default() },
            },
            target.as_raw().size(),
        );
        submit(encoder.finish());
        let (tx, rx) = std::sync::mpsc::channel();
        staging.map_async(wgpu::MapMode::Read, .., move |r| tx.send(r).unwrap());
        gpu.device().poll(wgpu::PollType::Wait
        {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        }).unwrap();
        rx.recv().unwrap().unwrap();
        let pixels = staging.get_mapped_range(..).unwrap().to_vec();
        staging.unmap();
        pixels
    };
    let origin = glam::Vec3::ZERO;
    let original = capture(origin, Fill, 0);
    let lines = capture(origin, Wireframe, 0);
    let overlay = capture(origin, Overlay, 0);
    assert!(lines != original && overlay != original && lines != overlay);
    assert!(lines != capture(origin, Wireframe, 2));
    assert!(overlay != capture(origin, Overlay, 2));
    for axis in [glam::Vec3::X, glam::Vec3::Y, glam::Vec3::Z]
    {
        assert!(capture(axis, Fill, 0) != original);
    }
    assert!(capture(origin, Fill, 0) == original);
}
