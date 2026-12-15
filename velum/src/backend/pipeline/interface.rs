use wgpu::naga;
use crate::backend::{RenderResult, RenderError,
    shader::{ShaderReflection, SamplingPair, ShaderTypes, ShaderEntryPoint, ShaderBinding},
    BindingEntry,
    BindingSchema,
    GroupSchema,
};
use super::{ShaderEntry, descriptor::SchemaMode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindingKind
{
    Buffer
    {
        ty:       wgpu::BufferBindingType,
        min_size: u64,
    },
    Texture
    {
        dimension: naga::ImageDimension,
        arrayed:   bool,
        class:     naga::ImageClass,
    },
    Sampler
    {
        comparison: bool,
    },
}

#[derive(Clone, Debug)]
pub struct BindingRequirement
{
    pub location:   naga::ResourceBinding,
    pub visibility: wgpu::ShaderStages,
    pub kind:       BindingKind,
    pub count:      Option<std::num::NonZeroU32>,
}

#[derive(Clone, Debug, Default)]
pub struct PipelineInterface
{
    bindings: Vec<BindingRequirement>,
    sampling: Vec<SamplingPair>,
}

impl PipelineInterface
{
    pub fn bindings(&self) -> &[BindingRequirement]
    {
        &self.bindings
    }

    pub fn sampling(&self) -> &[SamplingPair]
    {
        &self.sampling
    }

    pub fn binding(&self, group: u32, binding: u32,) -> Option<&BindingRequirement>
    {
        self
            .bindings
            .iter()
            .find(|requirement|
            {
                requirement.location.group
                == group
                && requirement.location.binding
                == binding
            })
    }
}

fn shader_visibility(stage: naga::ShaderStage) -> RenderResult<wgpu::ShaderStages>
{
    match stage
    {
        naga::ShaderStage::Vertex => Ok(wgpu::ShaderStages::VERTEX),

        naga::ShaderStage::Fragment => Ok(wgpu::ShaderStages::FRAGMENT),

        naga::ShaderStage::Compute => Ok(wgpu::ShaderStages::COMPUTE),

        _ => Err(RenderError::new("pipeline interface", "unsupported shader stage")),
    }
}

fn binding_requirement(
    types: &ShaderTypes,
    binding: &ShaderBinding,
    stage: naga::ShaderStage,
) -> RenderResult<BindingRequirement>
{
    let visibility = shader_visibility(stage)?;

    let (ty, count) = match &types.get(binding.ty).inner
    {
        naga::TypeInner::BindingArray { base, size } =>
        {
            let count = match size
            {
                naga::ArraySize::Constant(count) => *count,

                _ => return Err(RenderError::new(
                        "pipeline interface",
                        "unsupported binding array size",
                    )),
            };

            (*base, Some(count))
        }

        _ => (binding.ty, None),
    };

    let kind = binding_kind(
        types,
        ty,
        binding.space,
    )?;

    Ok(BindingRequirement
        {
            location: binding.location.clone(),
            visibility,
            kind,
            count,
        })
}

fn binding_kind(
    types: &ShaderTypes,
    ty: naga::Handle<naga::Type>,
    space: naga::AddressSpace,
) -> RenderResult<BindingKind>
{
    match space
    {
        naga::AddressSpace::Uniform =>
        {
            Ok(BindingKind::Buffer
                {
                    ty:       wgpu::BufferBindingType::Uniform,
                    min_size: types.layout(ty).size as u64,
                })
        }

        naga::AddressSpace::Storage { access } =>
        {
            Ok(BindingKind::Buffer
                {
                    ty: wgpu::BufferBindingType::Storage
                    {
                        read_only: !access.intersects(
                            naga::StorageAccess::STORE
                            | naga::StorageAccess::ATOMIC
                        ),
                    },
                    min_size: types.layout(ty).size as u64,
                })
        }

        naga::AddressSpace::Handle =>
        {
            match &types.get(ty).inner
            {
                naga::TypeInner::Image
                {
                    dim,
                    arrayed,
                    class,
                } =>
                {
                    Ok(BindingKind::Texture
                        {
                            dimension: *dim,
                            arrayed:   *arrayed,
                            class:     *class,
                        })
                }

                naga::TypeInner::Sampler { comparison } =>
                {
                    Ok(BindingKind::Sampler
                        {
                            comparison: *comparison,
                        })
                }

                _ => Err(RenderError::new(
                        "pipeline interface",
                        "unsupported handle type",
                    )),
            }
        }

        _ => Err(RenderError::new(
                "pipeline interface",
                "unsupported binding address space",
            )),
    }
}

fn merge_binding(existing: &mut BindingRequirement, incoming: BindingRequirement,) -> RenderResult<()>
{
    if existing.location != incoming.location
    {
        return Err(RenderError::new(
                "pipeline interface",
                "binding locations do not match",
            ));
    }

    if existing.count != incoming.count
    {
        return Err(RenderError::new(
                "pipeline interface",
                "incompatible binding array counts",
            ));
    }

    merge_binding_kind(
        &mut existing.kind,
        incoming.kind,
    )?;

    existing.visibility |= incoming.visibility;

    Ok(())
}

fn merge_binding_kind(existing: &mut BindingKind, incoming: BindingKind,) -> RenderResult<()>
{
    match (existing, incoming)
    {
        (
            BindingKind::Buffer
            {
                ty: existing_ty,
                min_size: existing_size,
            },
            BindingKind::Buffer
            {
                ty: incoming_ty,
                min_size: incoming_size,
            },
        ) if *existing_ty == incoming_ty =>
        {
            *existing_size = (*existing_size).max(incoming_size);
        }

        (existing, incoming) if *existing == incoming =>
        {
        }

        _ => return Err(RenderError::new(
                "pipeline interface",
                "incompatible binding kinds",
            )),
    }

    Ok(())
}

fn merge_entry_point(
    interface: &mut PipelineInterface,
    reflection: &ShaderReflection,
    entry: &ShaderEntryPoint,
) -> RenderResult<()>
{
    for usage in &entry.usage
    {
        let binding = reflection
            .bindings()
            .iter()
            .find(|binding| binding.location == usage.location)
            .ok_or_else(|| RenderError::new(
                "pipeline interface",
                "missing binding declaration",
            ))?;

        let requirement = binding_requirement(
            reflection.types(),
            binding,
            entry.stage,
        )?;

        match interface
            .bindings
            .iter_mut()
            .find(|existing|
            {
                existing.location == requirement.location
            })
        {
            Some(existing) =>
            {
                merge_binding(existing, requirement)?;
            }

            None =>
            {
                interface.bindings.push(requirement);
            }
        }
    }

    merge_sampling(&mut interface.sampling, &entry.sampling);

    Ok(())
}

fn merge_sampling(existing: &mut Vec<SamplingPair>, incoming: &[SamplingPair],)
{
    for pair in incoming
    {
        if !existing.contains(pair)
        {
            existing.push(pair.clone());
        }
    }
}

pub(super) fn select_entry_point(
    shader: &ShaderEntry,
    stage: naga::ShaderStage,
) -> RenderResult<(&ShaderReflection, &ShaderEntryPoint)>
{
    let reflection = shader.shader.reflection();

    let entry = reflection
        .entry_point(&shader.entry_point, stage)
        .ok_or_else(|| RenderError::new(
            "pipeline interface",
            format!(
                "entry point '{}' not found for stage {:?}",
                shader.entry_point,
                stage,
            ),
        ))?;

    Ok((reflection, entry))
}

pub fn from_render(vertex: &ShaderEntry, fragment: Option<&ShaderEntry>,) -> RenderResult<PipelineInterface>
{
    let mut interface = PipelineInterface::default();

    let (reflection, entry) = select_entry_point(
        vertex,
        naga::ShaderStage::Vertex,
    )?;

    merge_entry_point(&mut interface, reflection, entry)?;

    if let Some(fragment) = fragment
    {
        let (reflection, entry) = select_entry_point(
            fragment,
            naga::ShaderStage::Fragment,
        )?;

        merge_entry_point(
            &mut interface,
            reflection,
            entry,
        )?;
    }

    sort_bindings(&mut interface);

    Ok(interface)
}

pub fn from_compute(shader: &ShaderEntry) -> RenderResult<PipelineInterface>
{
    let mut interface = PipelineInterface::default();

    let (reflection, entry) = select_entry_point(
        shader,
        naga::ShaderStage::Compute,
    )?;

    merge_entry_point(&mut interface, reflection, entry)?;
    sort_bindings(&mut interface);

    Ok(interface)
}

fn sort_bindings(interface: &mut PipelineInterface)
{
    interface
        .bindings
        .sort_unstable_by_key(|binding|
        {
            (
            binding.location.group,
            binding.location.binding,
        )
        });
}
fn binding_entry(interface: &PipelineInterface, requirement: &BindingRequirement,) -> RenderResult<BindingEntry>
{
    let ty = binding_type(interface, requirement)?;

    Ok(BindingEntry
        {
            binding:    requirement.location.binding,
            visibility: requirement.visibility,
            ty,
            count: requirement.count,
        })
}
fn binding_type(interface: &PipelineInterface, requirement: &BindingRequirement,) -> RenderResult<wgpu::BindingType>
{
    match &requirement.kind
    {
        BindingKind::Buffer { ty, min_size } =>
        {
            Ok(wgpu::BindingType::Buffer
                {
                    ty:                 *ty,
                    has_dynamic_offset: false,
                    min_binding_size:   std::num::NonZeroU64::new(*min_size),
                })
        }

        BindingKind::Sampler { comparison } =>
        {
            let ty = if *comparison
            {
                wgpu::SamplerBindingType::Comparison
            }
            else
            {
                wgpu::SamplerBindingType::Filtering
            };

            Ok(wgpu::BindingType::Sampler(ty))
        }

        BindingKind::Texture
        {
            dimension,
            arrayed,
            class,
        } =>
        {
            let dimension = texture_dimension(
                *dimension,
                *arrayed,
            )?;

            texture_binding_type(
                interface,
                requirement,
                dimension,
                *class,
            )
        }
    }
}
fn texture_dimension(dimension: naga::ImageDimension, arrayed: bool,) -> RenderResult<wgpu::TextureViewDimension>
{
    use naga::ImageDimension as Dim;
    use wgpu::TextureViewDimension as View;

    match (dimension, arrayed)
    {
        (Dim::D1, false)   => Ok(View::D1),
        (Dim::D2, false)   => Ok(View::D2),
        (Dim::D2, true)    => Ok(View::D2Array),
        (Dim::D3, false)   => Ok(View::D3),
        (Dim::Cube, false) => Ok(View::Cube),
        (Dim::Cube, true)  => Ok(View::CubeArray),

        _ => Err(RenderError::new(
                "pipeline interface",
                "unsupported texture dimension",
            )),
    }
}
fn texture_binding_type(
    interface: &PipelineInterface,
    requirement: &BindingRequirement,
    dimension: wgpu::TextureViewDimension,
    class: naga::ImageClass,
) -> RenderResult<wgpu::BindingType>
{
    match class
    {
        naga::ImageClass::Sampled { kind, multi } =>
        {
            let sampled = interface
                .sampling()
                .iter()
                .any(|pair|
                {
                    &pair.image == &requirement.location
                });

            let sample_type = match kind
            {
                naga::ScalarKind::Float =>
                {
                    wgpu::TextureSampleType::Float
                    {
                        filterable: sampled && !multi,
                    }
                }

                naga::ScalarKind::Sint =>
                    wgpu::TextureSampleType::Sint,

                naga::ScalarKind::Uint =>
                    wgpu::TextureSampleType::Uint,

                _ => return Err(RenderError::new(
                        "pipeline interface",
                        "unsupported texture scalar kind",
                    )),
            };

            Ok(wgpu::BindingType::Texture
                {
                    sample_type,
                    view_dimension: dimension,
                    multisampled:   multi,
                })
        }

        naga::ImageClass::Depth { multi } =>
        {
            Ok(wgpu::BindingType::Texture
                {
                    sample_type:    wgpu::TextureSampleType::Depth,
                    view_dimension: dimension,
                    multisampled:   multi,
                })
        }

        naga::ImageClass::Storage { format, access } =>
        {
            Ok(wgpu::BindingType::StorageTexture
                {
                    access:         storage_texture_access(access)?,
                    format:         storage_texture_format(format)?,
                    view_dimension: dimension,
                })
        }

        _ => Err(RenderError::new(
                "pipeline interface",
                "unsupported texture class",
            )),
    }
}
fn storage_texture_access(access: naga::StorageAccess,) -> RenderResult<wgpu::StorageTextureAccess>
{
    use naga::StorageAccess as Access;
    use wgpu::StorageTextureAccess as TextureAccess;

    match access
    {
        Access::LOAD  => Ok(TextureAccess::ReadOnly),
        Access::STORE => Ok(TextureAccess::WriteOnly),

        access if access == (Access::LOAD | Access::STORE) =>
            Ok(TextureAccess::ReadWrite),

        access if access == (Access::LOAD | Access::STORE | Access::ATOMIC) =>
            Ok(TextureAccess::Atomic),

        _ => Err(RenderError::new(
                "pipeline interface",
                "unsupported storage texture access",
            )),
    }
}
fn storage_texture_format(format: naga::StorageFormat,) -> RenderResult<wgpu::TextureFormat>
{
    use naga::StorageFormat as Format;
    use wgpu::TextureFormat as TextureFormat;

    Ok(match format
        {
            Format::R8Unorm       => TextureFormat::R8Unorm,
            Format::R8Snorm       => TextureFormat::R8Snorm,
            Format::R8Uint        => TextureFormat::R8Uint,
            Format::R8Sint        => TextureFormat::R8Sint,
            Format::R16Uint       => TextureFormat::R16Uint,
            Format::R16Sint       => TextureFormat::R16Sint,
            Format::R16Float      => TextureFormat::R16Float,
            Format::Rg8Unorm      => TextureFormat::Rg8Unorm,
            Format::Rg8Snorm      => TextureFormat::Rg8Snorm,
            Format::Rg8Uint       => TextureFormat::Rg8Uint,
            Format::Rg8Sint       => TextureFormat::Rg8Sint,
            Format::R32Uint       => TextureFormat::R32Uint,
            Format::R32Sint       => TextureFormat::R32Sint,
            Format::R32Float      => TextureFormat::R32Float,
            Format::Rg16Uint      => TextureFormat::Rg16Uint,
            Format::Rg16Sint      => TextureFormat::Rg16Sint,
            Format::Rg16Float     => TextureFormat::Rg16Float,
            Format::Rgba8Unorm    => TextureFormat::Rgba8Unorm,
            Format::Rgba8Snorm    => TextureFormat::Rgba8Snorm,
            Format::Rgba8Uint     => TextureFormat::Rgba8Uint,
            Format::Rgba8Sint     => TextureFormat::Rgba8Sint,
            Format::Bgra8Unorm    => TextureFormat::Bgra8Unorm,
            Format::Rgb10a2Uint   => TextureFormat::Rgb10a2Uint,
            Format::Rgb10a2Unorm  => TextureFormat::Rgb10a2Unorm,
            Format::Rg11b10Ufloat => TextureFormat::Rg11b10Ufloat,
            Format::R64Uint       => TextureFormat::R64Uint,
            Format::Rg32Uint      => TextureFormat::Rg32Uint,
            Format::Rg32Sint      => TextureFormat::Rg32Sint,
            Format::Rg32Float     => TextureFormat::Rg32Float,
            Format::Rgba16Uint    => TextureFormat::Rgba16Uint,
            Format::Rgba16Sint    => TextureFormat::Rgba16Sint,
            Format::Rgba16Float   => TextureFormat::Rgba16Float,
            Format::Rgba32Uint    => TextureFormat::Rgba32Uint,
            Format::Rgba32Sint    => TextureFormat::Rgba32Sint,
            Format::Rgba32Float   => TextureFormat::Rgba32Float,
            Format::R16Unorm      => TextureFormat::R16Unorm,
            Format::R16Snorm      => TextureFormat::R16Snorm,
            Format::Rg16Unorm     => TextureFormat::Rg16Unorm,
            Format::Rg16Snorm     => TextureFormat::Rg16Snorm,
            Format::Rgba16Unorm   => TextureFormat::Rgba16Unorm,
            Format::Rgba16Snorm   => TextureFormat::Rgba16Snorm,
        })
}
pub fn generate_schema(interface: &PipelineInterface,) -> RenderResult<BindingSchema>
{
    let mut groups: Vec<GroupSchema> = Vec::new();

    for requirement in interface.bindings()
    {
        let index = requirement.location.group;
        let entry = binding_entry(interface, requirement)?;

        match groups.last_mut()
        {
            Some(group) if group.index == index =>
            {
                group.entries.push(entry);
            }

            _ =>
            {
                groups.push(GroupSchema
                    {
                        index,
                        entries: vec![entry],
                    });
            }
        }
    }

    Ok(BindingSchema
        {
            groups
        })
}
pub fn validate_schema(interface: &PipelineInterface, schema: &BindingSchema,) -> RenderResult<()>
{
    let schema = schema.normalized()?;

    for requirement in interface.bindings()
    {
        let entry = schema.entry(
            requirement.location.group,
            requirement.location.binding,
        )?;

        validate_entry(requirement, entry)?;
    }

    validate_sampling(interface, &schema)?;

    Ok(())
}
fn validate_entry(requirement: &BindingRequirement, entry: &BindingEntry,) -> RenderResult<()>
{
    if !entry.visibility.contains(requirement.visibility)
    {
        return Err(RenderError::new(
                "pipeline interface",
                "insufficient binding visibility",
            ));
    }

    if entry.count != requirement.count
    {
        return Err(RenderError::new(
                "pipeline interface",
                "incompatible binding array count",
            ));
    }

    validate_binding_type(
        &requirement.kind,
        &entry.ty,
    )
}
fn validate_binding_type(requirement: &BindingKind, provided: &wgpu::BindingType,) -> RenderResult<()>
{
    match (requirement, provided)
    {
        (
            BindingKind::Buffer { ty, min_size },
            wgpu::BindingType::Buffer
            {
                ty: provided_ty,
                min_binding_size,
                ..
            },
        ) if ty == provided_ty =>
        {
            if let Some(size) = min_binding_size
            {
                if size.get() < *min_size
                {
                    return Err(RenderError::new(
                            "pipeline interface",
                            "insufficient minimum binding size",
                        ));
                }
            }

            Ok(())
        }

        (
            BindingKind::Sampler { comparison },
            wgpu::BindingType::Sampler(ty),
        ) if *comparison
             == (*ty
             == wgpu::SamplerBindingType::Comparison) =>
        {
            Ok(())
        }

        (
            BindingKind::Texture
            {
                dimension,
                arrayed,
                class,
            },
            provided,
        ) =>
        {
            validate_texture_type(
                texture_dimension(*dimension, *arrayed)?,
                *class,
                provided,
            )
        }

        _ => Err(RenderError::new(
                "pipeline interface",
                "incompatible binding type",
            )),
    }
}
fn validate_texture_type(
    dimension: wgpu::TextureViewDimension,
    class: naga::ImageClass,
    provided: &wgpu::BindingType,
) -> RenderResult<()>
{
    let compatible = match (class, provided)
    {
        (
            naga::ImageClass::Sampled { kind, multi },
            wgpu::BindingType::Texture
            {
                sample_type,
                view_dimension,
                multisampled,
            },
        ) =>
        {
            dimension
            == *view_dimension
            && multi
            == *multisampled
            && validate_sample_type(kind, *sample_type)
        }

        (
            naga::ImageClass::Depth { multi },
            wgpu::BindingType::Texture
            {
                sample_type,
                view_dimension,
                multisampled,
            },
        ) =>
        {
            dimension
            == *view_dimension
            && multi
            == *multisampled
            && *sample_type
            == wgpu::TextureSampleType::Depth
        }

        (
            naga::ImageClass::Storage { format, access },
            wgpu::BindingType::StorageTexture
            {
                access: provided_access,
                format: provided_format,
                view_dimension,
            },
        ) =>
        {
            dimension
            == *view_dimension
            && storage_texture_format(format)?
            == *provided_format
            && storage_texture_access(access)?
            == *provided_access
        }

        _ => false,
    };

    if !compatible
    {
        return Err(RenderError::new(
                "pipeline interface",
                "incompatible texture binding type",
            ));
    }

    Ok(())
}
fn validate_sample_type(kind: naga::ScalarKind, sample_type: wgpu::TextureSampleType,) -> bool
{
    matches!(
        (kind, sample_type),

        (
            naga::ScalarKind::Float,
            wgpu::TextureSampleType::Float { .. },
        )
        |
        (
            naga::ScalarKind::Sint,
            wgpu::TextureSampleType::Sint,
        )
        |
        (
            naga::ScalarKind::Uint,
            wgpu::TextureSampleType::Uint,
        )
    )
}
fn validate_sampling(interface: &PipelineInterface, schema: &BindingSchema,) -> RenderResult<()>
{
    for pair in interface.sampling()
    {
        let image   = pair.image;
        let sampler = pair.sampler;

        let image = schema.entry(
            image.group,
            image.binding,
        )?;

        let sampler = schema.entry(
            sampler.group,
            sampler.binding,
        )?;

        validate_sampling_pair(
            &image.ty,
            &sampler.ty,
        )?;
    }

    Ok(())
}
fn validate_sampling_pair(image: &wgpu::BindingType, sampler: &wgpu::BindingType,) -> RenderResult<()>
{
    use wgpu::BindingType;
    use wgpu::SamplerBindingType;
    use wgpu::TextureSampleType;

    match (image, sampler)
    {
        (
            BindingType::Texture
            {
                sample_type: TextureSampleType::Float
                {
                    filterable: false,
                },
                ..
            },
            BindingType::Sampler(SamplerBindingType::Filtering),
        ) =>
        {
            Err(RenderError::new(
                    "pipeline interface",
                    "filtering sampler used with an unfilterable texture",
                ))
        }

        (
            BindingType::Texture
            {
                sample_type:
                    TextureSampleType::Sint
                    | TextureSampleType::Uint,
                ..
            },
            BindingType::Sampler(SamplerBindingType::Filtering),
        ) =>
        {
            Err(RenderError::new(
                    "pipeline interface",
                    "filtering sampler used with an integer texture",
                ))
        }

        _ => Ok(()),
    }
}
pub(crate) fn resolve_schema(interface: &PipelineInterface, mode: &SchemaMode,) -> RenderResult<BindingSchema>
{
    let schema = match mode
    {
        SchemaMode::Auto => generate_schema(interface)?,

        SchemaMode::Manual(schema) => schema.clone(),
    };

    validate_schema(interface, &schema)?;

    Ok(schema)
}

#[cfg(test)]
mod tests;
