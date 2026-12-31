struct LightUniform {
    position: vec3f,
    intensity: f32,
    color: vec3f,
    radius: f32,
}

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) uv: vec2f,
    @location(2) normal: vec3f,
    @location(3) world_pos: vec3f,
}

@group(2) @binding(0) var<uniform> light: LightUniform;


struct View {
    eye: vec3f,
    specular_strength: f32,
}

@group(2) @binding(1) var<uniform> view: View;

fn direction(v: vec3f) -> vec3f {
    return v / max(length(v), 1e-6);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    let normal = direction(input.normal);
    let light_dir = direction(light.position - input.world_pos);
    let view_dir = direction(view.eye - input.world_pos);
    let diffuse = max(dot(normal, light_dir), 0.0);

    var specular = 0.0;
    if diffuse > 0.0 && dot(normal, view_dir) > 0.0 {
        let halfway = direction(light_dir + view_dir);
        let shininess = 64.0;
        specular = view.specular_strength * pow(clamp(dot(normal, halfway), 0.0, 1.0), shininess);
    }

    let ambient = light.color * 0.1;
    let direct = light.color * light.intensity;
    let result = (ambient + direct * diffuse) * input.color.rgb + direct * specular;
    return vec4f(result, input.color.a);
}
