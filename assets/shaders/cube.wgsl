struct Vertex {
    @location(0) pos: vec3<f32>,
    @location(1) norm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) pos: vec4f,
    @location(0) uv_coord: vec2<f32>,
    @location(1) color: vec4<f32>,
}


@group(0) @binding(0)
var<uniform> view: mat4x4<f32>;

@group(0) @binding(1)
var<storage, read> models: array<mat4x4<f32>>;

@vertex
fn vs_main(vertex: Vertex, @builtin(instance_index) instance_index: u32) -> VertexOutput {
    var ouput: VertexOutput;

    ouput.pos = view * models[instance_index] * vec4f(vertex.pos, 1);
    ouput.uv_coord = vertex.uv;
    ouput.color = vertex.color;

    return ouput;
}

@group(1) @binding(0)
var texture: texture_2d<f32>;

@group(1) @binding(1)
var sampler_t: sampler;


@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let edge = min(in.uv_coord, vec2<f32>(1.0) - in.uv_coord);

    // Distance au bord, approximativement en pixels.
    let distance_px = edge / max(fwidth(in.uv_coord), vec2<f32>(0.000001));

    if min(distance_px.x, distance_px.y) > 2.0 {
        discard;
    }

    return in.color;
}
