struct Instance {
    model: mat4x4f,
    normal: mat3x3f,
    color: vec4f,
}

@group(0) @binding(0) var<uniform> camera: mat4x4f;
@group(1) @binding(0) var<storage, read> instances: array<Instance>;
@group(2) @binding(0) var<uniform> settings: vec4f;

// Each GPU instance fetches one original vertex. Each pair of endpoints
// belongs to a different model in the mesh instance buffer.
@vertex
fn vs_main(@location(0) position: vec3f, @location(1) normal: vec3f,
           @builtin(vertex_index) endpoint: u32) -> @builtin(position) vec4f {
    let instance = instances[endpoint / 2u];
    let world = instance.model * vec4f(position, 1.0);
    let n = instance.normal * normal;
    let direction = n / max(length(n), 1e-8);
    let offset = direction * settings.w * f32(endpoint % 2u);
    return camera * vec4f(world.xyz + offset, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4f {
    return vec4f(settings.xyz, 1.0);
}
