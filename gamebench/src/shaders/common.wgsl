// Shared by every pass: the frame's numbers, noise, and the materials.

struct Globals {
    view_proj: mat4x4f,
    inv_view_proj: mat4x4f,
    prev_view_proj: mat4x4f,
    cam: vec3f, time: f32,
    right: vec3f, frame: u32,
    up: vec3f, lights: u32,
    res: vec2f, jitter: vec2f,
    blast: vec3f, blast_age: f32,
    prev_cam: vec3f, particles: u32,
    rays: f32, spare: f32, rain: f32, reset: f32,
    // Direction to the sun, and 1 in daytime.
    sun: vec3f, day: f32,
    // `emit` dims signs and lamps in daylight.
    sun_color: vec3f, emit: f32,
};
struct Light { pos: vec3f, radius: f32, color: vec3f, kind: u32, dir: vec3f, cone: f32 };
struct Inst { model: mat4x4f, prev: mat4x4f, color: vec4f, glow: f32, layer: f32, first_index: u32, base_vertex: u32 };

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> lights: array<Light>;
@group(0) @binding(2) var<storage, read> insts: array<Inst>;
@group(0) @binding(3) var<storage, read> verts: array<vec4f>;
@group(0) @binding(4) var<storage, read> idx: array<u32>;
@group(0) @binding(5) var tex_a: texture_2d_array<f32>;
@group(0) @binding(6) var tex_b: texture_2d_array<f32>;
@group(0) @binding(7) var tex_sign: texture_2d_array<f32>;
@group(0) @binding(8) var samp: sampler;
@group(0) @binding(9) var clampy: sampler;
struct PackMat { color: vec3f, rough: f32, metal: f32, bump: f32, glow: f32, kind: u32, tex: i32, a: i32, b: i32, c: i32 };
@group(0) @binding(10) var<storage, read> mats: array<PackMat>;
@group(0) @binding(11) var pack_a: texture_2d_array<f32>;
@group(0) @binding(12) var pack_b: texture_2d_array<f32>;
@group(0) @binding(13) var small_a: texture_2d_array<f32>;
@group(0) @binding(14) var small_b: texture_2d_array<f32>;
@group(0) @binding(15) var sky_photo: texture_2d<f32>;

const PI = 3.14159265;

fn hash21(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn hash31(p: vec3f) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn noise2(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2f(1, 0)), u.x), mix(hash21(i + vec2f(0, 1)), hash21(i + vec2f(1, 1)), u.x), u.y);
}
fn noise3(p: vec3f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash31(i), hash31(i + vec3f(1, 0, 0)), u.x), mix(hash31(i + vec3f(0, 1, 0)), hash31(i + vec3f(1, 1, 0)), u.x), u.y);
    let b = mix(mix(hash31(i + vec3f(0, 0, 1)), hash31(i + vec3f(1, 0, 1)), u.x), mix(hash31(i + vec3f(0, 1, 1)), hash31(i + vec3f(1, 1, 1)), u.x), u.y);
    return mix(a, b, u.z);
}
fn fbm2(p: vec2f) -> f32 { return noise2(p) * 0.5 + noise2(p * 2.03 + 7.1) * 0.25 + noise2(p * 4.1 + 3.3) * 0.125 + noise2(p * 8.3) * 0.0625; }
fn fbm3(p: vec3f) -> f32 { return noise3(p) * 0.5 + noise3(p * 2.03 + 7.1) * 0.25 + noise3(p * 4.1 + 3.3) * 0.125 + noise3(p * 8.2) * 0.0625; }

fn sky(d: vec3f) -> vec3f {
    if (g.day > 0.5) {
        // A photographed sky. Below the horizon it fades to the colour of far away ground.
        let u = atan2(d.x, -d.z) / (2.0 * PI) + 0.5 + g.spare;
        let v = acos(clamp(max(d.y, 0.012), -1.0, 1.0)) / PI;
        let c = textureSampleLevel(sky_photo, samp, vec2f(u, v), 0.0).rgb * 0.62;
        return c * mix(1.0, 0.35, smoothstep(0.0, -0.15, d.y));
    }
    let h = max(d.y, 0.0);
    let glow = vec3f(0.075, 0.045, 0.075) * exp(-h * 4.5) + vec3f(0.012, 0.016, 0.034);
    let c = fbm2(d.xz / (h + 0.18) * 1.4 + g.time * 0.01);
    return glow * (0.55 + 1.1 * c);
}

