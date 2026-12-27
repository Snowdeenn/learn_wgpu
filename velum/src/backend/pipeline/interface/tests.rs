use super::*;
use std::num::{NonZeroU32, NonZeroU64};

fn uniform(size: u64) -> BindingKind
{
    BindingKind::Buffer
    {
        ty:       wgpu::BufferBindingType::Uniform,
        min_size: size,
    }
}

fn requirement(kind: BindingKind) -> BindingRequirement
{
    BindingRequirement
    {
        location: naga::ResourceBinding
        {
            group:   0,
            binding: 1,
        },
        visibility: wgpu::ShaderStages::VERTEX,
        kind,
        count: None,
    }
}

fn texture(sample_type: wgpu::TextureSampleType) -> wgpu::BindingType
{
    wgpu::BindingType::Texture
    {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled:   false,
    }
}

fn shader(source: &str) -> crate::backend::shader::Shader
{
    let (device, queue) = wgpu::Device::noop(&Default::default());
    let context         = crate::backend::context::from_raw(device, queue);
    crate::backend::shader::from_wgsl(&context, None, source).unwrap()
}

#[test]
fn render_selects_used_bindings_merges_stages_and_sorts()
{
    let shader = shader(
        r#"
        @group(2) @binding(3) var<uniform> common_data: vec4f;
        @group(0) @binding(4) var<uniform> vertex_only: vec4f;
        @group(0) @binding(0) var<uniform> unused: vec4f;
        @vertex fn vs() -> @builtin(position) vec4f { return common_data + vertex_only; }
        @fragment fn fs() -> @location(0) vec4f { return common_data; }
    "#,
    );
    let vertex    = ShaderEntry::new(shader.clone(), "vs");
    let fragment  = ShaderEntry::new(shader, "fs");
    let interface = from_render(&vertex, Some(&fragment)).unwrap();
    assert_eq!(interface.bindings().len(), 2);
    assert_eq!(
        interface.bindings()[0].location,
        naga::ResourceBinding {
            group: 0,
            binding: 4
        }
    );
    assert_eq!(
        interface.binding(2, 3).unwrap().visibility,
        wgpu::ShaderStages::VERTEX_FRAGMENT
    );
    assert_eq!(interface.binding(2, 3).unwrap().kind, uniform(16));
    assert!(interface.binding(0, 0).is_none());
    let vertex_only = from_render(&vertex, None).unwrap();
    assert_eq!(
        vertex_only.binding(2, 3).unwrap().visibility,
        wgpu::ShaderStages::VERTEX
    );
    validate_schema(&interface, &generate_schema(&interface).unwrap()).unwrap();
    assert!(from_compute(&vertex).is_err());
    assert!(from_render(&fragment, None).is_err());
    assert!(from_render(&vertex, Some(&vertex)).is_err());
}

#[test]
fn compute_reflects_storage_access_and_only_selected_entry()
{
    let shader = shader(
        r#"
        @group(1) @binding(2) var<storage, read> input: array<u32>;
        @group(0) @binding(7) var<storage, read_write> output: array<u32>;
        @compute @workgroup_size(1) fn main() { output[0] = input[0]; }
        @compute @workgroup_size(1) fn empty() {}
    "#,
    );
    let interface = from_compute(&ShaderEntry::new(shader.clone(), "main")).unwrap();
    assert_eq!(interface.bindings().len(), 2);
    for (group, binding, read_only) in [(0, 7, false), (1, 2, true)]
    {
        assert_eq!(
            interface.binding(group, binding).unwrap().kind,
            BindingKind::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                min_size: 4
            }
        );
        assert_eq!(
            interface.binding(group, binding).unwrap().visibility,
            wgpu::ShaderStages::COMPUTE
        );
    }
    let empty = from_compute(&ShaderEntry::new(shader.clone(), "empty")).unwrap();
    assert!(empty.bindings().is_empty());
    assert!(generate_schema(&empty).unwrap().groups.is_empty());
    assert!(from_compute(&ShaderEntry::new(shader, "missing")).is_err());
}

