// Paints the material pictures (colour, height, bumps, roughness) at any size up to 8K when the test starts.
@group(0) @binding(0) var out_a: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var out_b: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var<uniform> what: vec4u; // layer, size, where this piece starts

fn h2(p: vec2f) -> f32 { var q = fract(vec3f(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn wrap(p: vec2f, n: f32) -> vec2f { return p - n * floor(p / n); }
fn vn(uv: vec2f, n: f32) -> f32 {
    let p = uv * n; let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f); let k = n * 1.37;
    return mix(mix(h2(wrap(i, n) + k), h2(wrap(i + vec2f(1, 0), n) + k), u.x), mix(h2(wrap(i + vec2f(0, 1), n) + k), h2(wrap(i + vec2f(1, 1), n) + k), u.x), u.y);
}
fn fb(uv: vec2f, n: f32, o: i32) -> f32 {
    var s = 0.0; var a = 0.5; var m = n;
    for (var i = 0; i < o; i++) { s += vn(uv, m) * a; a *= 0.5; m *= 2.0; }
    return s;
}
fn cells(uv: vec2f, n: f32) -> vec3f {
    let p = uv * n; let i = floor(p); let f = fract(p);
    var a = 9.0; var b = 9.0; var id = 0.0;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let c = vec2f(f32(x), f32(y)); let w = wrap(i + c, n);
        let d = length(c + vec2f(h2(w + n), h2(w + n + 41.0)) - f);
        if (d < a) { b = a; a = d; id = h2(w + 7.0); } else if (d < b) { b = d; }
    } }
    return vec3f(a, b - a, id);
}
struct M { h: f32, c: vec3f, r: f32 };
fn make(uv: vec2f) -> M {
    var m: M;
    let big = fb(uv, 4.0, 5);
    switch what.x {
        case 0u: {
            let s = cells(uv, 210.0);
            let w = uv + (vec2f(vn(uv, 9.0), vn(uv + 0.37, 9.0)) - 0.5) * 0.09;
            let crack = smoothstep(0.022, 0.0, cells(w, 3.0).y) * smoothstep(0.42, 0.55, vn(uv, 5.0));
            let stone = smoothstep(0.62, 0.18, s.x);
            m.h = 0.42 + stone * 0.34 * (0.6 + 0.4 * s.z) + (big - 0.47) * 0.42 - crack * 0.6;
            m.c = mix(vec3f(0.045, 0.045, 0.05), vec3f(0.15, 0.147, 0.142) * (0.55 + 0.9 * s.z), stone * 0.75) * (0.7 + big * 0.6) * (1.0 - crack * 0.7);
            m.r = 0.86 - stone * 0.14;
        }
        case 1u: {
            let q = uv * vec2f(8.0, 8.0); let i = floor(q); let f = abs(fract(q) - 0.5);
            let e = smoothstep(0.5, 0.468, max(f.x, f.y));
            let k = h2(wrap(i, 8.0) + 3.0);
            m.h = e * (0.55 + 0.18 * k) + fb(uv, 64.0, 4) * 0.16;
            m.c = mix(vec3f(0.05), mix(vec3f(0.2, 0.19, 0.185), vec3f(0.27, 0.255, 0.24), k) * (0.62 + 0.8 * fb(uv, 24.0, 5)), e);
            m.r = mix(0.9, 0.7, e);
        }
        case 2u: {
            var q = uv * vec2f(16.0, 48.0); let row = floor(q.y); q.x += 0.5 * (row % 2.0);
            let i = wrap(vec2f(floor(q.x), row), 48.0); let id = vec2f(i.x - 16.0 * floor(i.x / 16.0), row);
            let f = abs(fract(q) - 0.5);
            let rag = (vn(uv, 160.0) - 0.5) * 0.045;
            let e = smoothstep(0.5, 0.465, f.x + rag) * smoothstep(0.5, 0.4, f.y + rag * 2.0);
            let k = h2(id + 11.0);
            m.h = e * (0.62 + 0.22 * k) + fb(uv, 128.0, 3) * 0.2;
            let br = mix(vec3f(0.62, 0.56, 0.52), vec3f(1.0, 0.95, 0.9), k) * (0.6 + 0.75 * fb(uv, 90.0, 3));
            m.c = mix(vec3f(0.55, 0.53, 0.5) * (0.6 + big * 0.5), br, e);
            m.r = 0.83;
        }
        case 3u: {
            let q = uv * vec2f(2.0, 2.0); let f = abs(fract(q) - 0.5);
            let seam = smoothstep(0.494, 0.499, max(f.x, f.y));
            let hole = smoothstep(0.012, 0.009, length(abs(f) - vec2f(0.34)));
            let pit = smoothstep(0.2, 0.08, cells(uv, 70.0).x) * step(0.72, cells(uv, 70.0).z);
            m.h = 0.6 + (fb(uv, 16.0, 6) - 0.47) * 0.28 - seam * 0.5 - hole * 0.5 - pit * 0.28;
            m.c = vec3f(0.78, 0.77, 0.75) * (0.5 + 0.85 * fb(uv, 6.0, 7)) * (1.0 - seam * 0.6 - hole * 0.6 - pit * 0.35);
            m.r = 0.78;
        }
        case 4u: {
            let rib = 0.5 + 0.5 * cos(uv.y * 6.2831853 * 40.0);
            let rust = smoothstep(0.5, 0.66, fb(uv, 7.0, 7));
            m.h = rib * 0.7 + rust * 0.08 * vn(uv, 256.0);
            m.c = mix(vec3f(0.7) * (0.85 + 0.3 * vn(uv, 300.0)), vec3f(0.42, 0.2, 0.1) * (0.5 + big), rust * 0.75);
            m.r = mix(0.42, 0.85, rust);
        }
        default: {
            let peel = smoothstep(0.6, 0.62, fb(uv, 5.0, 6));
            m.h = 0.6 + fb(uv, 80.0, 4) * 0.18 - peel * 0.22;
            m.c = mix(vec3f(0.92) * (0.62 + 0.55 * fb(uv, 8.0, 6)), vec3f(0.42, 0.38, 0.34), peel * 0.7);
            m.r = 0.8;
        }
    }
    return m;
}
@compute @workgroup_size(8, 8) fn bake(@builtin(global_invocation_id) gid: vec3u) {
    let id = gid.xy + what.zw;
    if (any(id.xy >= vec2u(what.y))) { return; }
    let uv = (vec2f(id.xy) + 0.5) / f32(what.y);
    let e = 1.0 / 2048.0;
    let m = make(uv);
    let d = vec2f(make(uv + vec2f(e, 0.0)).h - m.h, make(uv + vec2f(0.0, e)).h - m.h);
    let deep = array<f32, 6>(0.9, 1.1, 1.3, 0.9, 1.5, 0.8)[what.x];
    let n = normalize(vec3f(-d * deep * 1.6, 0.35));
    textureStore(out_a, id.xy, vec4f(m.c, m.h));
    textureStore(out_b, id.xy, vec4f(n.xy * 0.5 + 0.5, m.r, 1.0));
}
@group(1) @binding(0) var in_a: texture_2d<f32>;
@group(1) @binding(1) var in_b: texture_2d<f32>;
@compute @workgroup_size(8, 8) fn half(@builtin(global_invocation_id) id: vec3u) {
    if (any(id.xy >= textureDimensions(out_a))) { return; }
    var a = vec4f(0.0); var b = vec4f(0.0);
    for (var i = 0u; i < 4u; i++) {
        let c = vec2i(id.xy * 2u + vec2u(i & 1u, i >> 1u));
        a += textureLoad(in_a, c, 0); b += textureLoad(in_b, c, 0);
    }
    textureStore(out_a, id.xy, a * 0.25); textureStore(out_b, id.xy, b * 0.25);
}
