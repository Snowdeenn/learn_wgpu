use crate::{
    backend::pass::{ComputeOperation, RenderOperation},
    collections::Handle,
};
use super::resources::GraphResource;

pub struct RenderNode
{
    pub label:          String,
    pub write:          Vec<Handle<GraphResource>>,
    pub read:           Vec<Handle<GraphResource>>,
    pub operation:      Operation,
    pub always_execute: bool,
}

pub enum Operation
{
    Render(Box<dyn RenderOperation>),
    Compute(Box<dyn ComputeOperation>),
}
