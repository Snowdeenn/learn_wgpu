#![doc = include_str!("README.md")]
use std::collections::HashMap;

use crate::{
    backend::{
        buffer::BufferAllocator, context::Context, encoder::CommandEncoder, graph::{access::ResourceAccess, culling::CullingResult, node::CompiledNode}, pass::{self, PassContext}, texture,
    }, collections::{DenseArena, Handle},
};

mod extent;
mod stats;
pub use crate::profiling::statistics::GraphCompilationStats;
mod lifetime;
mod allocation;
pub use lifetime::{GraphResourceLifeTime, ResourceLifeTimes};
pub use allocation::PhysicalAllocationPlan;
mod node;
mod resources;
mod error;
mod operation;
mod validation;
mod access;
mod versioning;
mod culling;

pub use node::RenderNode;
pub use resources::{GraphResources, ResourceId, CompiledResource, GraphResource, GraphResourceVersion};
pub use operation::{GraphOperation, OperationFactory};
pub use error::GraphError;

pub struct RenderGraph
{
    invalid_version: Option<ResourceId>,
    relative:        HashMap<Handle<GraphResource>, [f32;2]>,
    scratch:         std::collections::HashSet<ResourceId>,
    allocator:       BufferAllocator,
    nodes:           DenseArena<RenderNode>,
    resources:       DenseArena<GraphResource>,
    versions:        DenseArena<GraphResourceVersion>,
    output:          Vec<Handle<GraphResourceVersion>>,
    next_sequence:   u64,
    sequences:       HashMap<Handle<RenderNode>, u64>,
}

impl RenderGraph
{
    pub fn new(context: &Context) -> Self
    {
        Self
        {
            invalid_version: None,
            relative:        HashMap::new(),
            scratch:         Default::default(),
            allocator:       BufferAllocator::new(context),
            nodes:           DenseArena::new(),
            resources:       DenseArena::new(),
            versions:        DenseArena::new(),
            output:          Vec::new(),
            next_sequence:   0,
            sequences:       HashMap::new(),
        }
    }

