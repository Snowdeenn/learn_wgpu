struct Vertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) color: vec4f,
}

struct Instance {
    model: mat4x4f,
    normal: mat3x3f,
    color: vec4f,
}

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) uv: vec2f,
    @location(2) normal: vec3f,
    @location(3) world_pos: vec3f,
}

@group(0) @binding(0)
var<uniform> camera: mat4x4<f32>;

@group(1) @binding(0)
var<storage, read> instances: array<Instance>;

@vertex
fn vs_main(
    vertex: Vertex,
    @builtin(instance_index) index: u32,
) -> VertexOutput {
    let instance = instances[index];

    var output: VertexOutput;

    let world_pos = instance.model * vec4f(vertex.position, 1.0);
    output.world_pos = world_pos.xyz;
    output.position = camera * world_pos;

    output.color = vertex.color * instance.color;
    output.uv = vertex.uv;
    output.normal = normalize(instance.normal * vertex.normal);

    return output;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    return in.color;
}
