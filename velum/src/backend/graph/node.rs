use crate::backend::pass::{GraphPassContext, CompiledPassContext, PassContext};
use super::{GraphResources, ResourceId, GraphError};

pub struct RenderNode<P = GraphPassContext>
{
    pub label:          String,
    pub write:          Vec<ResourceId>,
    pub read:           Vec<ResourceId>,
    pub pass:           P,
    pub always_execute: bool,
}
pub type CompiledNode = RenderNode<CompiledPassContext>;

impl RenderNode
{
    pub fn compile(self, resources: &GraphResources) -> Result<CompiledNode, GraphError>
    {
        let pass = match self.pass
        {
            PassContext::Render {
                label,
                attachement,
                operation,
            } => PassContext::Render
            {
                label,
                attachement,
                operation: operation.build(resources)?,
            },

            PassContext::Compute { label, operation } => PassContext::Compute
            {
                label,
                operation: operation.build(resources)?,
            },
        };

        Ok(RenderNode
            {
                label: self.label,
                write: self.write,
                read:  self.read,
                pass,
                always_execute: self.always_execute,
            })
    }
}
