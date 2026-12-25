// The menu and the numbers, laid over the picture pixel by pixel.
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var<uniform> at: vec4f;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}
@fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return textureLoad(t, vec2i(p.xy - at.xy), 0);
}
