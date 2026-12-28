use std::collections::HashSet;
use super::{RenderNode, RenderGraph};
use crate::{backend::pass::{PassContext, PassTarget}, collections::Handle};
use super::{GraphResource, ResourceId, ResourceAccess};

pub struct CullingResult
{
    pub live_nodes:     HashSet<Handle<RenderNode>>,
    pub live_versions:  HashSet<ResourceId>,
    pub live_resources: HashSet<Handle<GraphResource>>,
}

pub fn analyze(graph: &RenderGraph, accesses: &ResourceAccess) -> CullingResult
{
    let live_nodes     = collect_live_nodes(graph, accesses);
    let live_versions  = collect_live_versions(graph, &live_nodes);
    let live_resources = collect_live_resources(graph, &live_versions);

    CullingResult
    {
        live_nodes,
        live_versions,
        live_resources
    }
}
fn collect_roots(graph: &RenderGraph, accesses: &ResourceAccess) -> Vec<Handle<RenderNode>>
{
    let mut roots = Vec::new();

    for &output in &graph.output
    {
        if let Some(producer) = accesses.versions.get(&output).and_then(|access| access.producer)
        {
            roots.push(producer);
        }
    }

    for (id, node) in graph.nodes.entries()
    {
        if node.always_execute
            || writes_surface(node)
            || writes_imported_resource(graph, node)
        {
            roots.push(id);
        }
    }

    roots
}
fn writes_surface(node: &RenderNode) -> bool
{
    let PassContext::Render { attachement, .. } = &node.pass else
    {
        return false;
    };
    attachement
        .colors
        .iter()
        .flatten()
        .any(|color| matches!(color.target, PassTarget::Surface))
}
fn writes_imported_resource(graph: &RenderGraph, node: &RenderNode) -> bool
{
    node
        .write
        .iter()
        .any(|&id|
        {
            graph
                .versions
                .get(id)
                .and_then(|version| graph.resources.get(version.handle))
                .is_some_and(|resource| resource.is_imported())
        })
}
fn collect_live_nodes(graph: &RenderGraph, accesses: &ResourceAccess,) -> HashSet<Handle<RenderNode>>
{
    let mut live  = HashSet::new();
    let mut stack = collect_roots(graph, accesses);

    while let Some(id) = stack.pop()
    {
        if !live.insert(id)
        {
            continue;
        }

        let node = graph.nodes.get(id).unwrap();

        for &resource in &node.read
        {
            if let Some(producer) = accesses
                .versions
                .get(&resource)
                .and_then(|access| access.producer)
            {
                stack.push(producer);
            }
        }
    }

    live
}
fn collect_live_versions(graph: &RenderGraph, live_nodes: &HashSet<Handle<RenderNode>>,) -> HashSet<ResourceId>
{
    let mut versions = HashSet::new();

    versions.extend(graph.output.iter().copied());

    for &id in live_nodes
    {
        let node = graph.nodes.get(id).unwrap();

        versions.extend(node.read.iter().copied());
        versions.extend(node.write.iter().copied());
    }

    versions
}
fn collect_live_resources(graph: &RenderGraph, live_versions: &HashSet<ResourceId>,) -> HashSet<Handle<GraphResource>>
{
    live_versions
        .iter()
        .map(|id|
        {
            graph.versions.get(*id).unwrap().handle
        })
        .collect()
}
