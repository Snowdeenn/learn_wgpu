struct Vertex {
    @location(0) pos: vec3<f32>,
    @location(1) norm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) pos: vec4f,
    @location(0) color: vec4<f32>,
}


@group(0) @binding(0)
var<uniform> view: mat4x4<f32>;

@group(0) @binding(1)
var<storage, read> models: array<mat4x4<f32>>;

@vertex
fn vs_main(vertex: Vertex, @builtin(instance_index) instance_index: u32) -> VertexOutput {
    var ouput: VertexOutput;

    ouput.pos = view * models[instance_index] * vec4f(vertex.pos, 1);
    ouput.color = vertex.color;

    return ouput;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    return in.color;
}