// One pixel without a valid number would spread to its neighbours, so it becomes black here instead.
fn valid(c: vec3f) -> vec3f { return select(vec3f(0.0), c, all(c >= vec3f(0.0)) && all(c < vec3f(1e5))); }

struct Surf { albedo: vec3f, rough: f32, normal: vec3f, metal: f32, emit: vec3f, coat: f32 };

fn to_world(m: mat4x4f, n: vec3f) -> vec3f {
    return normalize(m[0].xyz * n.x / dot(m[0].xyz, m[0].xyz) + m[1].xyz * n.y / dot(m[1].xyz, m[1].xyz) + m[2].xyz * n.z / dot(m[2].xyz, m[2].xyz));
}

// A lit room behind a window, worked out from the angle you look in. No real room exists.
fn room(u: f32, y: f32, du: f32, dy: f32, dn: f32, cell: vec2f, seed: f32, shop: bool) -> vec3f {
    let r = hash21(cell + seed * 91.7);
    let r2 = hash21(cell * 1.7 + seed * 13.3 + 5.0);
    if (!shop && r < 0.52) { return vec3f(0.0015, 0.002, 0.004) * (1.0 + r2); }
    let depth = select(3.2 + r2 * 1.5, 5.0, shop);
    let pos = vec3f(u, y, 0.0);
    let dir = vec3f(du, dy, max(dn, 0.02));
    let tx = (select(0.0, 1.0, dir.x > 0.0) - pos.x) / select(dir.x, 1e-4, abs(dir.x) < 1e-4);
    let ty = (select(0.0, 1.0, dir.y > 0.0) - pos.y) / select(dir.y, 1e-4, abs(dir.y) < 1e-4);
    let tz = (depth / 3.2) / dir.z;
    let t = min(tz, min(tx, ty));
    var h = pos + dir * t;
    var warm = mix(vec3f(1.0, 0.62, 0.3), vec3f(1.0, 0.82, 0.6), r2);
    if (r > 0.9) { warm = vec3f(0.35, 0.6, 1.0); }
    if (shop) { warm = mix(vec3f(1.0, 0.86, 0.68), vec3f(0.75, 0.9, 1.0), step(0.5, r)); }
    var wall = 0.5;
    if (t == ty) { wall = select(0.22, 0.95, dir.y > 0.0); }
    if (shop && t == tx) { h = vec3f(h.z * 0.6, h.y, h.z); }
    if (t == tz || (shop && t == tx)) {
        wall = 0.62;
        if (shop) {
            // Shelves full of goods.
            let s = floor(vec2f(h.x * 46.0, h.y * 6.0));
            let k = hash21(s + cell * 7.0);
            let c = mix(vec3f(0.5, 0.42, 0.36), 0.5 + 0.5 * cos(6.283 * (k * 7.0 + vec3f(0.0, 0.33, 0.67))), 0.35) * (0.15 + 0.6 * fract(k * 23.0)); let top = 0.25 + 0.9 * smoothstep(0.0, 0.35, abs(fract(h.y * 6.0) - 0.95));
            let shelf = step(0.1, fract(h.y * 6.0)) * step(h.y, 0.7) * step(fract(h.y * 6.0), 0.45 + 0.4 * k) * step(0.1, fract(h.x * 46.0));
            return warm * mix(vec3f(0.07), c * top, shelf) * (0.4 + 0.9 * h.y) * exp(-h.z * 0.45);
        }
        let pic = step(0.3, h.x) * step(h.x, 0.62) * step(0.45, h.y) * step(h.y, 0.72);
        wall = mix(wall, 0.15 + 0.3 * r2, pic);
    }
    let lamp = 1.0 / (0.6 + 4.0 * dot(h - vec3f(0.5, 0.9, depth * 0.16), h - vec3f(0.5, 0.9, depth * 0.16)));
    var c = warm * wall * lamp * (0.5 + 0.8 * r2);
    if (!shop) {
        // Curtains and blinds.
        let k = hash21(cell * 3.1 + seed);
        let fold = 0.75 + 0.25 * sin(u * 90.0 + sin(y * 3.0));
        if (k < 0.35) { c = mix(c, warm * 0.3 * fold, step(0.27, abs(u - 0.5) + k * 0.25)); }
        else if (k < 0.6) { c = mix(c, warm * 0.34 * (0.8 + 0.2 * step(0.35, fract(y * 34.0))), step(1.0 - (k - 0.3) * 2.2, y)); }
    }
    return c;
}

