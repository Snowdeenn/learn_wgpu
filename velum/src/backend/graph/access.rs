use std::collections::HashMap;
use super::{GraphError, RenderGraph};

use crate::{
    backend::graph::{RenderNode, ResourceId},
    collections::Handle,
};

pub struct VersionAccess
{
    pub producer:  Option<Handle<RenderNode>>,
    pub consumers: Vec<Handle<RenderNode>>,
}

pub struct ResourceAccess
{
    pub(super) versions: HashMap<ResourceId, VersionAccess>,
}

pub(super) fn collect_accesses(graph: &RenderGraph) -> Result<ResourceAccess, GraphError>
{
    let mut versions = HashMap::new();

    for (handle, node) in graph.nodes.entries()
    {
        for write_resource in &node.write
        {
            if versions.get(write_resource).is_some_and(|r: &VersionAccess| r.producer.is_some())
            {
                return Err(GraphError::MultipleProducer);
            }
            versions.insert(*write_resource, VersionAccess
                {
                    producer:  Some(handle),
                    consumers: vec![]
                });
        }
    }
    for (consumer, node) in graph.nodes.entries()
    {
        for read_resource in &node.read
        {
            let access = versions
                .entry(*read_resource)
                .or_insert_with(|| VersionAccess
                {
                    producer:  None,
                    consumers: vec![],
                });

            if !access.consumers.contains(&consumer)
            {
                access.consumers.push(consumer);
            }
        }
    }
    Ok(ResourceAccess
        {
            versions
        }
    )
}
