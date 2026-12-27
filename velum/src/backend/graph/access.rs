use std::collections::HashMap;

use crate::{
    backend::graph::{RenderNode, ResourceId},
    collections::Handle,
};

pub struct VersionAccess
{
    producer:  Option<Handle<RenderNode>>,
    consumers: Vec<Handle<RenderNode>>,
}

pub struct ResourcesAccess
{
    versions: HashMap<ResourceId, VersionAccess>,
}
