use super::RenderGraph;
use super::access::ResourceAccess;
use super::RenderNode;
use super::GraphError;
use super::GraphResource;
use super::ResourceId;
use crate::backend::pass::{PassContext, PassTarget};
use crate::collections::Handle;
use std::collections::HashSet;

fn validate_resources(graph: &RenderGraph) -> Result<(), GraphError>
{
    let context = graph.allocator.context();

    for (id, resource) in graph.resources.entries()
    {
        let imported_context = match resource
        {
            GraphResource::ImportedTexture(texture) => texture.context(),

            GraphResource::ImportedBuffer(buffer) => buffer.context(),

            _ => continue,
        };

        if !context.same_device(imported_context)
        {
            return Err(GraphError::DeviceMismatch(id));
        }
    }

    validate_imports(graph)
}
fn validate_versions(graph: &RenderGraph) -> Result<(), GraphError>
{
    let mut seen = HashSet::new();

    for (id, version) in graph.versions.entries()
    {
        if graph.resources.get(version.handle).is_none()
        {
            return Err(GraphError::InvalidResourceReference
                {
                    version:  id,
                    resource: version.handle,
                });
        }

        if !seen.insert((version.handle, version.version))
        {
            return Err(GraphError::DuplicateVersion
                {
                    resource: version.handle,
                    version:  version.version,
                });
        }
    }

    Ok(())
}
fn validate_node_accesses(graph: &RenderGraph, id: Handle<RenderNode>, node: &RenderNode) -> Result<(), GraphError>
{
    for &resource in node.read.iter().chain(node.write.iter())
    {
        if graph.versions.get(resource).is_none()
        {
            return Err(GraphError::InvalidNodeResource
                {
                    node: id,
                    resource
                });
        }
    }

    Ok(())
}
fn resolve_logical_resource(graph: &RenderGraph, id: ResourceId) -> Result<&GraphResource, GraphError>
{
    let version = graph.versions.get(id).ok_or(GraphError::InvalidVersion(id))?;

    graph
        .resources
        .get(version.handle)
        .ok_or(GraphError::InvalidResource(version.handle))
}
fn validate_node_attachement(graph: &RenderGraph, id: Handle<RenderNode>, node: &RenderNode) -> Result<(), GraphError>
{
    let PassContext::Render { attachement, .. } = &node.pass else
    {
        return Ok(());
    };

    let validate = |resource, depth| -> Result<(), GraphError>
    {
        let (format, usage) = match resolve_logical_resource(graph, resource)?
        {
            GraphResource::TransientTexture(desc) => (desc.format, desc.usage),
            GraphResource::ImportedTexture(texture) =>
            {
                let texture = texture.as_raw();
                (texture.format(), texture.usage())
            }
            _ => return Err(GraphError::ExpectedTexture(resource)),
        };
        if !node.write.contains(&resource)
        {
            return Err(GraphError::UndeclaredAttachment
                {
                    node: id,
                    resource
                });
        }
        let format_matches = if depth
        {
            format.has_depth_aspect()
        }
        else
        {
            !format.is_depth_stencil_format()
        };
        if !format_matches
            || !usage.contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        {
            return Err(GraphError::InvalidAttachment
                {
                    node: id,
                    resource,
                    depth,
                });
        }
        Ok(())
    };

    for color in attachement.colors.iter().flatten()
    {
        if let PassTarget::Offscreen(resource) = &color.target
        {
            validate(*resource, false)?;
        }
    }
    if let Some(depth) = &attachement.depth
    {
        validate(depth.target, true)?;
    }
    Ok(())
}
fn validate_outputs(graph: &RenderGraph) -> Result<(), GraphError>
{
    for &output in &graph.output
    {
        if graph.versions.get(output).is_none()
        {
            return Err(GraphError::InvalidOutput(output));
        }
    }

    Ok(())
}
pub(super) fn validate_accesses(graph: &RenderGraph, accesses: &ResourceAccess) -> Result<(), GraphError>
{
    let is_imported_initial_version = |id: ResourceId|
    {
        let version = &graph.versions[id];
        version.version == 0 && graph.resources[version.handle].is_imported()
    };
    for (&resource, access) in &accesses.versions
    {
        if let Some(node) = access.producer
        {
            if access.consumers.contains(&node)
            {
                return Err(GraphError::ReadWriteSameVersion
                    {
                        node,
                        resource
                    });
            }
        }
        else if !access.consumers.is_empty()
            && !is_imported_initial_version(resource)
        {
            return Err(GraphError::UninitializedResource(resource));
        }
    }
    for &output in &graph.output
    {
        if !accesses
            .versions
            .get(&output)
            .is_some_and(|access| access.producer.is_some())
            && !is_imported_initial_version(output)
        {
            return Err(GraphError::UninitializedResource(output));
        }
    }
    Ok(())
}