fn wet_at(w: vec3f) -> f32 {
    let n = fbm2(w.xz * 0.33 + 11.0);
    let track = exp(-pow((abs(abs(w.x) - 3.0) - 0.8) / 0.38, 2.0)) * 0.09;
    let gutter = smoothstep(6.1, 7.0, abs(w.x)) * 0.16;
    return smoothstep(0.44, 0.56, n + track + gutter);
}

fn ripples(w: vec2f) -> vec2f {
    var s = vec2f(0.0);
    for (var k = 0; k < 3; k++) {
        let q = w * 3.1 + f32(k) * vec2f(3.7, 9.1);
        let c = floor(q);
        let r = hash21(c + f32(k) * 17.0);
        let t = fract(g.time * (0.9 + 0.5 * r) + r * 9.0);
        let o = c + 0.25 + 0.5 * vec2f(hash21(c + 3.0), hash21(c + 8.0));
        let d = q - o;
        let l = length(d);
        let ring = sin((l - t * 0.75) * 38.0) * exp(-pow((l - t * 0.75) * 9.0, 2.0)) * (1.0 - t);
        s += d / max(l, 0.01) * ring;
    }
    return s * 0.11 * g.rain;
}

struct Coat { a: vec4f, b: vec4f };
fn layer_at(uv: vec2f, dx: vec2f, dy: vec2f, l: i32) -> Coat {
    return Coat(textureSampleGrad(tex_a, samp, uv, l, dx, dy), textureSampleGrad(tex_b, samp, uv, l, dx, dy));
}

