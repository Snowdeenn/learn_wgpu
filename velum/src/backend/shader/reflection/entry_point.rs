use super::naga;
use super::{BindingUsage, SamplingPair, ShaderIo};
use super::io::{extract_inputs, extract_outputs};

#[derive(Clone, Debug)]
pub struct ShaderEntryPoint
{
    pub(super) name:  String,
    pub(super) stage: naga::ShaderStage,
    early_depth_test: Option<naga::EarlyDepthTest>,
    workgroup_size:   [u32; 3],
    inputs:           Vec<ShaderIo>,
    output:           Vec<ShaderIo>,
    usage:            Vec<BindingUsage>,
    sampling:         Vec<SamplingPair>,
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