#[test]
fn sampling_reflection_generates_filterable_texture_and_validates_pairs()
{
    let shader = shader(
        r#"
        @group(0) @binding(0) var image: texture_2d<f32>;
        @group(0) @binding(1) var sampling: sampler;
        @fragment fn fs() -> @location(0) vec4f { return textureSample(image, sampling, vec2f(0.5)); }
    "#,
    );
    let entry = shader
        .reflection()
        .entry_point("fs", naga::ShaderStage::Fragment)
        .unwrap();
    let mut interface = PipelineInterface::default();
    merge_entry_point(&mut interface, shader.reflection(), entry).unwrap();
    merge_entry_point(&mut interface, shader.reflection(), entry).unwrap();
    assert_eq!(interface.bindings().len(), 2);
    assert_eq!(interface.sampling().len(), 1);
    let mut schema = generate_schema(&interface).unwrap();
    validate_schema(&interface, &schema).unwrap();
    let image = schema.groups[0]
        .entries
        .iter_mut()
        .find(|e| e.binding == 0)
        .unwrap();
    assert_eq!(
        image.ty,
        texture(wgpu::TextureSampleType::Float { filterable: true })
    );
    image.ty = texture(wgpu::TextureSampleType::Float
        {
            filterable: false
        });
    assert!(validate_schema(&interface, &schema).is_err());
    schema.groups[0]
        .entries
        .iter_mut()
        .find(|e| e.binding == 1)
        .unwrap()
        .ty = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering);
    validate_schema(&interface, &schema).unwrap();
    schema.groups[0].entries.retain(|e| e.binding != 1);
    assert!(validate_schema(&interface, &schema).is_err());
}

#[test]
fn merge_combines_visibility_and_maximum_size_without_accepting_conflicts()
{
    for size in [8, 16, 32]
    {
        let mut existing = requirement(uniform(16));
        let mut incoming = requirement(uniform(size));
        incoming.visibility = wgpu::ShaderStages::FRAGMENT;
        merge_binding(&mut existing, incoming).unwrap();
        assert_eq!(existing.kind, uniform(16.max(size)));
        assert_eq!(existing.visibility, wgpu::ShaderStages::VERTEX_FRAGMENT);
    }
    for conflict in 0..3
    {
        let mut existing = requirement(uniform(16));
        let mut incoming = existing.clone();
        match conflict
        {
            0 => incoming.location.binding += 1,
            1 => incoming.count = NonZeroU32::new(2),
            _ => incoming.kind = BindingKind::Sampler
            {
                comparison: false
            },
        }
        assert!(merge_binding(&mut existing, incoming).is_err());
        assert_eq!(existing.kind, uniform(16));
        assert_eq!(existing.visibility, wgpu::ShaderStages::VERTEX);
    }
    for comparison in [false, true]
    {
        let mut kind = BindingKind::Sampler
        {
            comparison
        };
        merge_binding_kind(&mut kind, BindingKind::Sampler
            {
                comparison
            })
            .unwrap();
        assert!(
            merge_binding_kind(
                &mut kind,
                BindingKind::Sampler {
                    comparison: !comparison
                }
            )
            .is_err()
        );
    }
}

#[test]
fn schema_preserves_groups_counts_and_checks_visibility_and_size()
{
    let mut first = requirement(uniform(16));
    first.count = NonZeroU32::new(3);
    let mut second = requirement(BindingKind::Sampler
        {
            comparison: true
        });
    second.location.group = 2;
    let interface = PipelineInterface
    {
        bindings: vec![first, second],
        sampling: vec![],
    };
    let schema = generate_schema(&interface).unwrap();
    assert_eq!(
        schema.groups.iter().map(|g| g.index).collect::<Vec<_>>(),
        vec![0, 2]
    );
    assert_eq!(schema.groups[0].entries[0].count, NonZeroU32::new(3));
    assert_eq!(
        schema.groups[1].entries[0].ty,
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)
    );
    validate_schema(&interface, &schema).unwrap();
    for case in 0..6
    {
        let mut invalid = schema.clone();
        match case
        {
            0 => invalid.groups[0].entries[0].visibility = wgpu::ShaderStages::FRAGMENT,
            1 => invalid.groups[0].entries[0].count = None,
            2 =>
            {
                invalid.groups[0].entries[0].ty = wgpu::BindingType::Buffer
                {
                    ty:                 wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size:   NonZeroU64::new(8),
                }
            }
            3 =>
            {
                invalid.groups.remove(0);
            }
            4 => invalid.groups.push(schema.groups[0].clone()),
            _ => invalid.groups[0].entries.push(schema.groups[0].entries[0]),
        }
        assert!(
            validate_schema(&interface, &invalid).is_err(),
            "case {case}"
        );
    }
    let mut broader = schema.clone();
    broader.groups.reverse();
    for group in &mut broader.groups
    {
        for entry in &mut group.entries
        {
            entry.visibility = wgpu::ShaderStages::all();
        }
    }
    validate_schema(&interface, &broader).unwrap();
    for size in [None, NonZeroU64::new(16), NonZeroU64::new(32)]
    {
        validate_binding_type(
            &uniform(16),
            &wgpu::BindingType::Buffer
            {
                ty:                 wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size:   size,
            },
        )
            .unwrap();
    }
}

