use std::sync::Arc;
use velum::backend::{
    self, Geometry, InstanceBinding, InstanceSource, Material, ObjectInstance, PhaseId,
    RenderObject, RenderPhase, SortPolicy, buffer, context, geometry, instances, material,
    pipeline, shader,
};

#[derive(Clone)]
struct Item {
    geometry: Arc<Geometry>,
    material: Material,
    color: [f32; 4],
}
impl instances::Instance for Item {}
impl InstanceSource for Item {
    type Gpu = [f32; 4];
    fn gpu_data(&self) -> Self::Gpu {
        self.color
    }
    fn binding() -> InstanceBinding {
        InstanceBinding::Storage {
            group: 0,
            binding: 0,
        }
    }
}
impl ObjectInstance for Item {
    fn geometry(&self) -> Arc<Geometry> {
        self.geometry.clone()
    }
    fn material(&self) -> Material {
        self.material.clone()
    }
}

#[test]
fn geometry_is_owned_and_submission_is_shared_and_transactional() {
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let gpu = context::from_raw(device, queue);
    let allocator = buffer::BufferAllocator::new(&gpu);
    let mesh = velum::geometry::create_triangle_vertices().0;
    let geometry = Arc::new(geometry::from_mesh(&allocator, &mesh).unwrap());
    let weak = Arc::downgrade(&geometry);
    let mut slice = geometry.as_ref().clone();
    slice.elements = 1..3;
    let slice = Arc::new(slice);
    let shader = shader::from_wgsl(
        &gpu,
        None,
        r#"
        @group(0) @binding(0) var<storage, read> colors: array<vec4f>;
        struct Out { @builtin(position) pos: vec4f, @location(0) color: vec4f }
        @vertex fn vs_main(@location(0) pos: vec2f, @builtin(instance_index) i: u32) -> Out {
            var out: Out; out.pos = vec4f(pos, 0.0, 1.0); out.color = colors[i]; return out;
        }
        @fragment fn fs_main(input: Out) -> @location(0) vec4f { return input.color; }
    "#,
    )
    .unwrap();
    use velum::geometry::VertexFormat;
    let mut description =
        pipeline::PipelineDescriptor::new(shader, wgpu::TextureFormat::Rgba8Unorm);
    description.vertex_layouts = vec![Some(velum::geometry::Vertex::layout().into())];
    let pipeline = pipeline::create_render(&gpu, description).unwrap();
    let material = material::create(pipeline, vec![]).unwrap();
    let items = vec![
        Item {
            geometry: geometry.clone(),
            material: material.clone(),
            color: [1., 0., 0., 1.],
        },
        Item {
            geometry: slice,
            material,
            color: [0., 1., 0., 1.],
        },
    ];
    let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    let mut instance_uploader = velum::backend::instances::InstanceUploader::<
        _, velum::memory::Elements<velum::validation::Const<1024>>,
    >::new(&allocator);
    assert!(
        instances::submit_with(&mut instance_uploader, &items, &mut phase, |item| {
            if item.color[1] > 0. {
                return Err(backend::RenderError::new("test", "rejected description"));
            }
            Ok(RenderObject::new(item.geometry(), item.material()))
        })
        .is_err()
    );
    assert!(phase.objects().is_empty());
    // A one-element scratch capacity forces independent streams for the two chunks.
    let mut uploader = instances::InstanceUploader::<_, velum::memory::Elements<velum::validation::Const<1>>>::new(&allocator);
    let prepared = instances::prepare_with(&mut uploader, &items, |item| {
        Ok(RenderObject::new(item.geometry(), item.material()))
    }).unwrap();
    let mut prepared_phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::PreserveOrder);
    instances::submit_prepared(prepared, &mut prepared_phase);
    assert_eq!(prepared_phase.objects().len(), 2);
    assert!(prepared_phase.objects().iter().all(|object| object.instances == (0..1)));
    drop(prepared_phase);
    instances::submit(&mut instance_uploader, &items, &mut phase).unwrap();
    assert_eq!(phase.objects().len(), 2);
    assert_eq!(phase.objects()[0].geometry.elements, 0..3);
    assert_eq!(phase.objects()[1].geometry.elements, 1..3);
    drop(items);
    drop(geometry);
    drop(allocator);
    drop(gpu);
    assert!(weak.upgrade().is_some());
    phase.clear();
    assert!(weak.upgrade().is_none());
}
