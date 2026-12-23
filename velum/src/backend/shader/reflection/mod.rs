use crate::profile_scope;

use super::analysis::ShaderAnalysis;
use super::naga;

mod binding;
mod entry_point;
mod io;
mod sampling;
mod types;

pub use binding::{BindingUsage, ShaderBinding};
pub use entry_point::ShaderEntryPoint;
pub use io::ShaderIo;
pub use sampling::SamplingPair;
pub use types::ShaderTypes;

use binding::extract_bindings;
use entry_point::extract_entry_point;
use sampling::extract_sampling;
use types::extract_types;

#[derive(Debug)]
pub struct ShaderReflection
{
    types:        ShaderTypes,
    entry_points: Vec<ShaderEntryPoint>,
    bindings:     Vec<ShaderBinding>,
}

impl ShaderReflection
{
    pub fn types(&self) -> &ShaderTypes
    {
        &self.types
    }

    pub fn entry_points(&self) -> &[ShaderEntryPoint]
    {
        &self.entry_points
    }

    pub fn bindings(&self) -> &[ShaderBinding]
    {
        &self.bindings
    }

    pub fn entry_point(&self, name: &str, stage: naga::ShaderStage,) -> Option<&ShaderEntryPoint>
    {
        self
            .entry_points
            .iter()
            .find(|entry|
            {
                entry.name == name && entry.stage == stage
            })
    }

    pub fn binding_by_name(&self, name: &str,) -> Option<&ShaderBinding>
    {
        self
            .bindings
            .iter()
            .find(|binding|
            {
                binding.name == Some(name.to_string())
            })
    }

    pub fn bindings_at(&self, group: u32, binding: u32,) -> impl Iterator<Item = &ShaderBinding>
    {
        self
            .bindings
            .iter()
            .filter(move |resource|
            {
                let location = resource.location;

                location.group
                == group
                && location.binding
                == binding
            })
    }
}

pub(super) fn extract(analysis: &ShaderAnalysis,) -> Result<ShaderReflection, naga::proc::LayoutError>
{
    let _scope = profile_scope!("shader.extract");
    let module = &analysis.module;
    let info   = &analysis.info;

    let types = extract_types(module)?;

    let (bindings, usages) = extract_bindings(module, info);

    let entry_points = module
        .entry_points
        .iter()
        .zip(usages)
        .enumerate()
        .map(|(index, (entry, bindings))|
        {
            let entry_info = info.get_entry_point(index);

            let sampling = extract_sampling(
                module,
                entry_info,
            );

            extract_entry_point(
                &module.types,
                entry,
                bindings,
                sampling,
            )
        })
        .collect();

    Ok(ShaderReflection
        {
            types,
            entry_points,
            bindings,
        })
}