/// The look of any point in the city. `o` is the point and `vo` the view direction inside the object.
fn surface(m_: u32, o: vec3f, no: vec3f, w: vec3f, vo: vec3f, ox: vec3f, oy: vec3f, uv0: vec2f, ux: vec2f, uy: vec2f, bumps: bool, id: u32) -> Surf {
    var m = m_;
    let inst = insts[id];
    let seed = inst.color.w;
    var s: Surf;
    let n = to_world(inst.model, no);
    s.normal = n; s.albedo = inst.color.rgb; s.rough = 0.5; s.metal = 0.0; s.emit = vec3f(0.0); s.coat = 0.0;
    var grid = vec2f(4.5, 3.4);
    if (m >= 100u) {
        let k = mats[m - 100u];
        if (k.kind == 6u) { m = 6u; grid = vec2f(4.5, 3.0); }
        else if (k.kind > 3u) { m = k.kind; }
        else {
            s.albedo = k.color; s.rough = k.rough; s.metal = k.metal; s.emit = k.color * k.glow;
            if (k.tex >= 0) {
                var a: vec4f; var b: vec4f;
                if (k.a == 0) { a = textureSampleGrad(pack_a, samp, uv0, k.tex, ux, uy); b = textureSampleGrad(pack_b, samp, uv0, k.tex, ux, uy); }
                else { a = textureSampleGrad(small_a, samp, uv0, k.tex, ux, uy); b = textureSampleGrad(small_b, samp, uv0, k.tex, ux, uy); }
                s.albedo *= a.rgb; s.rough *= b.z; s.metal *= b.w;
                let r = ux.x * uy.y - uy.x * ux.y;
                if (bumps && abs(r) > 1e-16) {
                    let t = (ox * uy.y - oy * ux.y) / r; let bt = (oy * ux.x - ox * uy.x) / r;
                    let h = (b.xy * 2.0 - 1.0) * k.bump;
                    let nm = normalize(no * sqrt(max(1.0 - dot(h, h), 0.05)) + normalize(t - no * dot(no, t) + 1e-9) * h.x - normalize(bt - no * dot(no, bt) + 1e-9) * h.y);
                    let world = to_world(inst.model, nm);
                    if (dot(world, world) > 0.5 && dot(world, world) < 1.5) { s.normal = world; }
                }
            }
            // Houses get their own paint, and everything outdoors is a little wet.
            if (inst.layer > 9.5) { s.albedo *= inst.color.rgb * 1.7; }
            if (k.kind == 1u) {
                // Skin and hair: soft light goes a little way in. Pores break up the shine.
                s.coat = -1.0;
                s.rough = clamp(s.rough * 1.05 + (noise3(o * 900.0) - 0.5) * 0.14, 0.42, 0.75);
                return s;
            }
            if (k.kind == 2u) {
                // Cloth never shines like plastic, not even in the rain.
                let weave = noise3(o * vec3f(420.0, 420.0, 420.0)) - 0.5;
                s.rough = clamp(0.62 + s.rough * 0.4 - 0.12 * g.rain, 0.55, 1.0);
                s.albedo *= 1.0 + weave * 0.25; s.coat = -0.3;
                return s;
            }
            if (k.kind == 3u) { s.coat = -2.0; s.rough = 0.55; s.albedo *= 0.8 + 0.5 * hash31(floor(w * 2.0)); return s; }
            let wet = clamp(s.normal.y * 0.6 + 0.45, 0.12, 1.0) * (1.0 - s.metal) * (0.12 + 0.88 * g.rain);
            s.rough = mix(s.rough, min(s.rough, 0.32), wet * 0.75); s.albedo *= 1.0 - 0.35 * wet;
            if (inst.layer > 2.5 && inst.layer < 3.5) {
                // Burnt.
                let ash = fbm3(o * 6.0);
                s.albedo = mix(vec3f(0.006), vec3f(0.07, 0.045, 0.03), smoothstep(0.4, 0.7, ash)); s.rough = 0.85; s.metal = 0.0; s.emit = vec3f(0.0);
            }
            return s;
        }
    }

    if (m <= 5u) {
        // Box mapping, in metres.
        let a = abs(no);
        var uv: vec2f; var dx: vec2f; var dy: vec2f; var t: vec3f; var b: vec3f;
        if (a.y > a.x && a.y > a.z) { uv = o.xz; dx = ox.xz; dy = oy.xz; t = vec3f(1, 0, 0); b = vec3f(0, 0, 1); }
        else if (a.x > a.z) { uv = o.zy; dx = ox.zy; dy = oy.zy; t = vec3f(0, 0, 1); b = vec3f(0, 1, 0); }
        else { uv = o.xy; dx = ox.xy; dy = oy.xy; t = vec3f(1, 0, 0); b = vec3f(0, 1, 0); }
        let k = 0.25;
        var c = layer_at(uv * k + seed, dx * k, dy * k, i32(m));
        var h = c.b.xy * 2.0 - 1.0;
        if (m != 4u) {
            // Scanned material, with the painted 8K one as fine detail on top.
            let l = array<i32, 6>(0, 1, 4, 2, 3, 2)[m];
            let q = array<f32, 6>(0.4, 0.34, 0.85, 0.5, 0.6, 0.4)[m];
            var sa = textureSampleGrad(pack_a, samp, uv * q, l, dx * q, dy * q);
            var sb = textureSampleGrad(pack_b, samp, uv * q, l, dx * q, dy * q);
            if (m != 1u && m != 2u) {
                // Another cut of the same picture, turned, in soft patches: the eye finds no pattern.
                let e = q * 0.71;
                let t = smoothstep(0.4, 0.55, fbm2(uv * 0.31 + 4.0));
                sa = mix(sa, textureSampleGrad(pack_a, samp, uv.yx * e + 0.37, l, dx.yx * e, dy.yx * e), t);
                let o2 = textureSampleGrad(pack_b, samp, uv.yx * e + 0.37, l, dx.yx * e, dy.yx * e);
                sb = mix(sb, vec4f(1.0 - o2.y, 1.0 - o2.x, o2.zw), t);
            }
            let fine = select(0.0, 1.0, m <= 1u);
            c.a = vec4f(sa.rgb * mix(1.0, 0.75 + 0.5 * c.a.w, fine), mix(sa.w, c.a.w, 0.25 * fine));
            h = (sb.xy * 2.0 - 1.0) * vec2f(1.0, -1.0) + h * 0.35 * fine;
            c.b.z = sb.z;
        }
        let grime = fbm2(uv * 0.23 + seed * 7.0);
        s.albedo = c.a.rgb * select(inst.color.rgb * 1.7, vec3f(1.0), m <= 1u) * mix(0.62, 1.12, grime);
        s.rough = c.b.z;
        s.metal = select(0.0, 0.85, m == 4u);
        if (m <= 1u && no.y > 0.5) {
            var puddle = wet_at(w) * mix(0.5, 1.0, g.rain);
            var damp = mix(0.16, 0.85, g.rain);
            if (m == 0u) {
                // Paint on the road: lane lines and crossings.
                let ax = abs(w.x);
                var line = step(abs(ax - 0.14), 0.06) + step(abs(ax - 6.55), 0.06);
                line *= step(abs(w.z + 30.0), 200.0) * step(8.0, abs(w.z + 30.0));
                line += step(abs(abs(w.z + 30.0) - 9.8), 1.5) * step(0.5, fract(w.x * 0.9)) * step(ax, 6.4);
                line += step(abs(abs(w.z + 30.0) - 12.1), 0.17) * step(ax, 6.4);
                let wear = smoothstep(0.3, 0.52, fbm2(w.xz * 2.6) + 0.25 * c.a.w);
                s.albedo = mix(s.albedo, vec3f(0.62, 0.6, 0.54), clamp(line, 0.0, 1.0) * wear * 0.85);
            } else { puddle *= 0.45 * g.rain; damp = mix(0.08, 0.7, g.rain); }
            // Water darkens the ground, fills the low parts first and lies flat.
            puddle = smoothstep(0.25, 0.75, puddle + (0.5 - c.a.w) * 0.7 * step(0.02, puddle));
            s.albedo *= mix(1.0, 0.42, damp) * mix(1.5, 1.0, g.rain);
            s.rough = mix(mix(s.rough, 0.3, damp), 0.025, puddle);
            h = mix(h * 0.8, ripples(w.xz), puddle);
            s.coat = puddle;
        } else if (no.y > 0.5) {
            s.rough = mix(s.rough, 0.16, 0.7 * g.rain); s.albedo *= 1.0 - 0.45 * g.rain;
        } else {
            // Rain running down the walls.
            let run = smoothstep(0.42, 0.6, fbm2(vec2f(uv.x * 3.0, uv.y * 0.12) + seed));
            s.rough = mix(s.rough, 0.3, run * 0.6 * g.rain); s.albedo *= 1.0 - run * mix(0.18, 0.35, g.rain);
        }
        let tw = normalize((inst.model * vec4f(t, 0.0)).xyz);
        let bw = normalize((inst.model * vec4f(b, 0.0)).xyz);
        s.normal = normalize(n + tw * h.x + bw * h.y);
    } else if (m == 6u || m == 15u) {
        let shop = m == 15u;
        let side = abs(no.x) > abs(no.z);
        let u = select(o.x, o.z, side); let du = select(vo.x, vo.z, side);
        var cu = u / 3.0; var cy = (o.y - grid.x) / grid.y;
        if (shop) { cu = u / 6.0; cy = o.y / 4.4; }
        let cell = vec2f(floor(cu), floor(cy) + select(0.0, 40.0, shop));
        s.emit = room(fract(cu), fract(cy), du / select(3.2, 6.0, shop), vo.y / 3.4, -dot(vo, no) / 3.2, cell, seed, shop) * select(0.75, 1.5, shop);
        s.albedo = vec3f(0.01); s.rough = 0.05;
        // Drops on the glass.
        let q = vec2f(u, o.y) * 55.0;
        let dr = vec2f(hash21(floor(q)), hash21(floor(q) + 9.0)) - 0.5;
        s.normal = normalize(n + (inst.model * vec4f(0.0, dr.y, 0.0, 0.0)).xyz * 0.05 * step(0.8, hash21(floor(q) + 4.0)));
        s.coat = 1.0;
    } else if (m == 7u) {
        // Car paint: coloured metal flakes under clear lacquer, with drops of water.
        s.metal = 0.6; s.rough = 0.27; s.coat = 1.0;
        let q = o * 62.0; let c = floor(q); let f = fract(q) - 0.5;
        let r = hash31(c);
        let l = length(f - (vec3f(r, fract(r * 7.0), fract(r * 13.0)) - 0.5) * 0.4);
        let near = 1.0 - smoothstep(0.004, 0.016, length(ox) + length(oy));
        let drop = step(0.62, fract(r * 31.0)) * smoothstep(0.34, 0.24, l) * near;
        s.normal = normalize(n + to_world(inst.model, normalize(f + 1e-3)) * drop * 0.2 * g.rain);
        s.albedo *= 0.85 + 0.15 * r;
        // Black doors with a name on police cars.
        let px = 0.5 * (length(ox) + length(oy));
        if (inst.layer > 0.5 && inst.layer < 1.5 && abs(o.x) > 0.75 && o.y < 0.86 && o.y > 0.2 && o.z > -0.95 && o.z < 0.6) {
            s.albedo = vec3f(0.012); s.metal = 0.1;
            let side = sign(o.x);
            let uv = vec2f(0.5 - side * (o.z + 0.12) / 1.0, 0.5 - (o.y - 0.6) / 0.25);
            if (all(uv > vec2f(0.05, 0.12)) && all(uv < vec2f(0.95, 0.88))) {
                let t = textureSampleLevel(tex_sign, clampy, uv, 14, 0.0).r;
                s.albedo = mix(s.albedo, vec3f(0.75), t); s.metal *= 1.0 - t;
            }
        }
        if (inst.layer > 2.5) {
            let ash = fbm3(o * 5.0);
            s.albedo = mix(vec3f(0.008), vec3f(0.09, 0.05, 0.03), smoothstep(0.4, 0.7, ash)); s.metal = 0.0; s.rough = 0.8; s.coat = 0.0;
        }
    } else if (m == 8u) {
        s.albedo = vec3f(0.006, 0.008, 0.01); s.rough = 0.04; s.coat = 1.0;
    } else if (m == 9u) {
        if (inst.layer > 1.5) {
            // Woven straps across a vest.
            let strap = smoothstep(0.35, 0.45, abs(fract(o.y * 21.0) - 0.5) * 2.0);
            let stitch = 0.8 + 0.2 * step(0.5, fract(o.x * 26.0));
            s.albedo = inst.color.rgb * mix(0.5, 0.7, strap) * stitch * (0.7 + 0.5 * noise3(o * 9.0)); s.rough = 0.58;
            s.normal = normalize(n + (inst.model * vec4f(0.0, cos(o.y * 21.0 * 6.283) * 0.14, 0.0, 0.0)).xyz);
        } else {
            let groove = step(0.75, fract(atan2(o.y, o.z) * 9.0)) * step(0.3, abs(o.y * o.y + o.z * o.z) * 9.0);
            s.albedo = vec3f(0.018) * (1.0 - 0.5 * groove); s.rough = 0.55;
        }
    } else if (m == 10u) {
        s.albedo = vec3f(0.62, 0.63, 0.66); s.metal = 1.0; s.rough = 0.18;
    } else if (m == 11u) {
        s.emit = inst.color.rgb * inst.glow * select(1.0, 0.0, inst.layer > 6.5 && g.day > 0.5); s.albedo = vec3f(0.3); s.rough = 0.3;
    } else if (m == 12u && inst.layer > 50.0) {
        // A big advertising screen, made of small lamps.
        let uv = vec2f(o.x + 0.5, 0.5 - o.y);
        let q = floor(uv * vec2f(192.0, 108.0)); let u = (q + 0.5) / vec2f(192.0, 108.0);
        let tt = g.time * 0.22 + seed;
        let a = noise2(u * vec2f(3.0, 2.0) + vec2f(tt, -tt * 0.7)); let b = noise2(u * 4.0 - tt + a * 2.0);
        var c = mix(vec3f(0.10, 0.03, 0.42), vec3f(0.95, 0.12, 0.45), smoothstep(0.25, 0.75, a)) + vec3f(0.05, 0.55, 0.85) * smoothstep(0.5, 0.9, b);
        let ring = abs(length((u - vec2f(0.5, 0.42)) * vec2f(1.78, 1.0)) - 0.24 - 0.02 * sin(g.time));
        c += vec3f(1.0, 0.85, 0.95) * smoothstep(0.03, 0.0, ring) * 1.2;
        let tv = (u - vec2f(0.16, 0.7)) / vec2f(0.68, 0.24);
        if (all(tv > vec2f(0.03, 0.1)) && all(tv < vec2f(0.97, 0.9))) { c = mix(c * 0.7, vec3f(1.6), textureSampleLevel(tex_sign, clampy, tv, 0, 0.0).r); }
        let f = fract(uv * vec2f(192.0, 108.0)) - 0.5;
        let near = 1.0 - smoothstep(0.004, 0.012, length(ox) + length(oy));
        s.emit = c * mix(1.0, 1.7 * smoothstep(0.5, 0.25, length(f)), near) * inst.glow * step(0.5, no.z);
        s.albedo = vec3f(0.02); s.rough = 0.3;
    } else if (m == 12u) {
        let uv = vec2f(o.x + 0.5, 0.5 - o.y);
        let t = textureSampleLevel(tex_sign, clampy, uv, i32(inst.layer), 0.0);
        let back = select(0.0, 1.0, no.z > 0.5);
        let core = smoothstep(0.35, 0.75, t.r);
        s.emit = (inst.color.rgb * (t.r * 1.6 + t.g * 0.55) + vec3f(1.0) * core * 0.5 * inst.color.rgb) * inst.glow * back;
        s.albedo = vec3f(0.015); s.rough = 0.22; s.coat = 1.0;
    } else if (m == 13u) {
        s.albedo = inst.color.rgb * 0.0 + vec3f(0.03); s.rough = 0.45;
    } else if (m == 14u) {
        let q = o * 170.0;
        let fold = vec3f(noise3(o * 19.0) - 0.5, noise3(o * 27.0 + 5.0) - 0.5, noise3(o * 19.0 + 9.0) - 0.5);
        s.normal = normalize(n + to_world(inst.model, fold + 1e-4) * length(fold) * 0.9);
        s.albedo = inst.color.rgb * (0.75 + 0.35 * noise3(o * 14.0)) * (0.85 + 0.15 * step(0.5, fract(q.x + q.y)));
        s.rough = 0.62;
    } else if (m == 16u) {
        s.emit = vec3f(1.0, 0.93, 0.82) * 26.0 * inst.glow; s.albedo = vec3f(0.5); s.rough = 0.1; s.coat = 1.0;
    } else if (m == 17u) {
        s.emit = vec3f(1.0, 0.03, 0.02) * (0.25 + 5.0 * inst.glow); s.albedo = vec3f(0.3, 0.01, 0.01); s.rough = 0.12; s.coat = 1.0;
    }
    return s;
}

fn light_at(l: Light, p: vec3f) -> vec4f {
    // xyz: direction to the light, w: strength after distance and cone.
    let d = l.pos - p;
    let d2 = dot(d, d);
    let r2 = l.radius * l.radius;
    if (d2 > r2) { return vec4f(0.0, 1.0, 0.0, 0.0); }
    let q = d2 / r2;
    let dir = d / sqrt(d2);
    var a = (1.0 - q * q) * (1.0 - q * q) / (d2 + 0.25);
    if ((l.kind & 1u) != 0u) { a *= smoothstep(l.cone, l.cone + 0.16, dot(-dir, l.dir)); }
    return vec4f(dir, a);
}
