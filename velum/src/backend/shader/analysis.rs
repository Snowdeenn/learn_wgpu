use crate::profile_scope;

use super::{naga, ShaderError};

#[derive(Debug)]
pub struct ShaderAnalysis
{
    pub module: naga::Module,
    pub info:   naga::valid::ModuleInfo,
}

pub(super) fn analyze(source: &str, capabilities: naga::valid::Capabilities) -> Result<ShaderAnalysis, ShaderError>
{
    let _scope = profile_scope!("shader.analyze");
    let module = naga::front::wgsl::parse_str(source)?;
    let info   = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), capabilities).validate(&module)?;

    Ok(ShaderAnalysis
        {
            module,
            info
        })
}

pub(super) fn capabilities(device: &wgpu::Device) -> naga::valid::Capabilities
{
    use naga::valid::Capabilities as Caps;

    let features = device.features();
    let mut caps = Caps::default();
    caps.set(Caps::IMMEDIATES, features.contains(wgpu::Features::IMMEDIATES));
    caps.set(Caps::FLOAT64, features.contains(wgpu::Features::SHADER_F64));
    caps.set(Caps::SHADER_FLOAT16, features.contains(wgpu::Features::SHADER_F16));
    caps.set(Caps::SHADER_INT16, features.contains(wgpu::Features::SHADER_I16));
    caps.set(
        Caps::PRIMITIVE_INDEX,
        features.contains(wgpu::Features::PRIMITIVE_INDEX),
    );
    caps.set(
        Caps::TEXTURE_AND_SAMPLER_BINDING_ARRAY,
        features.contains(wgpu::Features::TEXTURE_BINDING_ARRAY),
    );
    caps.set(
        Caps::BUFFER_BINDING_ARRAY,
        features.contains(wgpu::Features::BUFFER_BINDING_ARRAY),
    );
    caps.set(
        Caps::STORAGE_TEXTURE_BINDING_ARRAY,
        features.contains(wgpu::Features::TEXTURE_BINDING_ARRAY)
        && features.contains(wgpu::Features::STORAGE_RESOURCE_BINDING_ARRAY),
    );
    caps.set(
        Caps::STORAGE_BUFFER_BINDING_ARRAY,
        features.contains(wgpu::Features::BUFFER_BINDING_ARRAY)
        && features.contains(wgpu::Features::STORAGE_RESOURCE_BINDING_ARRAY),
    );
    caps.set(
        Caps::TEXTURE_AND_SAMPLER_BINDING_ARRAY_NON_UNIFORM_INDEXING,
        features.contains(wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING),
    );
    caps.set(
        Caps::BUFFER_BINDING_ARRAY_NON_UNIFORM_INDEXING,
        features.contains(wgpu::Features::UNIFORM_BUFFER_BINDING_ARRAYS),
    );
    caps.set(
        Caps::STORAGE_TEXTURE_BINDING_ARRAY_NON_UNIFORM_INDEXING,
        features.contains(wgpu::Features::STORAGE_TEXTURE_ARRAY_NON_UNIFORM_INDEXING),
    );
    caps.set(
        Caps::STORAGE_BUFFER_BINDING_ARRAY_NON_UNIFORM_INDEXING,
        features.contains(wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING),
    );
    caps.set(
        Caps::ACCELERATION_STRUCTURE_BINDING_ARRAY,
        features.contains(wgpu::Features::ACCELERATION_STRUCTURE_BINDING_ARRAY),
    );
    caps.set(
        Caps::STORAGE_TEXTURE_16BIT_NORM_FORMATS,
        features.contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM),
    );
    caps.set(Caps::MULTIVIEW, features.contains(wgpu::Features::MULTIVIEW));
    caps.set(
        Caps::EARLY_DEPTH_TEST,
        features.contains(wgpu::Features::SHADER_EARLY_DEPTH_TEST),
    );
    caps.set(Caps::SHADER_INT64, features.contains(wgpu::Features::SHADER_INT64));
    caps.set(
        Caps::SHADER_INT64_ATOMIC_MIN_MAX,
        features.intersects(wgpu::Features::SHADER_INT64_ATOMIC_MIN_MAX | wgpu::Features::SHADER_INT64_ATOMIC_ALL_OPS),
    );
    caps.set(
        Caps::SHADER_INT64_ATOMIC_ALL_OPS,
        features.contains(wgpu::Features::SHADER_INT64_ATOMIC_ALL_OPS),
    );
    caps.set(Caps::TEXTURE_ATOMIC, features.contains(wgpu::Features::TEXTURE_ATOMIC));
    caps.set(
        Caps::TEXTURE_INT64_ATOMIC,
        features.contains(wgpu::Features::TEXTURE_INT64_ATOMIC),
    );
    caps.set(
        Caps::SHADER_FLOAT32_ATOMIC,
        features.contains(wgpu::Features::SHADER_FLOAT32_ATOMIC),
    );
    caps.set(
        Caps::DUAL_SOURCE_BLENDING,
        features.contains(wgpu::Features::DUAL_SOURCE_BLENDING),
    );
    caps.set(Caps::CLIP_DISTANCES, features.contains(wgpu::Features::CLIP_DISTANCES));
    caps.set(
        Caps::SUBGROUP,
        features.intersects(wgpu::Features::SUBGROUP | wgpu::Features::SUBGROUP_VERTEX),
    );
    caps.set(
        Caps::SUBGROUP_BARRIER,
        features.intersects(wgpu::Features::SUBGROUP_BARRIER),
    );
    caps.set(
        Caps::RAY_QUERY,
        features.intersects(wgpu::Features::EXPERIMENTAL_RAY_QUERY),
    );
    caps.set(
        Caps::SUBGROUP_VERTEX_STAGE,
        features.contains(wgpu::Features::SUBGROUP_VERTEX),
    );
    caps.set(
        Caps::RAY_HIT_VERTEX_POSITION,
        features.intersects(wgpu::Features::EXPERIMENTAL_RAY_HIT_VERTEX_RETURN),
    );
    caps.set(
        Caps::TEXTURE_EXTERNAL,
        features.intersects(wgpu::Features::EXTERNAL_TEXTURE),
    );
    caps.set(
        Caps::SHADER_BARYCENTRICS,
        features.intersects(wgpu::Features::SHADER_BARYCENTRICS),
    );
    caps.set(
        Caps::MESH_SHADER,
        features.intersects(wgpu::Features::EXPERIMENTAL_MESH_SHADER),
    );
    caps.set(
        Caps::MESH_SHADER_POINT_TOPOLOGY,
        features.intersects(wgpu::Features::EXPERIMENTAL_MESH_SHADER_POINTS),
    );
    caps.set(
        Caps::COOPERATIVE_MATRIX,
        features.intersects(wgpu::Features::EXPERIMENTAL_COOPERATIVE_MATRIX),
    );
    caps.set(Caps::PER_VERTEX, features.intersects(wgpu::Features::SHADER_PER_VERTEX));
    caps.set(Caps::DRAW_INDEX, features.intersects(wgpu::Features::SHADER_DRAW_INDEX));
    caps.set(
        Caps::MEMORY_DECORATION_COHERENT,
        features.contains(wgpu::Features::MEMORY_DECORATION_COHERENT),
    );
    caps.set(
        Caps::MEMORY_DECORATION_VOLATILE,
        features.contains(wgpu::Features::MEMORY_DECORATION_VOLATILE),
    );
    caps.set(
        Caps::RAY_TRACING_PIPELINE,
        features.intersects(wgpu::Features::EXPERIMENTAL_RAY_TRACING_PIPELINES),
    );
    caps
}
