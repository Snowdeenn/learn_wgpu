use wgpu::naga;
use crate::backend::{shader::{ShaderIo, ShaderTypes}, RenderError, RenderResult, ShaderEntry};

fn io_types_match(output: &naga::TypeInner, input: &naga::TypeInner) -> bool
{
    use naga::TypeInner;

    match (output, input)
    {
        (
            TypeInner::Scalar(a),
            TypeInner::Scalar(b),
        ) => a.kind == b.kind && b.width <= a.width,

        (
            TypeInner::Vector {
                size: a_size,
                scalar: a_scalar,
            },
            TypeInner::Vector {
                size: b_size,
                scalar: b_scalar,
            },
        ) =>
        {
            b_size
            <= a_size
            && a_scalar.kind
            == b_scalar.kind
            && b_scalar.width
            <= a_scalar.width
        }

        (TypeInner::Vector { scalar, .. }, TypeInner::Scalar(input)) =>
            scalar.kind == input.kind && input.width <= scalar.width,

        _ => false,
    }
}
fn validate_io_type(
    output_types: &ShaderTypes,
    output: &ShaderIo,
    input_types: &ShaderTypes,
    input: &ShaderIo,
    location: u32,
) -> RenderResult<()>
{
    let output_ty = &output_types.get(output.ty).inner;
    let input_ty  = &input_types.get(input.ty).inner;

    if !io_types_match(output_ty, input_ty)
    {
        return Err(RenderError::new(
                "pipeline io",
                format!(
                "incompatible types at location {}: \
                 vertex outputs {:?}, fragment expects {:?}",
                location,
                output_ty,
                input_ty,
            ),
            ));
    }

    Ok(())
}
fn validate_interpolation(output: &ShaderIo, input: &ShaderIo, location: u32,) -> RenderResult<()>
{
    let (
        naga::Binding::Location {
            interpolation: output_interpolation,
            sampling: output_sampling,
            ..
        },
        naga::Binding::Location {
            interpolation: input_interpolation,
            sampling: input_sampling,
            ..
        },
    ) = (&output.binding, &input.binding)
    else
    {
        return Err(RenderError::new(
                "pipeline io",
                "expected location bindings",
            ));
    };

    if output_interpolation != input_interpolation
    {
        return Err(RenderError::new(
                "pipeline io",
                format!(
                "interpolation mismatch at location {}",
                location,
            ),
            ));
    }

    if output_sampling != input_sampling
    {
        return Err(RenderError::new(
                "pipeline io",
                format!(
                "interpolation sampling mismatch at location {}",
                location,
            ),
            ));
    }

    Ok(())
}
fn validate_io_pair(
    output_types: &ShaderTypes,
    output: &ShaderIo,
    input_types: &ShaderTypes,
    input: &ShaderIo,
    location: u32,
) -> RenderResult<()>
{
    validate_io_type(
        output_types,
        output,
        input_types,
        input,
        location,
    )?;

    validate_interpolation(
        output,
        input,
        location,
    )?;

    Ok(())
}
fn validate_stage_io(
    output_types: &ShaderTypes,
    outputs: &[ShaderIo],
    input_types: &ShaderTypes,
    inputs: &[ShaderIo],
) -> RenderResult<()>
{
    for input in inputs
    {
        let location = match input.binding
        {
            naga::Binding::Location { location, .. } => location,
            naga::Binding::BuiltIn(_)                => continue,
        };

        let output = outputs
            .iter()
            .find(|output|
            {
                matches!(
                    output.binding,
                    naga::Binding::Location {
                        location: output_location,
                        ..
                    } if output_location == location
                )
            })
            .ok_or_else(|| RenderError::new(
                "pipeline io",
                format!(
                    "missing stage output at location {}",
                    location,
                ),
            ))?;

        validate_io_pair(
            output_types,
            output,
            input_types,
            input,
            location,
        )?;
    }

    Ok(())
}
pub fn validate_stage_interfaces(vertex: &ShaderEntry, fragment: Option<&ShaderEntry>,) -> RenderResult<()>
{
    let Some(fragment) = fragment else
    {
        return Ok(());
    };

    let (vertex_reflection, vertex_entry) =
        super::interface::select_entry_point(
        vertex,
        naga::ShaderStage::Vertex,
    )?;

    let (fragment_reflection, fragment_entry) =
        super::interface::select_entry_point(
        fragment,
        naga::ShaderStage::Fragment,
    )?;

    validate_stage_io(
        vertex_reflection.types(),
        &vertex_entry.output,
        fragment_reflection.types(),
        &fragment_entry.inputs,
    )
}
fn color_target_kind(format: wgpu::TextureFormat,) -> RenderResult<naga::ScalarKind>
{
    use naga::ScalarKind;
    use wgpu::TextureSampleType;

    match format.sample_type(None, None)
    {
        Some(TextureSampleType::Float { .. }) =>
        {
            Ok(ScalarKind::Float)
        }

        Some(TextureSampleType::Uint) =>
        {
            Ok(ScalarKind::Uint)
        }

        Some(TextureSampleType::Sint) =>
        {
            Ok(ScalarKind::Sint)
        }

        _ => Err(RenderError::new(
                "pipeline io",
                format!(
                "unsupported color target format {:?}",
                format,
            ),
            )),
    }
}
fn fragment_output_kind(types: &ShaderTypes, output: &ShaderIo,) -> RenderResult<naga::ScalarKind>
{
    match &types.get(output.ty).inner
    {
        naga::TypeInner::Scalar(scalar) =>
        {
            Ok(scalar.kind)
        }

        naga::TypeInner::Vector { scalar, .. } =>
        {
            Ok(scalar.kind)
        }

        _ => Err(RenderError::new(
                "pipeline io",
                "unsupported fragment output type",
            )),
    }
}
fn validate_color_target(
    types: &ShaderTypes,
    output: &ShaderIo,
    target: &wgpu::ColorTargetState,
    location: u32,
) -> RenderResult<()>
{
    let output_kind = fragment_output_kind(types, output)?;
    let target_kind = color_target_kind(target.format)?;

    let (components, width) = match &types.get(output.ty).inner
    {
        naga::TypeInner::Scalar(s) => (1, s.width),
        naga::TypeInner::Vector { size, scalar } => (*size as u8, scalar.width),
        _ => unreachable!(),
    };

    if output_kind != target_kind
        || components < target.format.components()
        || width      < 4
    {
        return Err(RenderError::new(
                "pipeline io",
                format!(
                "incompatible fragment output at location {}: \
                 shader outputs {:?}, target {:?} expects {:?}",
                location,
                output_kind,
                target.format,
                target_kind,
            ),
            ));
    }

    Ok(())
}
fn validate_color_targets(
    types: &ShaderTypes,
    outputs: &[ShaderIo],
    targets: &[Option<wgpu::ColorTargetState>],
    limits: &wgpu::Limits,
) -> RenderResult<()>
{
    if targets.len() > limits.max_color_attachments as usize
    {
        return Err(RenderError::new(
                "pipeline io",
                "color target count exceeds device limits",
            ));
    }

    for output in outputs
    {
        let location = match output.binding
        {
            naga::Binding::Location { location, .. } => location,
            naga::Binding::BuiltIn(_)                => continue,
        };

        let Some(target) = targets
            .get(location as usize)
            .and_then(Option::as_ref)
        else
        {
            continue;
        };

        validate_color_target(
            types,
            output,
            target,
            location,
        )?;
    }
    Ok(())
}
fn validate_depth_output(outputs: &[ShaderIo], depth_stencil: Option<&wgpu::DepthStencilState>,) -> RenderResult<()>
{
    let writes_depth = outputs
        .iter()
        .any(|output|
        {
            matches!(
            output.binding,
            naga::Binding::BuiltIn(naga::BuiltIn::FragDepth)
        )
        });

    if !writes_depth
    {
        return Ok(());
    }

    let depth_stencil = depth_stencil.ok_or_else(||
        {
            RenderError::new(
                "pipeline io",
                "fragment shader outputs depth without a depth attachment",
            )
        })?;

    if !depth_stencil.format.has_depth_aspect()
    {
        return Err(RenderError::new(
                "pipeline io",
                "fragment depth output requires a depth format",
            ));
    }

    Ok(())
}
pub fn validate_fragment_outputs(
    fragment: Option<&ShaderEntry>,
    targets: &[Option<wgpu::ColorTargetState>],
    depth_stencil: Option<&wgpu::DepthStencilState>,
    limits: &wgpu::Limits,
) -> RenderResult<()>
{
    let Some(fragment) = fragment else
    {
        if targets.iter().any(Option::is_some)
        {
            return Err(RenderError::new(
                    "pipeline io",
                    "color targets require a fragment shader",
                ));
        }

        return Ok(());
    };

    let (reflection, entry) = super::interface::select_entry_point(
        fragment,
        naga::ShaderStage::Fragment,
    )?;

    validate_color_targets(reflection.types(), &entry.output, targets, limits)?;
    validate_depth_output(&entry.output, depth_stencil,)?;

    Ok(())
}
