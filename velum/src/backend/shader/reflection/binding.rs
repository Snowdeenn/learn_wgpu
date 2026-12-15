use super::naga;
use super::ShaderTypes;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShaderBinding
{
    pub name:     Option<String>,
    pub location: naga::ResourceBinding,
    pub space:    naga::AddressSpace,
    pub ty:       naga::Handle<naga::Type>,
}

impl ShaderBinding
{
    pub fn type_inner<'a>(&self, types: &'a ShaderTypes,) -> &'a naga::TypeInner
    {
        &types.get(self.ty).inner
    }

    pub fn is_texture(&self, types: &ShaderTypes) -> bool
    {
        matches!(
            self.type_inner(types),
            naga::TypeInner::Image { .. }
        )
    }

    pub fn is_sampler(&self, types: &ShaderTypes) -> bool
    {
        matches!(
            self.type_inner(types),
            naga::TypeInner::Sampler { .. }
        )
    }

    pub fn is_uniform(&self) -> bool
    {
        matches!(self.space, naga::AddressSpace::Uniform)
    }

    pub fn is_storage(&self) -> bool
    {
        matches!(self.space, naga::AddressSpace::Storage { .. })
    }

    pub fn is_buffer(&self) -> bool
    {
        self.is_uniform() || self.is_storage()
    }

    pub fn storage_access(&self) -> Option<naga::StorageAccess>
    {
        match self.space
        {
            naga::AddressSpace::Storage { access } => Some(access),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingUsage
{
    pub(crate)  location: naga::ResourceBinding,
    pub(crate)  usage:    naga::valid::GlobalUse,
}

/// Extracts all declared resource bindings and their usage
/// for each shader entry point.
///
/// Returns a tuple containing:
/// - All resource bindings declared in the module.
/// - The binding usages associated with each entry point.
///
/// # Invariants
///
/// The outer binding usage vector has the same length and
/// ordering as `module.entry_points`.
///
/// For any index `i`, `usages[i]` contains exclusively the
/// bindings used by `module.entry_points[i]`.
///
/// Entry points that do not use any resource binding are
/// represented by an empty vector, preserving index alignment.
///
/// This invariant allows entry points and their binding usages
/// to be associated directly using `Iterator::zip`.
pub(super) fn extract_bindings(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
) -> (Vec<ShaderBinding>, Vec<Vec<BindingUsage>>)
{
    let mut bindings = Vec::new();

    let mut usages = vec![
        Vec::new();
        module.entry_points.len()
    ];

    for (handle, variable) in module.global_variables.iter()
    {
        let Some(location) = variable.binding.clone() else
        {
            continue;
        };

        bindings.push(ShaderBinding
            {
                name:     variable.name.clone(),
                location: location.clone(),
                space:    variable.space,
                ty:       variable.ty,
            });

        for (index, entry_usages) in usages.iter_mut().enumerate()
        {
            let usage = info.get_entry_point(index)[handle];

            if !usage.is_empty()
            {
                entry_usages.push(BindingUsage
                    {
                        location: location.clone(),
                        usage,
                    });
            }
        }
    }

    (bindings, usages)
}