#[test]
fn texture_dimensions_accept_only_supported_array_combinations()
{
    use naga::ImageDimension::*;
    use wgpu::TextureViewDimension as V;
    for (dim, arrayed, expected) in [
        (D1, false, V::D1),
        (D2, false, V::D2),
        (D2, true, V::D2Array),
        (D3, false, V::D3),
        (Cube, false, V::Cube),
        (Cube, true, V::CubeArray),
    ]
    {
        assert_eq!(texture_dimension(dim, arrayed).unwrap(), expected);
    }
    assert!(texture_dimension(D1, true).is_err());
    assert!(texture_dimension(D3, true).is_err());
}

#[test]
fn sampled_texture_types_filtering_and_validation()
{
    use naga::ScalarKind as K;
    use wgpu::TextureSampleType as S;
    for kind in [K::Float, K::Sint, K::Uint, K::Bool]
    {
        for multi in [false, true]
        {
            for sampled in [false, true]
            {
                let req = requirement(BindingKind::Texture
                    {
                        dimension: naga::ImageDimension::D2,
                        arrayed:   false,
                        class: naga::ImageClass::Sampled
                        {
                            kind,
                            multi
                        },
                    });
                let interface = PipelineInterface
                {
                    bindings: vec![req.clone()],
                    sampling: if sampled
                    {
                        vec![SamplingPair {
                            image: req.location,
                            sampler: naga::ResourceBinding {
                                group: 1,
                                binding: 0,
                            },
                        }]
                    }
                    else
                    {
                        vec![]
                    },
                };
                let result = binding_type(&interface, &req);
                if kind == K::Bool
                {
                    assert!(result.is_err());
                    continue;
                }
                let expected = match kind
                {
                    K::Float => S::Float
                    {
                        filterable: sampled && !multi,
                    },
                    K::Sint => S::Sint,
                    _       => S::Uint,
                };
                let actual = result.unwrap();
                assert_eq!(
                    actual,
                    wgpu::BindingType::Texture {
                        sample_type: expected,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: multi
                    }
                );
                validate_binding_type(&req.kind, &actual).unwrap();
                assert!(
                    validate_binding_type(
                        &req.kind,
                        &wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
                    )
                    .is_err()
                );
            }
        }
    }
    for kind in [K::Float, K::Sint, K::Uint, K::Bool]
    {
        for sample in [
            S::Float
        {
            filterable: false
        },
            S::Float
        {
            filterable: true
        },
            S::Sint,
            S::Uint,
            S::Depth,
        ]
        {
            assert_eq!(
                validate_sample_type(kind, sample),
                matches!(
                    (kind, sample),
                    (K::Float, S::Float { .. }) | (K::Sint, S::Sint) | (K::Uint, S::Uint)
                )
            );
        }
    }
}

#[test]
fn depth_and_storage_texture_validation_rejects_mismatched_properties()
{
    use wgpu::TextureViewDimension as V;
    for multi in [false, true]
    {
        let class = naga::ImageClass::Depth
        {
            multi
        };
        let valid = wgpu::BindingType::Texture
        {
            sample_type:    wgpu::TextureSampleType::Depth,
            view_dimension: V::D2,
            multisampled:   multi,
        };
        let req = requirement(BindingKind::Texture
            {
                dimension: naga::ImageDimension::D2,
                arrayed:   false,
                class,
            });
        assert_eq!(
            binding_type(&PipelineInterface::default(), &req).unwrap(),
            valid
        );
        validate_texture_type(V::D2, class, &valid).unwrap();
        assert!(validate_texture_type(V::Cube, class, &valid).is_err());
        assert!(
            validate_texture_type(V::D2, naga::ImageClass::Depth { multi: !multi }, &valid)
                .is_err()
        );
        assert!(
            validate_texture_type(
                V::D2,
                class,
                &texture(wgpu::TextureSampleType::Float { filterable: true })
            )
            .is_err()
        );
    }
    use naga::StorageAccess as A;
    for (access, expected) in [
        (A::LOAD, wgpu::StorageTextureAccess::ReadOnly),
        (A::STORE, wgpu::StorageTextureAccess::WriteOnly),
        (A::LOAD | A::STORE, wgpu::StorageTextureAccess::ReadWrite),
        (A::all(), wgpu::StorageTextureAccess::Atomic),
    ]
    {
        assert_eq!(storage_texture_access(access).unwrap(), expected);
        let class = naga::ImageClass::Storage
        {
            format: naga::StorageFormat::R32Uint,
            access,
        };
        let req = requirement(BindingKind::Texture
            {
                dimension: naga::ImageDimension::D2,
                arrayed:   false,
                class,
            });
        let valid = wgpu::BindingType::StorageTexture
        {
            access:         expected,
            format:         wgpu::TextureFormat::R32Uint,
            view_dimension: V::D2,
        };
        assert_eq!(
            binding_type(&PipelineInterface::default(), &req).unwrap(),
            valid
        );
        validate_texture_type(V::D2, class, &valid).unwrap();
        for invalid in [
            wgpu::BindingType::StorageTexture
        {
            access:         expected,
            format:         wgpu::TextureFormat::R32Float,
            view_dimension: V::D2,
        },
            wgpu::BindingType::StorageTexture
        {
            access:         expected,
            format:         wgpu::TextureFormat::R32Uint,
            view_dimension: V::D3,
        },
            texture(wgpu::TextureSampleType::Uint),
        ]
        {
            assert!(validate_texture_type(V::D2, class, &invalid).is_err());
        }
    }
    for access in [
        A::empty(),
        A::ATOMIC,
        A::LOAD | A::ATOMIC,
        A::STORE | A::ATOMIC,
    ]
    {
        assert!(storage_texture_access(access).is_err());
    }
}

