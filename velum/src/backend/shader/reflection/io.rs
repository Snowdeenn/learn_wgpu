use super::naga;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShaderIo
{
    pub name:    Option<String>,
    pub ty:      naga::Handle<naga::Type>,
    pub binding: naga::Binding,
}


fn extract_io(
    types: &naga::UniqueArena<naga::Type>,
    name: Option<&str>,
    ty: naga::Handle<naga::Type>,
    binding: Option<&naga::Binding>,
    output: &mut Vec<ShaderIo>,
)
{
    if let Some(binding) = binding
    {
        output.push(ShaderIo
            {
                name: name.map(str::to_owned),
                ty,
                binding: binding.clone(),
            });

        return;
    }

    match &types[ty].inner
    {
        naga::TypeInner::Struct { members, .. } =>
        {
            for member in members
            {
                extract_io(
                    types,
                    member.name.as_deref(),
                    member.ty,
                    member.binding.as_ref(),
                    output,
                );
            }
        }

        _ => unreachable!("Invalid shader IO without binding"),
    }
}

pub(super) fn extract_inputs(
    types: &naga::UniqueArena<naga::Type>,
    arguments: &[naga::FunctionArgument],
) -> Vec<ShaderIo>
{
    let mut inputs = Vec::new();

    for argument in arguments
    {
        extract_io(
            types,
            argument.name.as_deref(),
            argument.ty,
            argument.binding.as_ref(),
            &mut inputs,
        );
    }

    inputs
}

pub(super) fn extract_outputs(
    types: &naga::UniqueArena<naga::Type>,
    result: Option<&naga::FunctionResult>,
) -> Vec<ShaderIo>
{
    let mut outputs = Vec::new();

    if let Some(result) = result
    {
        extract_io(
            types,
            None,
            result.ty,
            result.binding.as_ref(),
            &mut outputs,
        );
    }

    outputs
}

