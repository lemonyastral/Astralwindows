// Ray tracing with one ray per pixel is grainy. This mixes in earlier frames and then neighbours on the same surface.
@group(1) @binding(0) var bounce: texture_2d<f32>;
@group(1) @binding(1) var mirror: texture_2d<f32>;
@group(1) @binding(2) var g1: texture_2d<f32>;
@group(1) @binding(3) var g3: texture_2d<f32>;
@group(1) @binding(4) var old_bounce: texture_2d<f32>;
@group(1) @binding(5) var old_mirror: texture_2d<f32>;
@group(1) @binding(6) var old_z: texture_2d<f32>;
@group(1) @binding(7) var<uniform> step_: vec4f;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}
struct Out { @location(0) b: vec4f, @location(1) m: vec4f, @location(2) z: vec4f };

fn mean(t: texture_2d<f32>, c: vec2i) -> array<vec3f, 2> {
    var a = vec3f(0.0); var b = vec3f(0.0);
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
        let v = textureLoad(t, clamp(c + vec2i(x, y), vec2i(0), vec2i(g.res) - 1), 0).rgb;
        a += v; b += v * v;
    } }
    a /= 25.0; b = sqrt(max(b / 25.0 - a * a, vec3f(0.0)));
    return array<vec3f, 2>(a, b);
}

@fragment fn blend(@builtin(position) fp: vec4f) -> Out {
    let c = vec2i(fp.xy);
    var o: Out;
    let m = textureLoad(g3, c, 0);
    let nb = textureLoad(bounce, c, 0); let nm = textureLoad(mirror, c, 0);
    let uv = fp.xy / g.res - m.xy;
    var age = 0.0; var hb = nb.rgb; var hm = nm.rgb;
    if (m.w > 0.0 && g.reset < 0.5 && all(uv > vec2f(0.0)) && all(uv < vec2f(1.0))) {
        let z = textureLoad(old_z, vec2i(uv * g.res), 0).x;
        if (abs(z - m.z) < 0.06 * m.z + 0.15) {
            let b = textureSampleLevel(old_bounce, clampy, uv, 0.0);
            age = min(b.w, 40.0); hb = b.rgb;
            let mm = mean(mirror, c);
            let r = textureLoad(g1, c, 0).w;
            hm = clamp(textureSampleLevel(old_mirror, clampy, uv, 0.0).rgb, mm[0] - mm[1] * 1.6, mm[0] + mm[1] * 1.6);
        }
    }
    o.b = vec4f(mix(hb, nb.rgb, 1.0 / (age + 1.0)), age + 1.0);
    o.m = vec4f(mix(hm, nm.rgb, max(1.0 / (age + 1.0), 0.1)), nm.w);
    o.z = vec4f(m.z, 0.0, 0.0, 0.0);
    return o;
}

struct Two { @location(0) b: vec4f, @location(1) m: vec4f };
@fragment fn smooth_(@builtin(position) fp: vec4f) -> Two {
    let c = vec2i(fp.xy);
    var o: Two;
    let gn = textureLoad(g1, c, 0); let m = textureLoad(g3, c, 0);
    let b0 = textureLoad(bounce, c, 0); let m0 = textureLoad(mirror, c, 0);
    o.b = b0; o.m = m0;
    if (m.w <= 0.0) { return o; }
    let s = i32(step_.x);
    var sb = b0.rgb; var wb = 1.0; var sm = m0.rgb; var wm = 1.0;
    let soft = smoothstep(0.03, 0.4, gn.w) * step(step_.x, 1.0 + gn.w * 16.0);
    let lum = dot(m0.rgb, vec3f(0.3, 0.6, 0.1));
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
        if (x == 0 && y == 0) { continue; }
        let q = c + vec2i(x, y) * s;
        if (any(q < vec2i(0)) || any(q >= vec2i(g.res))) { continue; }
        let qn = textureLoad(g1, q, 0); let qm = textureLoad(g3, q, 0);
        let k = exp(-f32(x * x + y * y) * 0.28);
        let dz = exp(-abs(qm.z - m.z) / (0.02 * m.z * step_.x + 0.03));
        let dn = pow(max(dot(qn.xyz, gn.xyz), 0.0), 12.0);
        let w = k * dz * dn * qm.w;
        sb += textureLoad(bounce, q, 0).rgb * w; wb += w;
        let mv = textureLoad(mirror, q, 0).rgb;
        let wr = w * soft * exp(-abs(qn.w - gn.w) * 14.0) * exp(-abs(dot(mv, vec3f(0.3, 0.6, 0.1)) - lum) / (lum + 0.35));
        sm += mv * wr; wm += wr;
    } }
    o.b = vec4f(sb / wb, b0.w); o.m = vec4f(sm / wm, m0.w);
    return o;
}
