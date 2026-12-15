use wgpu::naga;
use crate::backend::{RenderResult, RenderError, VertexLayout, ShaderEntry, shader::{ShaderReflection, ShaderEntryPoint, ShaderTypes, ShaderIo}};

fn vertex_format_type(format: wgpu::VertexFormat,) -> RenderResult<(naga::ScalarKind, u8)>
{
    use naga::ScalarKind::{Float, Sint, Uint};
    use wgpu::VertexFormat as F;

    let ty = match format
    {
        // Unsigned integers
        F::Uint8 | F::Uint16 | F::Uint32       => (Uint, 1),
        F::Uint8x2 | F::Uint16x2 | F::Uint32x2 => (Uint, 2),
        F::Uint32x3                            => (Uint, 3),
        F::Uint8x4 | F::Uint16x4 | F::Uint32x4 => (Uint, 4),

        // Signed integers
        F::Sint8 | F::Sint16 | F::Sint32       => (Sint, 1),
        F::Sint8x2 | F::Sint16x2 | F::Sint32x2 => (Sint, 2),
        F::Sint32x3                            => (Sint, 3),
        F::Sint8x4 | F::Sint16x4 | F::Sint32x4 => (Sint, 4),

        // Floating-point and normalized formats
        F::Float16
        | F::Float32
        | F::Unorm8
        | F::Snorm8
        | F::Unorm16
        | F::Snorm16 => (Float, 1),

        F::Float16x2
        | F::Float32x2
        | F::Unorm8x2
        | F::Snorm8x2
        | F::Unorm16x2
        | F::Snorm16x2 => (Float, 2),

        F::Float32x3 => (Float, 3),

        F::Float16x4
        | F::Float32x4
        | F::Unorm8x4
        | F::Snorm8x4
        | F::Unorm16x4
        | F::Snorm16x4
        | F::Unorm10_10_10_2
        | F::Unorm8x4Bgra => (Float, 4),

        _ => return Err(RenderError::new(
                "vertex layout",
                "unsupported vertex format",
            )),
    };

    Ok(ty)
}

fn shader_input_type(types: &ShaderTypes, input: &ShaderIo,) -> RenderResult<(naga::ScalarKind, u8)>
{
    match &types.get(input.ty).inner
    {
        naga::TypeInner::Scalar(scalar)
            if scalar.width == 4 =>
        {
            Ok((scalar.kind, 1))
        }

        naga::TypeInner::Vector { size, scalar }
            if scalar.width == 4 =>
        {
            Ok((scalar.kind, *size as u8))
        }

        _ => Err(RenderError::new(
                "vertex layout",
                "unsupported shader input type",
            )),
    }
}
fn validate_vertex_format(types: &ShaderTypes, input: &ShaderIo, format: wgpu::VertexFormat,) -> RenderResult<()>
{
    let (expected_kind, expected_components) = shader_input_type(types, input)?;
    let (provided_kind, provided_components) = vertex_format_type(format)?;

    // wgpu-core 30 compares scalar kinds only; drivers fill missing components.
    if expected_kind != provided_kind
        
    {
        return Err(RenderError::new(
                "vertex layout",
                format!(
                "incompatible vertex format: expected {:?} with {} \
                 components, provided {:?}",
                expected_kind,
                expected_components,
                format,
            ),
            ));
    }

    Ok(())
}
fn validate_layout(layout: &VertexLayout, limits: &wgpu::Limits,) -> RenderResult<()>
{
    if layout.stride > limits.max_vertex_buffer_array_stride as u64
    {
        return Err(RenderError::new(
                "vertex layout",
                "vertex stride exceeds device limits",
            ));
    }

    if layout.stride % wgpu::VERTEX_ALIGNMENT != 0
    {
        return Err(RenderError::new(
                "vertex layout",
                "invalid vertex stride alignment",
            ));
    }

    for attribute in &layout.attributes
    {
        validate_attribute(
            attribute,
            layout.stride,
            limits,
        )?;
    }

    Ok(())
}
fn validate_attribute(attribute: &wgpu::VertexAttribute, stride: u64, limits: &wgpu::Limits,) -> RenderResult<()>
{
    if attribute.shader_location >= limits.max_vertex_attributes
    {
        return Err(RenderError::new(
                "vertex layout",
                "shader location exceeds device limits",
            ));
    }

    let size      = attribute.format.size();
    let alignment = size.min(4);

    if attribute.offset % alignment != 0
    {
        return Err(RenderError::new(
                "vertex layout",
                "invalid vertex attribute alignment",
            ));
    }

    let end = attribute
        .offset
        .checked_add(size)
        .ok_or_else(|| RenderError::new(
            "vertex layout",
            "vertex attribute offset overflow",
        ))?;

    let max_end = if stride == 0
    {
        limits.max_vertex_buffer_array_stride as u64
    }
    else
    {
        stride
    };

    if end > max_end
    {
        return Err(RenderError::new(
                "vertex layout",
                "vertex attribute exceeds layout bounds",
            ));
    }

    Ok(())
}
fn validate_vertex_inputs(
    reflection: &ShaderReflection,
    entry: &ShaderEntryPoint,
    layouts: &[Option<VertexLayout>],
) -> RenderResult<()>
{
    for input in &entry.inputs
    {
        let location = match input.binding
        {
            naga::Binding::Location { location, .. } => location,
            naga::Binding::BuiltIn(_)                => continue,
        };

        let attribute = layouts
            .iter()
            .flatten()
            .flat_map(|layout| layout.attributes.iter())
            .find(|attribute| attribute.shader_location == location)
            .ok_or_else(|| RenderError::new(
                "vertex layout",
                format!(
                    "missing vertex attribute at location {}",
                    location,
                ),
            ))?;

        validate_vertex_format(
            reflection.types(),
            input,
            attribute.format,
        )?;
    }

    Ok(())
}
pub fn validate_vertex_layouts(
    vertex: &ShaderEntry,
    layouts: &[Option<VertexLayout>],
    limits: &wgpu::Limits,
) -> RenderResult<()>
{
    let (reflection, entry) = super::interface::select_entry_point(
        vertex,
        naga::ShaderStage::Vertex,
    )?;

    if layouts.len() > limits.max_vertex_buffers as usize
    {
        return Err(RenderError::new(
                "vertex layout",
                "vertex buffer count exceeds device limits",
            ));
    }

    let mut locations = std::collections::HashSet::new();

    for layout in layouts.iter().flatten()
    {
        validate_layout(layout, limits)?;

        for attribute in &layout.attributes
        {
            if !locations.insert(attribute.shader_location)
            {
                return Err(RenderError::new(
                        "vertex layout",
                        format!(
                        "duplicate vertex attribute at location {}",
                        attribute.shader_location,
                    ),
                    ));
            }
        }
    }

    validate_vertex_inputs(reflection, entry, layouts)?;

    Ok(())
}