    pub fn add(&mut self, node: RenderNode) -> Handle<RenderNode>
    {
        let id = self.nodes.insert(node);

        self.sequences.insert(id, self.next_sequence);
        self.next_sequence += 1;

        id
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
        let Some(source_version) = self.versions.get(source) else
        {
            // Keep the invalid reference for structural validation, even if a later
            // insertion would otherwise occupy this slot.
            self.invalid_version = Some(source);
            return source;
        };
        let handle = source_version.handle;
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
    /// Promise a complete first GPU write every execution and graph-only access

    /// for the entire logical resource. Never use queue uploads on this storage.

    pub fn full_overwrite(&mut self, first: ResourceId)
    {
        self.scratch.insert(first);
    }

    pub fn export(&mut self, id: ResourceId)
    {
        if !self.output.contains(&id)
        {
            self.output.push(id);
        }
    }

    fn apply_culling(&mut self, culling: CullingResult)
    {
        self
            .nodes
            .retain(|id, _|
            {
                culling.live_nodes.contains(&id)
            });

        self
            .versions
            .retain(|id, _|
            {
                culling.live_versions.contains(&id)
            });

        self
            .resources
            .retain(|id, _|
            {
                culling.live_resources.contains(&id)
            });
    }

    pub fn compile(self) -> Result<CompiledGraph, GraphError>
    {
        self.compile_with(None)
    }

    pub fn compile_for(self, surface: [u32;2]) -> Result<CompiledGraph, GraphError>
    {
        self.compile_with(Some(surface))
    }

    fn compile_with(mut self, surface: Option<[u32;2]>) -> Result<CompiledGraph, GraphError>
    {
        let start = std::time::Instant::now();
        let mut stats = GraphCompilationStats
        {
            declared_passes:    self.nodes.len() as u64,
            declared_resources: self.resources.len() as u64,
            declared_versions:  self.versions.len() as u64,
            ..Default::default()
        };
        if let Some(id) = self.invalid_version
        {
            return Err(GraphError::InvalidVersion(id));
        }
        validation::validate_graph(&self)?;

        let accesses = access::collect_accesses(&self)?;
        validation::validate_accesses(&self, &accesses)?;

        let culling = culling::analyze(&self, &accesses);
        self.apply_culling(culling);

        let accesses  = access::collect_accesses(&self)?;
        let histories = versioning::build_histories(&self);
        validation::validate_storage(&self, &accesses, &histories)?;
        let dep   = dependencies(&self, &accesses, &histories);
        let order = build_topological(&dep, &self.sequences)?;
        self.resolve(surface)?;
        let lifetime     = lifetime::analyze(&self, &order);
        let mut reusable = std::collections::HashSet::new();
        for &id in &self.scratch
        {
            if let Some(version) = self.versions.get(id)
            {
                let first = lifetime.resources[&version.handle].first;
                if order.get(first).is_some_and(|&n| self.nodes[n].write.contains(&id))
                {
                    reusable.insert(version.handle);
                }
            }
        }
        for &id in &self.output
        {
            reusable.remove(&self.versions[id].handle);
        }
        let plan = allocation::plan(&self.resources, &lifetime, &reusable);
        stats::measure(&self,&plan,&lifetime,&mut stats);
        [stats.raw, stats.war, stats.waw] = dep.counts;
        let physical = build_physical_resource(&self, &plan)?;
        let resources = GraphResources::new(
            self.versions,
            physical,
        );
        let nodes = self
            .nodes
            .try_map(
            |node| node.compile(&resources)
        )?;

        stats.duration = start.elapsed();
        Ok(CompiledGraph
            {
                nodes,
                output: self.output,
                order,
                context: self.allocator.context().clone(),
                surface,
                stats,
                plan,
                lifetime,
                resources
            })
    }
}

pub struct DependencyGraph
{
    pub counts:      [u64;3],
    pub successor:   HashMap<Handle<RenderNode>, Vec<Handle<RenderNode>>>,
    pub predecessor: HashMap<Handle<RenderNode>, Vec<Handle<RenderNode>>>,
}

#[cfg(test)]
pub(super) fn build_dependency(graph: &RenderGraph, access: &ResourceAccess) -> DependencyGraph
{
    dependencies(graph, access, &versioning::build_histories(graph))
}

fn dependencies(
    graph: &RenderGraph,
    access: &ResourceAccess,
    histories: &versioning::ResourceHistories
) -> DependencyGraph
{
    let mut dependencies = DependencyGraph
    {
        counts:      [0;3],
        successor:   HashMap::new(),
        predecessor: HashMap::new(),
    };
    for (handle, _) in graph.nodes.entries()
    {
        dependencies.successor.entry(handle).or_default();
        dependencies.predecessor.entry(handle).or_default();
    }

    add_raw_dependencies(&mut dependencies, access);
    add_war_dependencies(&mut dependencies, histories, access);
    add_waw_dependencies(&mut dependencies, histories, access);
    dependencies
}

fn add_edge(graph: &mut DependencyGraph, before: Handle<RenderNode>, after: Handle<RenderNode>)
{
    if before == after
    {
        return;
    }
    let successors = graph.successor.entry(before).or_default();
    if !successors.contains(&after)
    {
        successors.push(after);
        graph.predecessor.entry(after).or_default().push(before);
    }
}

fn add_raw_dependencies(graph: &mut DependencyGraph, access: &ResourceAccess)
{
    for version in access.versions.values()
    {
        let Some(producer) = version.producer else
        {
            continue;
        };
        for &consumer in &version.consumers
        {
            graph.counts[0] += 1;
            add_edge(graph, producer, consumer);
        }
    }
}

fn add_war_dependencies(
    graph: &mut DependencyGraph,
    histories: &versioning::ResourceHistories,
    access: &ResourceAccess,
)
{
    for history in histories.resources.values()
    {
        let mut next_writer = None;
        for id in history.versions.iter().rev()
        {
            let Some(version) = access.versions.get(id) else
            {
                continue;
            };
            if let Some(writer) = next_writer
            {
                for &reader in &version.consumers
                {
                    if reader != writer
                    {
                        graph.counts[1] += 1;
                    }
                    add_edge(graph, reader, writer);
                }
            }
            if let Some(writer) = version.producer
            {
                next_writer = Some(writer);
            }
        }
    }
}

fn add_waw_dependencies(
    graph: &mut DependencyGraph,
    histories: &versioning::ResourceHistories,
    access: &ResourceAccess,
)
{
    for history in histories.resources.values()
    {
        let mut previous_writer = None;
        for writer in history.versions.iter().filter_map(|id| access.versions.get(id)?.producer)
        {
            if let Some(previous) = previous_writer
            {
                graph.counts[2] += 1;
                add_edge(graph, previous, writer);
            }
            previous_writer = Some(writer);
        }
    }
}

use std::cmp::Reverse;
use std::collections::BinaryHeap;
type ReadyQueue = BinaryHeap<Reverse<(u64, Handle<RenderNode>)>>;

pub(super) fn build_topological(
    graph: &DependencyGraph,
    sequences: &HashMap<Handle<RenderNode>, u64>,
) -> Result<Vec<Handle<RenderNode>>, GraphError>
{
    let mut in_degree: HashMap<_, usize> = graph
        .predecessor
        .iter()
        .map(|(&node, predecessors)| (node, predecessors.len()))
        .collect();

    let mut ready: ReadyQueue = in_degree
        .iter()
        .filter(|&(_, &degree)| degree == 0)
        .map(|(&node, _)| Reverse((sequences[&node], node)))
        .collect();

    let mut execution_list = Vec::new();
    while let Some(Reverse((_, node))) = ready.pop()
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
                    ready.push(Reverse((sequences[handle], *handle)));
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
pub(super) fn build_physical_resource(graph: &RenderGraph, plan: &PhysicalAllocationPlan)
		-> Result<HashMap<Handle<GraphResource>, CompiledResource>, GraphError>
{
    let mut compiled_resources = HashMap::new();
    for (handle, resource) in graph.resources.entries()
    {
        let group = plan.mapping.get(&handle).map(|&i| &plan.allocations[i]);
        if group.is_some_and(|ids| ids[0] != handle)
        {
            continue;
        }
        let compiled_resource = match resource
        {
            GraphResource::ImportedBuffer(buffer)   => CompiledResource::Buffer(buffer.clone()),
            GraphResource::ImportedTexture(texture) => CompiledResource::Texture(texture.clone()),
            GraphResource::TransientBuffer(desc) =>
                CompiledResource::Buffer(graph.allocator.allocate_region(desc)?),
            GraphResource::TransientTexture(desc) =>
                CompiledResource::Texture(texture::create(graph.allocator.context(), desc)),
        };
        if let Some(ids) = group
        {
            for &id in &ids[1..]
            {
                compiled_resources.insert(id, compiled_resource.clone());
            }
        }
        compiled_resources.insert(handle, compiled_resource);
    }
    Ok(compiled_resources)
}

pub struct CompiledGraph
{
    nodes:        DenseArena<CompiledNode, RenderNode>,
    pub order:    Vec<Handle<RenderNode>>,
    pub lifetime: ResourceLifeTimes,
    context:      Context,
    pub surface:  Option<[u32;2]>,
    pub stats:    GraphCompilationStats,
    pub plan:     PhysicalAllocationPlan,
    output:       Vec<ResourceId>,
    resources:    GraphResources,
}

impl CompiledGraph
{
    pub fn outputs(&self) -> &[ResourceId]
    {
        &self.output
    }

    pub fn exported(&self, id: ResourceId) -> Option<&CompiledResource>
    {
        if self.output.contains(&id)
        {
            self.resources.resource(id)
        }
        else
        {
            None
        }
    }

    /// Dedicated storage only. Only exported versions guarantee final contents.

    pub fn resource(&self, version: Handle<GraphResourceVersion>) -> Option<&CompiledResource>
    {
        let handle = self.resources.versions.get(version)?.handle;
        if self.plan.mapping.get(&handle).is_some_and(|&i| self.plan.allocations[i].len() > 1)
        {
            return None;
        }
        self.resources.resource(version)
    }

    /// Submit complete executions in encoding order on this device's queue.

    /// No external writes to shared scratch storage are permitted.

    pub fn execute(
        &mut self,
        encoder: &mut CommandEncoder,
        surface_view: &wgpu::TextureView,
        data: &mut crate::api::scene::RenderData,
    ) -> Result<(), pass::PassError>
    {
        if !encoder.context().same_device(&self.context)
        {
            return Err(crate::backend::RenderError::new("render graph","encoder device mismatch").into());
        }
        let CompiledGraph
        {
            nodes,
            order,
            ..
        } = self;

        for &handle in order.iter()
        {
            let node = nodes
                .get_mut(handle)
                .ok_or_else(||
                crate::backend::RenderError::new("render graph", "unknown node in execution order")
            )?;
            match &mut node.pass
            {
                PassContext::Render { label, attachement, operation } =>
                {
                    let mut colors = [const
                    {
                        None
                    }; pass::attachement::COLOR_SLOTS];
                    pass::execution::execute(
                        pass::execution::ResolvedPass::Render(
                            attachement.descriptor(*label, surface_view, &mut colors),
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
