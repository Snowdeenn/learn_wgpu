struct Vertex {
	@location(0) pos: vec3f,
	@location(1) normals: vec3f,
	@location(2) uv: vec2f,
	@location(3) color: vec4f,
}

struct VertexOutput {
	@builtin(position) pos: vec4f,
	@location(0) color: vec4f,
}

@group(0) @binding(0)
var<uniform> view: mat4x4<f32>;

@group(1) @binding(0)
var<storage, read> model: mat4x4<f32>;

@vertex
fn vs_main(vertex: Vertex) -> VertexOutput {
	var ouput: VertexOutput;

    ouput.pos = view * model * vec4f(vertex.pos, 1);
    ouput.color = vertex.color;

    return ouput;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
	return in.color;
}
