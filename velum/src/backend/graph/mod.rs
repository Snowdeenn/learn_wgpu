use std::collections::{HashMap, VecDeque};

use crate::{
    backend::{
        buffer::BufferAllocator, context::Context, graph::resources::{CompiledResource, GraphResourceKind, GraphResourceLifeTime, GraphResourceOrigin, GraphResourceVersion, ImportedResource}, texture,
    }, collections::{DenseArena, Handle},
};

mod node;
mod resources;
mod error;

pub use node::RenderNode;
pub use resources::GraphResource;
pub use error::GraphError;

pub struct RenderGraph
{
    allocator: BufferAllocator,
    nodes:     DenseArena<RenderNode>,
    resources: DenseArena<GraphResource>,
    output:    Vec<GraphResourceVersion>,
}

impl RenderGraph
{
    pub fn new(context: &Context) -> Self
    {
        Self
        {
            allocator: BufferAllocator::new(context),
            nodes:     DenseArena::new(),
            resources: DenseArena::new(),
            output:    Vec::new(),
        }
    }

    pub fn add(&mut self, node: RenderNode) -> Handle<RenderNode>
    {
        self.nodes.insert(node)
    }

    pub fn compile(self) -> Result<CompiledGraph, GraphError> {
    		let dep = build_dependency(&self)?;
	    	 let order = build_topological(&dep)?;
	    	 let lifetime = compute_resource_lifetime(&self, &order);
	    	 let resources = build_physical_resource(&self)?;

	    	 Ok(CompiledGraph { nodes: self.nodes, order, lifetime, resources })
    }
}

pub struct DependencyGraph
{
    pub successor:   HashMap<Handle<RenderNode>, Vec<Handle<RenderNode>>>,
    pub predecessor: HashMap<Handle<RenderNode>, Vec<Handle<RenderNode>>>,
}

pub(super) fn build_dependency(graph: &RenderGraph) -> Result<DependencyGraph, GraphError>
{
    let mut producers = HashMap::new();
    let mut successor:   HashMap<Handle<RenderNode>, Vec<Handle<RenderNode>>> = HashMap::new();
    let mut predecessor: HashMap<Handle<RenderNode>, Vec<Handle<RenderNode>>> = HashMap::new();

    for (handle, node) in graph.nodes.entries()
    {
        for write_resource in &node.write
        {
            if producers.get(write_resource).is_some()
            {
                return Err(GraphError::MultipleProducer);
            }
            producers.insert(*write_resource, handle);
        }
    }
    for (consumer, node) in graph.nodes.entries()
    {
        for read_resource in &node.read
        {
            if let Some(&producer) = producers.get(read_resource)
            {
                let successors = successor.entry(producer).or_default();

                if !successors.contains(&consumer)
                {
                    successors.push(consumer);
                    predecessor.entry(consumer).or_default().push(producer);
                }
            }
        }
    }
    for (handle, _) in graph.nodes.entries()
    {
        successor.entry(handle).or_default();
        predecessor.entry(handle).or_default();
    }

    Ok(DependencyGraph
        {
            successor,
            predecessor
        })
}
pub(super) fn build_topological(graph: &DependencyGraph) -> Result<Vec<Handle<RenderNode>>, GraphError>
{
    let mut in_degree: HashMap<_, usize> = graph
        .predecessor
        .iter()
        .map(|(&node, predecessors)| (node, predecessors.len()))
        .collect();

    let mut queue: VecDeque<_> = in_degree
        .iter()
        .filter_map(|(&node, &degree)| (degree == 0).then_some(node))
        .collect();

    let mut execution_list = Vec::new();
    while let Some(node) = queue.pop_front()
    {
        execution_list.push(node);
        if let Some(successors) = graph.successor.get(&node)
        {
            for handle in successors
            {
                let  deg = in_degree.get_mut(handle).unwrap();
                *deg -= 1;

                if *deg == 0
                {
                    queue.push_back(*handle);
                }
            }
        }
    }

    if execution_list.len() != in_degree.len()
    {
        return Err(GraphError::CycleDetected);
    }

    Ok(execution_list)
}
pub(super) fn compute_resource_lifetime(
    graph: &RenderGraph,
    execution_order: &[Handle<RenderNode>],
) -> HashMap<Handle<GraphResource>, GraphResourceLifeTime>
{
    let mut lifetimes = HashMap::new();
    for (position, node_handle) in execution_order.iter().enumerate()
    {
        let node = &graph.nodes[*node_handle];

        for resource in node.read.iter().chain(&node.write)
        {
            lifetimes
                .entry(*resource)
                .and_modify(|lifetime: &mut GraphResourceLifeTime|
                {
                    lifetime.last = position;
                })
                .or_insert(GraphResourceLifeTime
                {
                    first: position,
                    last:  position,
                });
        }
    }
    lifetimes
}
pub(super) fn build_physical_resource(graph: &RenderGraph)
		-> Result<HashMap<Handle<GraphResource>, CompiledResource>, GraphError>
{
    let mut compiled_resources = HashMap::new();
    for (handle, resource) in graph.resources.entries()
    {
        let compiled_resource = match &resource.origin
        {
            GraphResourceOrigin::Imported(r) =>
            {
                match r
                {
                    ImportedResource::Buffer(b) =>
                    {
                        CompiledResource::Buffer(b.clone())
                    },
                    ImportedResource::Texture(t) =>
                    {
                        CompiledResource::Texture(t.clone())
                    },
                }
            },
            GraphResourceOrigin::Transient =>
            {
                let context = graph.allocator.context();
                match &resource.kind
                {
                    GraphResourceKind::Buffer(desc) =>
                    {
                        CompiledResource::Buffer(graph.allocator.allocate_region(desc).map_err(|e| GraphError::Allocation(e))?)
                    },
                    GraphResourceKind::Texture(desc) =>
                    {
                        let texture = texture::create(context, &desc);
                        CompiledResource::Texture(texture)
                    },
                }
            },
        };
        compiled_resources.insert(handle, compiled_resource);
    }
    Ok(compiled_resources)
}

pub struct CompiledGraph {
	nodes: DenseArena<RenderNode>,
	pub order: Vec<Handle<RenderNode>>,
	pub lifetime: HashMap<Handle<GraphResource>, GraphResourceLifeTime>,
	resources: HashMap<Handle<GraphResource>, CompiledResource>,
}

#[cfg(test)]
mod tests;
