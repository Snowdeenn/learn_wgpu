use super::naga;
use super::{BindingUsage, SamplingPair, ShaderIo};
use super::io::{extract_inputs, extract_outputs};

#[derive(Clone, Debug)]
pub struct ShaderEntryPoint
{
    pub(crate) name:              String,
    pub(crate) stage:             naga::ShaderStage,
    pub(crate)  early_depth_test: Option<naga::EarlyDepthTest>,
    pub(crate)  workgroup_size:   [u32; 3],
    pub(crate)  inputs:           Vec<ShaderIo>,
    pub(crate)  output:           Vec<ShaderIo>,
    pub(crate)  usage:            Vec<BindingUsage>,
    pub(crate)  sampling:         Vec<SamplingPair>,
}

pub(super) fn extract_entry_point(
    types: &naga::UniqueArena<naga::Type>,
    entry: &naga::EntryPoint,
    usage: Vec<BindingUsage>,
    sampling: Vec<SamplingPair>,
) -> ShaderEntryPoint
{
    ShaderEntryPoint
    {
        name:             entry.name.clone() ,
        stage:            entry.stage,
        early_depth_test: entry.early_depth_test.clone(),
        workgroup_size:   entry.workgroup_size.clone(),
        inputs:           extract_inputs(types, &entry.function.arguments.clone()),
        output:           extract_outputs(types, entry.function.result.as_ref()),
        usage,
        sampling
    }
}

