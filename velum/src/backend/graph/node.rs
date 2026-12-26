use crate::{
    backend::{
        graph::resources::GraphResourceVersion,
        pass::{PassContext},
    },
    collections::Handle,
};

pub struct RenderNode
{
    pub label:          String,
    pub write:          Vec<Handle<GraphResourceVersion>>,
    pub read:           Vec<Handle<GraphResourceVersion>>,
    pub pass:           PassContext<Handle<GraphResourceVersion>>,
    pub always_execute: bool,
}