#[test]
fn sampling_compatibility_distinguishes_filtering_and_integer_textures()
{
    use wgpu::{SamplerBindingType as B, TextureSampleType as S};
    for sample in [
        S::Float
    {
        filterable: false
    },
        S::Float
    {
        filterable: true
    },
        S::Sint,
        S::Uint,
        S::Depth,
    ]
    {
        for sampler in [B::Filtering, B::NonFiltering, B::Comparison]
        {
            let rejected = sampler
                           == B::Filtering
                           && matches!(sample, S::Float { filterable: false } | S::Sint | S::Uint);
            assert_eq!(
                validate_sampling_pair(&texture(sample), &wgpu::BindingType::Sampler(sampler))
                    .is_err(),
                rejected
            );
        }
    }
}

#[test]
fn binding_requirements_unwrap_arrays_and_reject_unsupported_types()
{
    let mut module = naga::Module::default();
    let scalar = module
        .types
        .insert(
        naga::Type
        {
            name: None,
            inner: naga::TypeInner::Scalar(naga::Scalar
                {
                    kind:  naga::ScalarKind::Uint,
                    width: 4,
                }),
        },
        naga::Span::UNDEFINED,
    );
    let sampler = module
        .types
        .insert(
        naga::Type
        {
            name: None,
            inner: naga::TypeInner::Sampler
            {
                comparison: true
            },
        },
        naga::Span::UNDEFINED,
    );
    let array = module
        .types
        .insert(
        naga::Type
        {
            name: None,
            inner: naga::TypeInner::BindingArray
            {
                base: sampler,
                size: naga::ArraySize::Constant(NonZeroU32::new(4).unwrap()),
            },
        },
        naga::Span::UNDEFINED,
    );
    let dynamic = module
        .types
        .insert(
        naga::Type
        {
            name: None,
            inner: naga::TypeInner::BindingArray
            {
                base: sampler,
                size: naga::ArraySize::Dynamic,
            },
        },
        naga::Span::UNDEFINED,
    );
    let mut layouts = naga::proc::Layouter::default();
    layouts.update(module.to_ctx()).unwrap();
    let types = ShaderTypes
    {
        types: module.types,
        layouts,
    };
    let mut binding = ShaderBinding
    {
        name: None,
        location: naga::ResourceBinding
        {
            group:   3,
            binding: 2,
        },
        space: naga::AddressSpace::Handle,
        ty:    array,
    };
    let req = binding_requirement(&types, &binding, naga::ShaderStage::Fragment).unwrap();
    assert_eq!(req.location, binding.location);
    assert_eq!(req.count, NonZeroU32::new(4));
    assert_eq!(req.visibility, wgpu::ShaderStages::FRAGMENT);
    assert_eq!(req.kind, BindingKind::Sampler { comparison: true });
    binding.ty = dynamic;
    assert!(binding_requirement(&types, &binding, naga::ShaderStage::Fragment).is_err());
    binding.ty = scalar;
    assert!(binding_requirement(&types, &binding, naga::ShaderStage::Fragment).is_err());
    assert!(binding_kind(&types, scalar, naga::AddressSpace::Private).is_err());
    for access in [
        naga::StorageAccess::LOAD,
        naga::StorageAccess::STORE,
        naga::StorageAccess::ATOMIC,
    ]
    {
        assert_eq!(
            binding_kind(&types, scalar, naga::AddressSpace::Storage { access }).unwrap(),
            BindingKind::Buffer {
                ty: wgpu::BufferBindingType::Storage {
                    read_only: access == naga::StorageAccess::LOAD
                },
                min_size: 4
            }
        );
    }
}

