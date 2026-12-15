use super::naga;

#[derive(Debug)]
pub struct ShaderTypes
{
    pub types:   naga::UniqueArena<naga::Type>,
    pub layouts: naga::proc::Layouter,
}

impl ShaderTypes
{
    pub fn get(&self, handle: naga::Handle<naga::Type>,) -> &naga::Type
    {
        &self.types[handle]
    }

    pub fn layout(&self, handle: naga::Handle<naga::Type>,) -> &naga::proc::TypeLayout
    {
        &self.layouts[handle]
    }
}

pub(super) fn extract_types(module: &naga::Module,) -> Result<ShaderTypes, naga::proc::LayoutError>
{
    let mut layouts = naga::proc::Layouter::default();

    layouts.update(module.to_ctx())?;

    Ok(ShaderTypes
        {
            types: module.types.clone(),
            layouts,
        })
}


