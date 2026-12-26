struct Bit { pos: vec3f, size: f32, dir: vec3f, kind: u32, color: vec4f, seed: f32, a: f32, b: f32, c: f32 };
@group(1) @binding(0) var<storage, read> bits: array<Bit>;
@group(1) @binding(1) var g3: texture_2d<f32>;

struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) color: vec4f, @location(2) @interpolate(flat) kind: u32, @location(3) z: f32, @location(4) seed: f32 };

fn lit(p: vec3f) -> vec3f {
    var c = vec3f(0.012, 0.011, 0.016) + g.day * (vec3f(0.10, 0.11, 0.13) + g.sun_color * 0.07);
    for (var i = 0u; i < g.lights; i++) { c += lights[i].color * light_at(lights[i], p).w * 0.08; }
    return c;
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> V {
    let corner = array<vec2f, 6>(vec2f(-1, -1), vec2f(1, -1), vec2f(1, 1), vec2f(-1, -1), vec2f(1, 1), vec2f(-1, 1))[vi];
    var v: V;
    v.uv = corner; 
    var p: vec3f;
    if (ii >= g.particles) {
        // Rain follows the camera in a repeating box, so it never runs out.
        let k = f32(ii - g.particles);
        let r = vec3f(hash21(vec2f(k, 1.0)), hash21(vec2f(k, 2.0)), hash21(vec2f(k, 3.0)));
        let box = vec3f(26.0, 13.0, 26.0);
        let wind = vec3f(1.1, -11.5, 0.5);
        var q = r * box + wind * g.time * (0.85 + 0.3 * r.x);
        q = (fract((q - g.cam) / box) - 0.5) * box + g.cam;
        let dir = normalize(wind);
        let side = normalize(cross(dir, q - g.cam));
        p = q + side * corner.x * 0.0022 * (1.0 + 0.18 * distance(q, g.cam)) + dir * corner.y * 0.17;
        v.color = vec4f(lit(q) * 0.55, 0.0) * g.rain;
        v.kind = 4u;
    } else {
        let b = bits[ii];
        v.kind = b.kind; v.seed = b.seed;
        if (b.kind == 0u) {
            let s = sin(b.a); let c = cos(b.a);
            let r = vec2f(corner.x * c - corner.y * s, corner.x * s + corner.y * c) * b.size;
            p = b.pos + g.right * r.x + g.up * r.y;
            v.color = vec4f(b.color.rgb * lit(b.pos), b.color.a);
        } else if (b.kind == 5u) {
            // A flame stands up and gets narrower at the top.
            p = b.pos + g.right * corner.x * b.size * 0.62 + vec3f(0.0, 1.0, 0.0) * corner.y * b.size;
            v.color = b.color;
        } else if (b.kind == 3u) {
            p = b.pos + g.right * corner.x * b.size + g.up * corner.y * b.size;
            v.color = b.color;
        } else {
            let side = normalize(cross(b.dir, b.pos - g.cam) + 1e-5);
            p = b.pos + side * corner.x * max(b.size, 0.0007 * distance(b.pos, g.cam)) + b.dir * corner.y;
            v.color = b.color * smoothstep(0.8, 3.0, distance(b.pos, g.cam));
        }
    }
    v.pos = g.view_proj * vec4f(p, 1.0);
    v.z = v.pos.w;
    v.pos += vec4f(g.jitter * v.pos.w, 0.0, 0.0);
    return v;
}

@fragment fn fs(v: V) -> @location(0) vec4f {
    let z = textureLoad(g3, vec2i(v.pos.xy), 0);
    let gap = select(1e3, z.z - v.z, z.w > 0.0);
    if (gap < 0.0) { discard; }
    let r = length(v.uv);
    if (v.kind == 0u) {
        let bend = vec2f(fbm2(v.uv * 1.7 + v.seed * 53.0), fbm2(v.uv * 1.7 + v.seed * 71.0 + 5.0));
        let n = fbm2(v.uv * 1.6 + bend * 2.4 + v.seed * 31.0) * 1.05;
        let a = v.color.a * smoothstep(1.0, 0.35, r + (n - 0.5) * 0.7) * smoothstep(0.3, 0.72, n) * clamp(gap * 0.9, 0.0, 1.0) * clamp((v.z - 0.4) * 0.7, 0.0, 1.0);
        return vec4f(v.color.rgb * a * (0.6 + 0.8 * n), a);
    }
    if (v.kind == 5u) {
        let y = v.uv.y * 0.5 + 0.5;
        let w = fbm2(vec2f(v.uv.x * 2.2 + v.seed * 40.0, y * 2.4 - g.time * 2.6 + v.seed * 9.0));
        let x = v.uv.x + (w - 0.47) * 1.5 * y;
        let shape = 1.0 - abs(x) / mix(0.75, 0.1, y) - y * 0.35 + (w - 0.47) * 1.3;
        let f = smoothstep(0.0, 0.55, shape) * smoothstep(0.0, 0.3, y) * smoothstep(1.0, 0.75, y) * clamp(gap * 2.5, 0.0, 1.0);
        return vec4f(mix(vec3f(1.0, 0.2, 0.03), vec3f(1.0, 0.62, 0.2), smoothstep(0.25, 0.9, shape)) * f * v.color.r, f * 0.12);
    }
    if (v.kind == 3u) {
        let an = atan2(v.uv.y, v.uv.x);
        let star = pow(abs(cos(an * 2.5 + v.seed * 6.0)), 7.0) * 0.75 + 0.25;
        let f = exp(-r * 4.2 / star) * smoothstep(1.0, 0.6, r);
        return vec4f(v.color.rgb * f, 0.0);
    }
    let e = smoothstep(1.0, 0.0, abs(v.uv.x));
    let l = select(smoothstep(-1.0, 0.8, v.uv.y) * smoothstep(1.0, 0.85, v.uv.y), 1.0 - v.uv.y * v.uv.y, v.kind == 4u);
    return vec4f(v.color.rgb * e * l, 0.0);
}
