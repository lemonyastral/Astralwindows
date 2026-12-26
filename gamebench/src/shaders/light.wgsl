// Light, shadows, bounced light and reflections.
@group(1) @binding(0) var g0: texture_2d<f32>;
@group(1) @binding(1) var g1: texture_2d<f32>;
@group(1) @binding(2) var g2: texture_2d<f32>;
@group(1) @binding(3) var g3: texture_2d<f32>;
@group(1) @binding(4) var gz: texture_depth_2d;

fn shade_far(s: Surf, p: vec3f, m: u32, cone: f32) -> vec3f {
    var e = s.emit;
    // Small lamps already shine through their own light; counting them twice would sparkle.
    if ((m == 11u || m == 16u) && cone > 0.02) { e = min(e, vec3f(1.0)) * 0.3; }
    var c = e;
    for (var i = 0u; i < g.lights; i++) {
        let a = light_at(lights[i], p);
        c += s.albedo * lights[i].color * a.w * max(dot(s.normal, a.xyz), 0.0) / PI;
    }
    if (g.day > 0.5) {
        let nl = dot(s.normal, g.sun);
        if (nl > 0.0 && !occluded(p + s.normal * 0.03, g.sun, 250.0)) { c += s.albedo * g.sun_color * nl / PI; }
        c += s.albedo * vec3f(0.07, 0.078, 0.09);
    } else { c += s.albedo * vec3f(0.03, 0.029, 0.038); }
    // Fog hides what is far away in the reflection too.
    return c;
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}

var<private> rng: u32;
fn rand() -> f32 { rng = pcg(rng); return f32(rng) / 4294967296.0; }

fn basis(n: vec3f) -> mat3x3f {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z); let b = n.x * n.y * a;
    return mat3x3f(vec3f(1.0 + s * n.x * n.x * a, s * b, -s * n.x), vec3f(b, s + n.y * n.y * a, -n.y), n);
}
fn ggx(nh: f32, a: f32) -> f32 { let d = nh * nh * (a * a - 1.0) + 1.0; return a * a / (PI * d * d); }
fn smith(nl: f32, nv: f32, a: f32) -> f32 { let k = a * 0.5 + 0.001; return 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k)); }

struct Out { @location(0) direct: vec4f, @location(1) bounce: vec4f, @location(2) mirror: vec4f };