#[test]
fn missing_binding_declarations_are_reported()
{
    let shader = shader("@compute @workgroup_size(1) fn main() {}");
    let mut entry = shader
        .reflection()
        .entry_point("main", naga::ShaderStage::Compute)
        .unwrap()
        .clone();
    entry
        .usage
        .push(crate::backend::shader::BindingUsage
        {
            location: naga::ResourceBinding
            {
                group:   9,
                binding: 9,
            },
            usage: naga::valid::GlobalUse::READ,
        });
    assert!(
        merge_entry_point(
            &mut PipelineInterface::default(),
            shader.reflection(),
            &entry
        )
        .is_err()
    );
}

#[test]
fn all_storage_formats_map_to_the_corresponding_gpu_format()
{
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R8Unorm).unwrap(),
        wgpu::TextureFormat::R8Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R8Snorm).unwrap(),
        wgpu::TextureFormat::R8Snorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R8Uint).unwrap(),
        wgpu::TextureFormat::R8Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R8Sint).unwrap(),
        wgpu::TextureFormat::R8Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R16Uint).unwrap(),
        wgpu::TextureFormat::R16Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R16Sint).unwrap(),
        wgpu::TextureFormat::R16Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R16Float).unwrap(),
        wgpu::TextureFormat::R16Float
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg8Unorm).unwrap(),
        wgpu::TextureFormat::Rg8Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg8Snorm).unwrap(),
        wgpu::TextureFormat::Rg8Snorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg8Uint).unwrap(),
        wgpu::TextureFormat::Rg8Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg8Sint).unwrap(),
        wgpu::TextureFormat::Rg8Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R32Uint).unwrap(),
        wgpu::TextureFormat::R32Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R32Sint).unwrap(),
        wgpu::TextureFormat::R32Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R32Float).unwrap(),
        wgpu::TextureFormat::R32Float
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg16Uint).unwrap(),
        wgpu::TextureFormat::Rg16Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg16Sint).unwrap(),
        wgpu::TextureFormat::Rg16Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg16Float).unwrap(),
        wgpu::TextureFormat::Rg16Float
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba8Unorm).unwrap(),
        wgpu::TextureFormat::Rgba8Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba8Snorm).unwrap(),
        wgpu::TextureFormat::Rgba8Snorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba8Uint).unwrap(),
        wgpu::TextureFormat::Rgba8Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba8Sint).unwrap(),
        wgpu::TextureFormat::Rgba8Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Bgra8Unorm).unwrap(),
        wgpu::TextureFormat::Bgra8Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgb10a2Uint).unwrap(),
        wgpu::TextureFormat::Rgb10a2Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgb10a2Unorm).unwrap(),
        wgpu::TextureFormat::Rgb10a2Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg11b10Ufloat).unwrap(),
        wgpu::TextureFormat::Rg11b10Ufloat
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R64Uint).unwrap(),
        wgpu::TextureFormat::R64Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg32Uint).unwrap(),
        wgpu::TextureFormat::Rg32Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg32Sint).unwrap(),
        wgpu::TextureFormat::Rg32Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg32Float).unwrap(),
        wgpu::TextureFormat::Rg32Float
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba16Uint).unwrap(),
        wgpu::TextureFormat::Rgba16Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba16Sint).unwrap(),
        wgpu::TextureFormat::Rgba16Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba16Float).unwrap(),
        wgpu::TextureFormat::Rgba16Float
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba32Uint).unwrap(),
        wgpu::TextureFormat::Rgba32Uint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba32Sint).unwrap(),
        wgpu::TextureFormat::Rgba32Sint
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba32Float).unwrap(),
        wgpu::TextureFormat::Rgba32Float
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R16Unorm).unwrap(),
        wgpu::TextureFormat::R16Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::R16Snorm).unwrap(),
        wgpu::TextureFormat::R16Snorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg16Unorm).unwrap(),
        wgpu::TextureFormat::Rg16Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rg16Snorm).unwrap(),
        wgpu::TextureFormat::Rg16Snorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba16Unorm).unwrap(),
        wgpu::TextureFormat::Rgba16Unorm
    );
    assert_eq!(
        storage_texture_format(naga::StorageFormat::Rgba16Snorm).unwrap(),
        wgpu::TextureFormat::Rgba16Snorm
    );
}
