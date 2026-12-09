struct Vertex {
    @location(0) pos: vec3<f32>,
    @location(1) norm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
}

struct VertexOuput {
    @builtin(position) pos: vec4f,
    @location(0) color: vec4f,
}

@vertex
fn vs_main(vertex: Vertex) -> VertexOuput {
    var ouput: VertexOuput;

    ouput.pos = vec4f(vertex.pos, 1);
    ouput.color = vertex.color;

    return ouput;
}
