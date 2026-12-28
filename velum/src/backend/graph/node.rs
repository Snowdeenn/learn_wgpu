use crate::backend::pass::{GraphPassContext, PassContext, PassTarget, RenderAttachement, ColorAttachement, DepthAttachement};
use super::{GraphResources, ResourceId, GraphError};

pub struct RenderNode<P = GraphPassContext>
{
    pub label:          String,
    pub write:          Vec<ResourceId>,
    pub read:           Vec<ResourceId>,
    pub pass:           P,
    pub always_execute: bool,
}
pub type CompiledNode = RenderNode<PassContext<wgpu::TextureView>>;

impl RenderNode
{
    pub fn compile(self, resources: &GraphResources) -> Result<CompiledNode, GraphError>
    {
        let view = |id| resources.texture(id).map(|t| t.view().clone());
        let pass = match self.pass
        {
            PassContext::Render {
                label,
                attachement,
                operation,
            } => PassContext::Render
            {
                label,
                attachement: RenderAttachement
                {
                    colors: attachement
                        .colors
                        .into_iter()
                        .map(|slot| slot
                            .map(|color|
                            {
                                let target = match color.target
                                {
                                    PassTarget::Surface       => PassTarget::Surface,
                                    PassTarget::Offscreen(id) => PassTarget::Offscreen(view(id)?),
                                };
                                Ok(ColorAttachement
                                    {
                                        target,
                                        ops: color.ops
                                    })
                            })
                            .transpose())
                        .collect::<Result<_, GraphError>>()?,
                    depth: attachement
                        .depth
                        .map(|depth|
                        {
                            view(depth.target)
                                .map(|target| DepthAttachement
                                {
                                    target,
                                    ops: depth.ops
                                })
                        })
                        .transpose()?,
                },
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
