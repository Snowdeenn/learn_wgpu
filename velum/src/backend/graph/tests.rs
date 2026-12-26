use super::*;
use crate::backend::{buffer::BufferDescriptor, pass::{ComputeOperation, PassError}};

struct Noop;
impl ComputeOperation for Noop {
    fn execute(&mut self, _: &mut crate::backend::pass::ComputePass<'_>, _: &mut crate::api::scene::RenderData) -> Result<(), PassError> { Ok(()) }
}

fn graph() -> RenderGraph {
    let (device, queue) = wgpu::Device::noop(&Default::default());
    RenderGraph::new(&crate::backend::context::from_raw(device, queue))
}
fn resource(graph: &mut RenderGraph) -> Handle<GraphResource> {
    graph.resources.insert(GraphResource {
        origin: GraphResourceOrigin::Transient,
        kind: GraphResourceKind::Buffer(BufferDescriptor {
            label: None, size: 4, usage: wgpu::BufferUsages::STORAGE,
        }),
    })
}
fn node(graph: &mut RenderGraph, read: Vec<Handle<GraphResource>>, write: Vec<Handle<GraphResource>>) -> Handle<RenderNode> {
    graph.add(RenderNode { label: String::new(), read, write, operation: node::Operation::Compute(Box::new(Noop)), always_execute: false })
}

#[test]
fn dependencies_order_diamond_and_preserve_isolated_nodes() {
    let mut g = graph();
    let x = resource(&mut g);
    let y = resource(&mut g);
    let z = resource(&mut g);
    // Insert the consumer before its producers.
    let d = node(&mut g, vec![y, z], vec![]);
    let a = node(&mut g, vec![], vec![x]);
    let b = node(&mut g, vec![x, x], vec![y]);
    let c = node(&mut g, vec![x], vec![z]);
    let isolated = node(&mut g, vec![], vec![]);
    let dependencies = build_dependency(&g).ok().unwrap();
    assert_eq!(dependencies.predecessor[&b], vec![a]);
    assert_eq!(dependencies.successor[&a].len(), 2);
    let order = build_topological(&dependencies).ok().unwrap();
    assert_eq!(order.len(), 5);
    assert!(order.contains(&isolated));
    let position = |handle| order.iter().position(|h| *h == handle).unwrap();
    for (before, after) in [(a,b), (a,c), (b,d), (c,d)] {
        assert!(position(before) < position(after));
    }
}

#[test]
fn cycles_and_multiple_producers_are_rejected() {
    let mut g = graph();
    let x = resource(&mut g);
    let y = resource(&mut g);
    node(&mut g, vec![y], vec![x]);
    node(&mut g, vec![x], vec![y]);
    let dependencies = build_dependency(&g).ok().unwrap();
    assert!(matches!(build_topological(&dependencies), Err(GraphError::CycleDetected)));
    node(&mut g, vec![], vec![x]);
    assert!(matches!(build_dependency(&g), Err(GraphError::MultipleProducer)));
}

#[test]
fn empty_graph_has_empty_order() {
    let dependencies = build_dependency(&graph()).ok().unwrap();
    assert!(build_topological(&dependencies).ok().unwrap().is_empty());
}
