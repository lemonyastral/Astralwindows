// Steady picture, glow and film look.
@group(1) @binding(0) var a: texture_2d<f32>;
@group(1) @binding(1) var b: texture_2d<f32>;
@group(1) @binding(2) var g3: texture_2d<f32>;

struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    var v: V;
    let p = vec2f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    v.pos = vec4f(p, 0.0, 1.0); v.uv = p * vec2f(0.5, -0.5) + 0.5;
    return v;
}
fn squash(c: vec3f) -> vec3f { return c / (1.0 + max(c.r, max(c.g, c.b))); }
fn open_(c: vec3f) -> vec3f { return c / max(1.0 - max(c.r, max(c.g, c.b)), 1e-3); }

@fragment fn steady(v: V) -> @location(0) vec4f {
    let c = vec2i(v.pos.xy); let top = vec2i(g.res) - 1;
    let now = squash(clamp(textureLoad(a, c, 0).rgb, vec3f(0.0), vec3f(80.0)));
    if (g.reset > 0.5) { return vec4f(open_(now), 1.0); }
    var m = vec3f(0.0); var s = vec3f(0.0); var near = c; var nz = 1e9;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let q = clamp(c + vec2i(x, y), vec2i(0), top);
        let k = squash(clamp(textureLoad(a, q, 0).rgb, vec3f(0.0), vec3f(80.0)));
        m += k; s += k * k;
        let z = textureLoad(g3, q, 0);
        if (z.w > 0.0 && z.z < nz) { nz = z.z; near = q; }
    } }
    m /= 9.0; s = sqrt(max(s / 9.0 - m * m, vec3f(0.0)));
    var mv = textureLoad(g3, near, 0).xy;
    if (textureLoad(g3, near, 0).w <= 0.0) {
        let ndc = vec2f(v.uv.x * 2.0 - 1.0, 1.0 - v.uv.y * 2.0);
        let q = g.inv_view_proj * vec4f(ndc, 1e-6, 1.0);
        let d = normalize(q.xyz / q.w - g.cam);
        let o = g.prev_view_proj * vec4f(g.prev_cam + d * 500.0, 1.0);
        mv = (ndc - o.xy / o.w) * vec2f(0.5, -0.5);
    }
    let uv = v.uv - mv;
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return vec4f(open_(now), 1.0); }
    let old = clamp(squash(textureSampleLevel(b, clampy, uv, 0.0).rgb), max(m - s * 1.25, vec3f(0.0)), min(m + s * 1.25, vec3f(0.995)));
    return vec4f(open_(mix(old, now, 0.1)), 1.0);
}

@fragment fn down(v: V) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(a));
    var c = textureSampleLevel(a, clampy, v.uv, 0.0).rgb * 4.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2f(select(-1.0, 1.0, (i & 1) == 1), select(-1.0, 1.0, i > 1)) * t;
        c += textureSampleLevel(a, clampy, v.uv + o, 0.0).rgb;
    }
    return vec4f(min(c / 8.0, vec3f(40.0)), 1.0);
}
@fragment fn up(v: V) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(a));
    var c = vec3f(0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let w = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
        c += textureSampleLevel(a, clampy, v.uv + vec2f(f32(x), f32(y)) * t, 0.0).rgb * w;
    } }
    return vec4f(c, 1.0);
}

fn film(x: vec3f) -> vec3f {
    // ACES, the curve most films and games use.
    let m1 = mat3x3f(vec3f(0.59719, 0.076, 0.0284), vec3f(0.35458, 0.90834, 0.13383), vec3f(0.04823, 0.01566, 0.83777));
    let m2 = mat3x3f(vec3f(1.60475, -0.10208, -0.00327), vec3f(-0.53108, 1.10813, -0.07276), vec3f(-0.07367, -0.00605, 1.07602));
    let v = m1 * x;
    return clamp(m2 * ((v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.432951) + 0.238081)), vec3f(0.0), vec3f(1.0));
}
@fragment fn finish(v: V) -> @location(0) vec4f {
    let c = v.uv - 0.5;
    let ca = c * dot(c, c) * 0.0016;
    var col = vec3f(textureSampleLevel(a, clampy, v.uv + ca, 0.0).r, textureSampleLevel(a, clampy, v.uv, 0.0).g, textureSampleLevel(a, clampy, v.uv - ca, 0.0).b);
    col = mix(col, textureSampleLevel(b, clampy, v.uv, 0.0).rgb, 0.085);
    col *= 1.0 - dot(c, c) * 0.75;
    col = pow(film(col * mix(3.7, 5.2, g.day)), vec3f(1.0 / 2.2));
    col += (hash21(v.pos.xy + f32(g.frame % 97u) * 3.1) - 0.5) * 0.018;
    return vec4f(col, 1.0);
}
