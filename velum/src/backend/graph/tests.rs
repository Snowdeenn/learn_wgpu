use super::*;

#[test]
fn versions_sharing_storage_order_readers_before_overwrites()
{
    let mut g = graph();
    let first = resource(&mut g);
    let later = g.version(first, 3);
    let overwrite = node(&mut g, vec![], vec![later]);
    let read = node(&mut g, vec![first], vec![]);
    let write = node(&mut g, vec![], vec![first]);

    let accesses = access::collect_accesses(&g).unwrap();
    let dependencies = build_dependency(&g, &accesses);
    assert!(dependencies.successor[&write].contains(&read)); // RAW
    assert!(dependencies.successor[&read].contains(&overwrite)); // WAR
    assert!(dependencies.successor[&write].contains(&overwrite)); // WAW
    assert_eq!(build_topological(&dependencies, &g.sequences).unwrap(), [write, read, overwrite]);
}

#[test]
fn rejects_buffer_attachment_before_running_factory()
{
    use pass::{ColorAttachement, PassTarget, RenderAttachement};

    let mut graph = graph();
    let buffer = resource(&mut graph);
    graph.add(RenderNode
    {
        label: "invalid render pass".into(),
        read: vec![],
        write: vec![buffer],
        always_execute: false,
        pass: PassContext::Render
        {
            label: None,
            attachement: RenderAttachement
            {
                colors: vec![Some(ColorAttachement
                {
                    target: PassTarget::Offscreen(buffer),
                    ops: wgpu::Operations
                    {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth: None,
            },
            operation: GraphOperation::Deferred(Box::new(|_| panic!("validation must run first"))),
        },
    });

    assert!(matches!(graph.compile(), Err(GraphError::ExpectedTexture(id)) if id == buffer));
}

#[test]
fn factory_runs_once_and_operations_are_reused()
{
    use std::{cell::Cell, rc::Rc};

    struct Counter(Rc<Cell<u32>>);
    impl ComputeOperation for Counter
    {
        fn execute(&mut self, _: &mut pass::ComputePass<'_>, _: &mut crate::RenderData,) -> Result<(), PassError>
        {
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }

    let mut graph = graph();
    let context   = graph.allocator.context().clone();
    let descriptor = wgpu::TextureDescriptor
    {
        label: None,
        size: wgpu::Extent3d
        {
            width:                 4,
            height:                4,
            depth_or_array_layers: 1
        },
        mip_level_count: 1,
        sample_count:    1,
        dimension:       wgpu::TextureDimension::D2,
        format:          wgpu::TextureFormat::Rgba8Unorm,
        usage:           wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats:    &[],
    };
    let texture       = texture::create(&context, &descriptor);
    let imported      = graph.import_texture(texture.clone());
    let transient     = resource(&mut graph);
    let factory_calls = Rc::new(Cell::new(0));
    let deferred_runs = Rc::new(Cell::new(0));
    let ready_runs    = Rc::new(Cell::new(0));

    let calls            = factory_calls.clone();
    let runs             = deferred_runs.clone();
    let expected_texture = texture.clone();
    let pass = PassContext::Compute
    {
        label: None,
        operation: GraphOperation::Deferred(Box::new(move |resources|
                {
                    calls.set(calls.get() + 1);
                    assert!(resources.texture(imported)?.same_texture(&expected_texture));
                    resources.buffer(transient)?;
                    Ok(Box::new(Counter(runs)) as Box<dyn ComputeOperation>)
                })),
    };
    assert_eq!(factory_calls.get(), 0);
    let deferred = graph.add(RenderNode
        {
            label: "deferred".into(),
            read:  vec![imported, transient],
            write: vec![],
            pass,
            always_execute: false,
        });
    let ready = graph.add(RenderNode
        {
            label: "ready".into(),
            read:  vec![],
            write: vec![transient],
            pass: PassContext::Compute
            {
                label:     None,
                operation: GraphOperation::Ready(Box::new(Counter(ready_runs.clone()))),
            },
            always_execute: false,
        });
    assert_eq!(factory_calls.get(), 0);
    let mut compiled = graph.compile().unwrap();
    assert_eq!(factory_calls.get(), 1);
    assert_eq!(compiled.order, [ready, deferred]);
    assert_eq!(compiled.nodes.get(ready).unwrap().label, "ready");
    assert_eq!(compiled.nodes.get(deferred).unwrap().label, "deferred");
    assert_eq!((ready_runs.get(), deferred_runs.get()), (0, 0));

    let mut data = crate::RenderData::new();
    for run in 1..=3
    {
        let mut encoder = CommandEncoder::new(&context, None);
        compiled.execute(&mut encoder, texture.view(), &mut data).unwrap();
        crate::backend::encoder::submit(encoder.finish());
        assert_eq!(factory_calls.get(), 1);
        assert_eq!((ready_runs.get(), deferred_runs.get()), (run, run));
    }
}

#[test]
fn compilation_propagates_factory_construction_error()
{
    let mut graph = graph();
    graph.add(RenderNode
        {
            label: "failing factory".into(),
            read:  vec![],
            write: vec![],
            pass: PassContext::Compute
            {
                label: None,
                operation: GraphOperation::Deferred(Box::new(|_|
                        {
                            Err(crate::backend::RenderError::new("test factory", "construction failed").into())
                        })),
            },
            always_execute: false,
        });

    let Err(GraphError::Construction(error)) = graph.compile() else
    {
        panic!("expected the factory's construction error");
    };
    assert!(error.to_string().contains("construction failed"));
}

#[test]
fn executes_compute_offscreen_and_surface_in_dependency_order()
{
    use crate::api::scene::{RenderData, RenderDataId};
    struct Record
    {
        trace: RenderDataId<Vec<u8>>,
        step:  u8
    }
    impl ComputeOperation for Record
    {
        fn execute(&mut self, _: &mut pass::ComputePass<'_>, data: &mut RenderData) -> Result<(), PassError>
        {
            data.require_mut(self.trace)?.push(self.step);
            Ok(())
        }
    }
    struct DrawNothing
    {
        record:  Record,
        texture: RenderDataId<Option<texture::Texture>>
    }
    impl crate::backend::pass::RenderOperation for DrawNothing
    {
        fn execute(
            &mut self,
            _: &mut crate::backend::pass::RenderPass<'_>,
            data: &mut RenderData,
        ) -> Result<(), PassError>
        {
            assert_eq!(data.require(self.texture)?.as_ref().unwrap().as_raw().width(), 4);
            data.require_mut(self.record.trace)?.push(self.record.step);
            Ok(())
        }
    }

    use crate::backend::pass::{ColorAttachement, PassContext, PassTarget, RenderAttachement};
    let mut g   = graph();
    let context = g.allocator.context().clone();
    let color = g.create_texture(wgpu::TextureDescriptor
        {
            label: None,
            size: wgpu::Extent3d
            {
                width:                 4,
                height:                4,
                depth_or_array_layers: 1
            },
            mip_level_count: 1,
            sample_count:    1,
            dimension:       wgpu::TextureDimension::D2,
            format:          wgpu::TextureFormat::Rgba8Unorm,
            usage:           wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats:    &[],
        });
    let color        = g.version(color, 1);
    let mut data     = RenderData::new();
    let trace        = data.insert(Vec::<u8>::new());
    let texture_slot = data.insert(None::<texture::Texture>);
    let intermediate = resource(&mut g);
    for (target, read, write, step) in [
        (PassTarget::Surface, vec![color], vec![], 3),
        (PassTarget::Offscreen(color), vec![intermediate], vec![color], 2),
    ]
    {
        g.add(RenderNode
            {
                label: "clear".into(),
                read,
                write,
                always_execute: false,
                pass: PassContext::Render
                {
                    label: Some("clear"),
                    attachement: RenderAttachement
                    {
                        colors: vec![Some(ColorAttachement
                {
                    target,
                    ops: wgpu::Operations
                    {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                        depth: None,
                    },
                    operation: GraphOperation::Ready(Box::new(DrawNothing
                            {
                                record: Record
                                {
                                    trace,
                                    step
                                },
                                texture: texture_slot
                            })),
                },
            });
    }
    g.add(RenderNode
        {
            label:          "compute".into(),
            read:           vec![],
            write:          vec![intermediate],
            always_execute: false,
            pass: PassContext::Compute
            {
                label: Some("compute"),
                operation: GraphOperation::Ready(Box::new(Record
                        {
                            trace,
                            step: 1
                        }))
            },
        });
    let compiled = g.compile().ok().unwrap();
    let Some(CompiledResource::Texture(texture)) = compiled.resource(color) else
    {
        panic!("missing compiled color texture");
    };
    let view = texture.view().clone();
    *data.require_mut(texture_slot).unwrap() = Some(texture.clone());
    let mut encoder  = CommandEncoder::new(&context, None);
    let mut renderer = crate::SceneRenderer::from_graph(compiled);
    renderer.execute_into(&mut encoder, &view, &mut data).unwrap();
    assert_eq!(data.require(trace).unwrap(), &[1, 2, 3]);
    crate::backend::encoder::submit(encoder.finish());
}
use crate::backend::{
    buffer::BufferDescriptor,
    pass::{ComputeOperation, PassError},
};

struct Noop;
impl ComputeOperation for Noop
{
    fn execute(
        &mut self,
        _: &mut crate::backend::pass::ComputePass<'_>,
        _: &mut crate::api::scene::RenderData,
    ) -> Result<(), PassError>
    {
        Ok(())
    }
}

fn graph() -> RenderGraph
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    RenderGraph::new(&crate::backend::context::from_raw(device, queue))
}
fn resource(graph: &mut RenderGraph) -> Handle<GraphResourceVersion>
{
    graph.create_buffer(BufferDescriptor
        {
            label: None,
            size:  4,
            usage: wgpu::BufferUsages::STORAGE,
        })
}

#[test]
fn import_buffer_preserves_the_region()
{
    let mut graph = graph();
    let buffer = graph
        .allocator
        .allocate_region(&BufferDescriptor
        {
            label: None,
            size:  16,
            usage: wgpu::BufferUsages::STORAGE,
        })
        .unwrap();
    let region = buffer.subregion(4..12).unwrap();
    let id     = graph.import_buffer(region.clone());
    assert_eq!(graph.versions[id].version, 0);
    let compiled = graph.compile().unwrap();
    assert!(compiled.resources.buffer(id).unwrap() == &region);
}
fn node(
    graph: &mut RenderGraph,
    read: Vec<Handle<GraphResourceVersion>>,
    write: Vec<Handle<GraphResourceVersion>>,
) -> Handle<RenderNode>
{
    let pass: crate::backend::pass::GraphPassContext = crate::backend::pass::PassContext::Compute
    {
        label:     None,
        operation: GraphOperation::Ready(Box::new(Noop)),
    };
    graph.add(RenderNode
        {
            label: String::new(),
            read,
            write,
            pass,
            always_execute: false,
        })
}

#[test]
fn versions_have_distinct_producers_and_lifetimes()
{
    let mut g  = graph();
    let first  = resource(&mut g);
    let second = g.version(first, 1);
    assert_eq!(g.version(first, 1), second);
    let consumer = node(&mut g, vec![second], vec![]);
    let update   = node(&mut g, vec![first], vec![second]);
    let producer = node(&mut g, vec![], vec![first]);
    let compiled = g.compile().ok().unwrap();
    assert_eq!(compiled.order, [producer, update, consumer]);
    let a = &compiled.lifetime[&first];
    let b = &compiled.lifetime[&second];
    assert_eq!((a.first, a.last), (0, 1));
    assert_eq!((b.first, b.last), (1, 2));
    assert!(std::ptr::eq(
        compiled.resource(first).unwrap(),
        compiled.resource(second).unwrap()
    ));
}

#[test]
fn dependencies_order_diamond_and_preserve_isolated_nodes()
{
    let mut g = graph();
    let x     = resource(&mut g);
    let y     = resource(&mut g);
    let z     = resource(&mut g);
    // Insert the consumer before its producers.
    let d            = node(&mut g, vec![y, z], vec![]);
    let a            = node(&mut g, vec![], vec![x]);
    let b            = node(&mut g, vec![x, x], vec![y]);
    let c            = node(&mut g, vec![x], vec![z]);
    let isolated     = node(&mut g, vec![], vec![]);
    let dependencies = build_dependency(&g, &access::collect_accesses(&g).unwrap());
    assert_eq!(dependencies.predecessor[&b], vec![a]);
    assert_eq!(dependencies.successor[&a].len(), 2);
    let order = build_topological(&dependencies, &g.sequences).unwrap();
    assert_eq!(order, [a, b, c, d, isolated]);
    assert_eq!(order.len(), 5);
    assert!(order.contains(&isolated));
    let position = |handle| order.iter().position(|h| *h == handle).unwrap();
    for (before, after) in [(a, b), (a, c), (b, d), (c, d)]
    {
        assert!(position(before) < position(after));
    }
}

#[test]
fn cycles_and_multiple_producers_are_rejected()
{
    let mut g = graph();
    let x     = resource(&mut g);
    let y     = resource(&mut g);
    node(&mut g, vec![y], vec![x]);
    node(&mut g, vec![x], vec![y]);
    let dependencies = build_dependency(&g, &access::collect_accesses(&g).unwrap());
    assert!(matches!(
        build_topological(&dependencies, &g.sequences),
        Err(GraphError::CycleDetected)
    ));
    node(&mut g, vec![], vec![x]);
    assert!(matches!(
        access::collect_accesses(&g),
        Err(GraphError::MultipleProducer)
    ));
}

#[test]
fn empty_graph_has_empty_order()
{
    let graph = graph();
    let dependencies = build_dependency(&graph, &access::collect_accesses(&graph).unwrap());
    assert!(build_topological(&dependencies, &graph.sequences).unwrap().is_empty());
}