pub(super) fn validate_graph(graph: &RenderGraph) -> Result<(), GraphError>
{
    validate_resources(graph)?;
    validate_versions(graph)?;
    validate_outputs(graph)?;
    for (id, node) in graph.nodes.entries()
    {
        validate_node_accesses(graph, id, node)?;
        validate_node_attachement(graph, id, node)?;
        for list in [&node.read, &node.write]
        {
            let mut seen = HashSet::new();
            for &resource in list
            {
                if !seen.insert(graph.versions[resource].handle)
                {
                    return Err(GraphError::Conflict(id, resource));
                }
            }
        }
    }
    Ok(())
}

fn validate_imports(graph: &RenderGraph) -> Result<(), GraphError>
{
    let mut textures = HashSet::new();
    let mut buffers  = std::collections::HashMap::new();
    for (id, resource) in graph.resources.entries()
    {
        match resource
        {
            GraphResource::ImportedTexture(t) if !textures.insert(t.as_raw()) =>
                return Err(GraphError::InvalidResource(id)),
            GraphResource::ImportedBuffer(b) =>
            {
                let (raw, bytes) = b.raw_region();
                let ranges: &mut Vec<std::ops::Range<u64>> = buffers.entry(raw).or_default();
                if ranges.iter().any(|r| r.start < bytes.end && bytes.start < r.end)
                {
                    return Err(GraphError::InvalidResource(id));
                }
                ranges.push(bytes);
            }
            _ =>
            {
            }
        }
    }
    Ok(())
}

pub(super) fn validate_storage(
    graph: &RenderGraph,
    accesses: &ResourceAccess,
    histories: &super::versioning::ResourceHistories
) -> Result<(), GraphError>
{
    let mut latest   = std::collections::HashMap::new();
    let mut previous = std::collections::HashMap::new();
    for history in histories.resources.values()
    {
        let mut writer = None;
        for &id in &history.versions
        {
            let v = &graph.versions[id];
            previous.insert(id, writer);
            if accesses.versions.get(&id).is_some_and(|a| a.producer.is_some())
            {
                latest.insert(v.handle, id);
                writer = Some(id);
            }
            else if v.version == 0
                && graph.resources[v.handle].is_imported()
            {
                writer = Some(id);
            }
        }
    }
    for &id in &graph.output
    {
        if latest.get(&graph.versions[id].handle).is_some_and(|&last| last != id)
        {
            return Err(GraphError::InvalidOutput(id));
        }
    }
    for (handle,node) in graph.nodes.entries()
    {
        let PassContext::Render { attachement, .. } = &node.pass else
        {
            continue
        };
        let mut seen = HashSet::new();
        let mut check = |id, load: bool, store|
        {
            if !seen.insert(id)
            {
                return Err(GraphError::Conflict(handle,id))
            }
            let v = &graph.versions[id];
            if load
                && !previous[&id].is_some_and(|p| node.read.contains(&p))
                && !(v.version == 0 && graph.resources[v.handle].is_imported())
            {
                return Err(GraphError::UninitializedResource(id));
            }
            if store == wgpu::StoreOp::Discard
                && (!accesses.versions[&id].consumers.is_empty()
                || graph.output.contains(&id))
            {
                return Err(GraphError::UninitializedResource(id));
            }
            Ok(())
        };
        for color in attachement.colors.iter().flatten()
        {
            if let PassTarget::Offscreen(id) = color.target
            {
                check(id, matches!(color.ops.load,wgpu::LoadOp::Load),color.ops.store)?;
            }
        }
        if let Some(depth) = &attachement.depth
        {
            check(depth.target,matches!(depth.ops.load,wgpu::LoadOp::Load),depth.ops.store)?;
        }
    }
    Ok(())
}
