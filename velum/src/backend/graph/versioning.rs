use crate::collections::Handle;
use std::collections::HashMap;
use super::{GraphResource, ResourceId};
use super::RenderGraph;

pub struct ResourceHistory
{
    pub versions: Vec<ResourceId>,
}

pub struct ResourceHistories
{
    pub(super) resources: HashMap<Handle<GraphResource>, ResourceHistory>,
}

pub(super) fn build_histories(graph: &RenderGraph) -> ResourceHistories
{
    let mut resources = HashMap::new();

    for (id, version) in graph.versions.entries()
    {
        resources
            .entry(version.handle)
            .or_insert_with(|| ResourceHistory
            {
                versions: Vec::new(),
            })
            .versions
            .push(id);
    }

    for history in resources.values_mut()
    {
        history
            .versions
            .sort_unstable_by_key(|id|
            {
                graph.versions.get(*id).unwrap().version
            });
    }

    ResourceHistories
    {
        resources
    }
}
