@group(0) @binding(0) var t: texture_2d<f32>;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    var v: V;
    let p = vec2f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    v.pos = vec4f(p, 0.0, 1.0); v.uv = p * vec2f(0.5, -0.5) + 0.5;
    return v;
}
@fragment fn fs(v: V) -> @location(0) vec4f {
    let a = textureLoad(t, vec2i(v.uv * vec2f(textureDimensions(t))), 0).r;
    return vec4f(vec3f(a), 0.55 + 0.45 * a);
}
