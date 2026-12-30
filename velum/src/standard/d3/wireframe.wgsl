@fragment
fn wire() -> @location(0) vec4f {
    return vec4f(0.65, 0.9, 1.0, 1.0);
}

struct OverlayOutput {
    @location(0) color: vec4f,
    @builtin(frag_depth) depth: f32,
}

// LineList does not support fixed-function depth bias.
@fragment
fn overlay(@builtin(position) position: vec4f) -> OverlayOutput {
    return OverlayOutput(vec4f(0.003, 0.006, 0.014, 1.0), max(0.0, position.z - 0.00005));
}

@fragment
fn overlay_no_depth() -> @location(0) vec4f {
    return vec4f(0.003, 0.006, 0.014, 1.0);
}
