use std::collections::{HashMap, VecDeque};

use crate::{
    backend::{
        buffer::BufferAllocator, context::Context, encoder::CommandEncoder, graph::{node::CompiledNode, resources::GraphResourceLifeTime}, pass::{self, PassContext}, texture,
    }, collections::{DenseArena, Handle},
};

mod node;
mod resources;
mod error;
mod operation;
mod validation;
mod access;

pub use node::RenderNode;
pub use resources::{GraphResources, ResourceId, CompiledResource, GraphResource, GraphResourceVersion};
pub use operation::{GraphOperation, OperationFactory};
pub use error::GraphError;

pub struct RenderGraph
{
    allocator: BufferAllocator,
    nodes:     DenseArena<RenderNode>,
    resources: DenseArena<GraphResource>,
    versions:  DenseArena<GraphResourceVersion>,
    output:    Vec<Handle<GraphResourceVersion>>,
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
            versions:  DenseArena::new(),
            output:    Vec::new(),
        }
    }

    pub fn add(&mut self, node: RenderNode) -> Handle<RenderNode>
    {
        self.nodes.insert(node)
    }

    /// Declares a texture allocated when the graph is compiled.

    pub fn create_texture(&mut self, desc: wgpu::TextureDescriptor<'static>) -> ResourceId
    {
        self.add_resource(GraphResource::TransientTexture(desc))
    }

    /// Declares a buffer region allocated when the graph is compiled.

    pub fn create_buffer(&mut self, desc: crate::backend::buffer::BufferDescriptor) -> ResourceId
    {
        self.add_resource(GraphResource::TransientBuffer(desc))
    }

    pub fn import_texture(&mut self, texture: texture::Texture) -> ResourceId
    {
        self.add_resource(GraphResource::ImportedTexture(texture))
    }

    pub fn import_buffer(&mut self, region: crate::backend::BufferRegion) -> ResourceId
    {
        self.add_resource(GraphResource::ImportedBuffer(region))
    }

    fn add_resource(&mut self, resource: GraphResource) -> ResourceId
    {
        let handle = self.resources.insert(resource);
        self
            .versions
            .insert(GraphResourceVersion
            {
                handle,
                version: 0
            })
    }

    /// Reuse the same handle for every reference to a given logical version.

    pub fn version(&mut self, source: Handle<GraphResourceVersion>, version: u64) -> Handle<GraphResourceVersion>
    {
        let handle = self.versions[source].handle;
        if let Some((id, _)) = self
            .versions
            .entries()
            .find(|(_, v)| v.handle == handle && v.version == version)
        {
            return id;
        }
        self
            .versions
            .insert(GraphResourceVersion
            {
                handle,
                version
            })
    }

    pub fn compile(self) -> Result<CompiledGraph, GraphError>
    {
        validation::validate_graph(&self)?;

        let dep      = build_dependency(&self)?;
        let order    = build_topological(&dep)?;
        let lifetime = compute_resource_lifetime(&self, &order);
        let physical = build_physical_resource(&self)?;
        let resources = GraphResources::new(
            self.versions,
            physical,
        );
        let nodes = self
            .nodes
            .try_map(
            |node| node.compile(&resources)
        )?;

        Ok(CompiledGraph
            {
                nodes:  nodes,
                output: self.output,
                order,
                lifetime,
                resources
            })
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
) -> HashMap<Handle<GraphResourceVersion>, GraphResourceLifeTime>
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
        let compiled_resource = match resource
        {
            GraphResource::ImportedBuffer(buffer)   => CompiledResource::Buffer(buffer.clone()),
            GraphResource::ImportedTexture(texture) => CompiledResource::Texture(texture.clone()),
            GraphResource::TransientBuffer(desc) =>
                CompiledResource::Buffer(graph.allocator.allocate_region(desc)?),
            GraphResource::TransientTexture(desc) =>
                CompiledResource::Texture(texture::create(graph.allocator.context(), desc)),
        };
        compiled_resources.insert(handle, compiled_resource);
    }
    Ok(compiled_resources)
}

pub struct CompiledGraph
{
    nodes:        DenseArena<CompiledNode, RenderNode>,
    pub order:    Vec<Handle<RenderNode>>,
    pub lifetime: HashMap<ResourceId, GraphResourceLifeTime>,
    output:       Vec<ResourceId>,
    resources:    GraphResources,
}

impl CompiledGraph
{
    pub fn resource(&self, version: Handle<GraphResourceVersion>) -> Option<&CompiledResource>
    {
        self.resources.resource(version)
    }

    pub fn execute(
        &mut self,
        encoder: &mut CommandEncoder,
        surface_view: &wgpu::TextureView,
        data: &mut crate::api::scene::RenderData,
    ) -> Result<(), pass::PassError>
    {
        let CompiledGraph
        {
            nodes,
            order,
            resources,
            ..
        } = self;
        let context = encoder.context().clone();
        for &handle in order.iter()
        {
            let node = nodes
                .get_mut(handle)
                .ok_or_else(||
                crate::backend::RenderError::new("render graph", "unknown node in execution order")
            )?;
            let resolve_texture = |id: &Handle<GraphResourceVersion>|
            {
                let resource = resources.resource(*id);
                let Some(CompiledResource::Texture(texture)) = resource else
                {
                    return Err(crate::backend::RenderError::new(
                            "render graph", "attachment version must reference a texture",
                        )
                        .into());
                };
                if !context.same_device(texture.context())
                {
                    return Err(crate::backend::RenderError::new(
                            "render graph", "attachment belongs to a different GPU device",
                        )
                        .into());
                }
                Ok(texture.view().clone())
            };
            match &mut node.pass
            {
                PassContext::Render { label, attachement, operation } =>
                {
                    let resolved = pass::attachement::resolve(attachement, surface_view, resolve_texture)?;
                    let colors   = resolved.color_descriptors();
                    pass::execution::execute(
                        pass::execution::ResolvedPass::Render(
                            resolved.descriptor(*label, &colors),
                            operation.as_mut(),
                        ),
                        encoder,
                        data,
                    )?;
                }
                PassContext::Compute { label, operation } =>
                    pass::execution::execute(
                    pass::execution::ResolvedPass::Compute(*label, operation.as_mut()),
                    encoder,
                    data,
                )?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