@fragment fn fs(@builtin(position) fp: vec4f) -> Out {
    var o: Out;
    let c = vec2i(fp.xy);
    let z = textureLoad(gz, c, 0);
    if (z <= 0.0) { return o; }
    let ndc = vec2f(fp.x / g.res.x * 2.0 - 1.0, 1.0 - fp.y / g.res.y * 2.0) - g.jitter;
    let q = g.inv_view_proj * vec4f(ndc, z, 1.0);
    let p = q.xyz / q.w;
    let ga = textureLoad(g0, c, 0); let gn = textureLoad(g1, c, 0); let ge = textureLoad(g2, c, 0);
    let v = normalize(g.cam - p);
    var n = normalize(gn.xyz);
    n = normalize(n + v * max(0.0, 0.03 - dot(n, v)));
    let rough = gn.w; let a = max(rough * rough, 0.003);
    let coat = ge.w;
    let f0 = mix(vec3f(0.04), ga.rgb, ga.w);
    let diff = ga.rgb * (1.0 - ga.w);
    let nv = max(dot(n, v), 0.02);
    rng = pcg(u32(c.x) + pcg(u32(c.y) + pcg(g.frame)));
    let start = p + n * (0.008 + 0.0006 * distance(p, g.cam));

    var best = array<vec4f, 4>(vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0));
    var who = array<u32, 4>(0u, 0u, 0u, 0u);
    var sum = ge.rgb;
    for (var i = 0u; i < g.lights; i++) {
        let l = lights[i];
        let at = light_at(l, p);
        let nl = dot(n, at.xyz);
        if (at.w <= 0.0 || nl <= 0.0) { continue; }
        let h = normalize(at.xyz + v); let nh = max(dot(n, h), 0.0); let vh = max(dot(v, h), 0.0);
        // A lamp is not a dot: its size widens the highlight.
        let wide = clamp(a + 0.09 / (1.0 + distance(l.pos, p)), 0.0, 1.0);
        let f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
        var spec = f * ggx(nh, wide) * smith(nl, nv, wide) * pow(a / wide, 2.0);
        if (coat > 0.0 && rough > 0.1) { let cw = 0.02; spec += (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * min(ggx(nh, cw), 60.0) * 0.25 * coat; }
        if ((l.kind & 2u) != 0u) { spec *= smoothstep(0.3, 0.55, rough); }
        var r = l.color * at.w * nl * (diff / PI + spec);
        var e = vec4f(r, dot(r, vec3f(0.3, 0.6, 0.1)));
        var id = i;
        for (var k = 0; k < 4; k++) {
            if (e.w > best[k].w) { let t = best[k]; let ti = who[k]; best[k] = e; who[k] = id; e = t; id = ti; }
        }
        sum += e.rgb * 0.75;
    }
    for (var k = 0; k < 4; k++) {
        if (best[k].w < 1e-4) { break; }
        let l = lights[who[k]];
        let j = vec3f(rand(), rand(), rand()) * 2.0 - 1.0;
        let to = l.pos + j * select(0.13, 0.5, (l.kind & 2u) != 0u) - start;
        let len = length(to);
        if (!occluded(start, to / len, len - 0.25)) { sum += best[k].rgb; }
    }
    if (g.day > 0.5) {
        let j = vec3f(rand(), rand(), rand()) - 0.5;
        let sd = normalize(g.sun + j * 0.006);
        let raw = dot(n, sd);
        // Skin lets some light round the edge, and leaves let it through.
        var nl = max(raw, 0.0); var tint = vec3f(1.0);
        if (coat < -1.5) { nl = max(raw, 0.0) * 0.75 + max(-raw, 0.0) * 0.6; tint = select(vec3f(1.0), vec3f(1.25, 1.35, 0.35), raw < 0.0); }
        else if (coat < -0.7) { nl = max((raw + 0.3) / 1.3, 0.0); tint = mix(vec3f(1.0, 0.42, 0.28), vec3f(1.0), smoothstep(0.0, 0.45, raw)); }
        if (nl > 0.0 && !occluded(start + select(vec3f(0.0), sd * 0.03 + n * 0.02, coat < 0.0), sd, 250.0)) {
            let h = normalize(sd + v); let nh = max(dot(n, h), 0.0); let vh = max(dot(v, h), 0.0);
            let wide = max(a, 0.004);
            let f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
            var spec = f * min(ggx(nh, wide), 120.0) * smith(max(raw, 0.02), nv, wide);
            if (coat > 0.0 && rough > 0.1) { spec += (0.04 + 0.96 * pow(1.0 - vh, 5.0)) * min(ggx(nh, 0.006), 160.0) * 0.25 * coat; }
            sum += g.sun_color * nl * (diff / PI * tint + spec * step(0.0, raw));
        }
    }
    o.direct = vec4f(min(valid(sum), vec3f(60.0)), 1.0);

    // One bounce of light from everything around.
    let rays = u32(g.rays);
    var bounced = vec4f(0.0);
    for (var i = 0u; i < rays; i++) {
        let r1 = rand(); let r2 = rand() * 2.0 * PI;
        let bd = normalize(basis(n) * vec3f(sqrt(r1) * cos(r2), sqrt(r1) * sin(r2), sqrt(1.0 - r1)));
        let b = radiance(start, bd, 180.0, 0.3);
        bounced += vec4f(min(b.rgb, vec3f(4.0)), clamp(b.w, 0.0, 40.0));
    }
    o.bounce = bounced / g.rays;

    // Reflection. Very rough surfaces reuse the bounced light instead.
    var mr = rough;
    if (coat > 0.0 && rough > 0.1) { mr = 0.05; }
    let nm = select(n, n, coat > 0.0);
    if (mr < 0.55) {
        let ma = mr * mr;
        var mirrored = vec4f(0.0);
        for (var i = 0u; i < rays; i++) {
        let u = rand() * 0.92; let ph = rand() * 2.0 * PI;
        let ct = sqrt((1.0 - u) / (1.0 + (ma * ma - 1.0) * u)); let st = sqrt(max(0.0, 1.0 - ct * ct));
        let h = normalize(basis(nm) * vec3f(st * cos(ph), st * sin(ph), ct));
        var rd = reflect(-v, h);
        if (dot(rd, n) < 0.0) { rd = reflect(rd, n); }
        let r = radiance(start, rd, 160.0, ma);
        let fog = (1.0 - exp(-r.w * 0.009)) * (1.0 - g.day);
        mirrored += vec4f(min(mix(r.rgb, vec3f(0.017, 0.015, 0.024), fog), vec3f(14.0)), r.w);
        }
        o.mirror = mirrored / g.rays;
    } else {
        o.mirror = vec4f(o.bounce.rgb, 40.0);
    }
    o.bounce = vec4f(valid(o.bounce.rgb), o.bounce.w); o.mirror = vec4f(valid(o.mirror.rgb), o.mirror.w);
    return o;
}

