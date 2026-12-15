use super::naga;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SamplingPair
{
    pub(crate)  image:   naga::ResourceBinding,
    pub(crate)  sampler: naga::ResourceBinding,
}

pub(super) fn extract_sampling(module: &naga::Module, info: &naga::valid::FunctionInfo,) -> Vec<SamplingPair>
{
    info
        .sampling_set
        .iter()
        .map(|pair|
        {
            let image   = &module.global_variables[pair.image];
            let sampler = &module.global_variables[pair.sampler];

            SamplingPair
            {
                image: image
                    .binding
                    .clone()
                    .expect("Sampled image must have a binding"),

                sampler: sampler
                    .binding
                    .clone()
                    .expect("Sampler must have a binding"),
            }
        })
        .collect()
}