// Car windows: you see through them, and they mirror the street.
struct G { @builtin(position) pos: vec4f, @location(0) w: vec3f, @location(1) n: vec3f, @location(2) o: vec3f, @location(3) @interpolate(flat) id: u32 };
@vertex fn vs_glass(@location(0) p: vec3f, @location(2) n: vec3f, @builtin(instance_index) id: u32) -> G {
    var v: G;
    let w = insts[id].model * vec4f(p, 1.0);
    v.id = id; v.w = w.xyz; v.o = p; v.n = to_world(insts[id].model, n);
    v.pos = g.view_proj * w; v.pos += vec4f(g.jitter * v.pos.w, 0.0, 0.0);
    return v;
}
@fragment fn fs_glass(v: G) -> @location(0) vec4f {
    let d = normalize(v.w - g.cam);
    var n = normalize(v.n);
    if (dot(n, d) > 0.0) { n = -n; }
    // Rain drops.
    let q = v.o * 55.0; let c = floor(q); let f = fract(q) - 0.5; let r = hash31(c);
    let near = 1.0 - smoothstep(0.004, 0.02, length(dpdx(v.o)) + length(dpdy(v.o)));
    let drop = step(0.6, r) * smoothstep(0.36, 0.2, length(f)) * near * g.rain;
    n = normalize(n + f * drop * 0.7);
    let fr = 0.05 + 0.95 * pow(1.0 - max(dot(n, -d), 0.0), 5.0);
    let start = v.w + n * 0.02;
    var c0 = min(radiance(start, reflect(d, n), 120.0, 0.001).rgb, vec3f(12.0)) * fr;
    for (var i = 0u; i < g.lights; i++) {
        let l = lights[i]; let at = light_at(l, v.w);
        if (at.w <= 0.0) { continue; }
        let h = normalize(at.xyz - d);
        c0 += l.color * at.w * min(ggx(max(dot(n, h), 0.0), 0.012), 300.0) * 0.012 * max(dot(n, at.xyz), 0.0);
    }
    let fog = exp(-distance(v.w, g.cam) * 0.0105);
    // Shop windows are clear, car windows are tinted.
    let shop = insts[v.id].layer > 4.5;
    return vec4f(valid(min(c0, vec3f(20.0))) * mix(fog, 1.0, g.day), select(0.32, 0.05, shop) + 0.6 * fr + drop * 0.08);
}
