// Puts light, reflections, fog and the explosion together.
@group(1) @binding(0) var g0: texture_2d<f32>;
@group(1) @binding(1) var g1: texture_2d<f32>;
@group(1) @binding(2) var g2: texture_2d<f32>;
@group(1) @binding(3) var g3: texture_2d<f32>;
@group(1) @binding(4) var gz: texture_depth_2d;
@group(1) @binding(5) var direct: texture_2d<f32>;
@group(1) @binding(6) var bounce: texture_2d<f32>;
@group(1) @binding(7) var mirror: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}

fn env_f(f0: vec3f, rough: f32, nv: f32) -> vec3f {
    let r = rough * vec4f(-1.0, -0.0275, -0.572, 0.022) + vec4f(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2f(-1.04, 1.04) * a + r.zw;
    return f0 * ab.x + ab.y;
}

fn fire(x: f32) -> vec3f {
    return vec3f(1.0, 0.32, 0.06) * smoothstep(0.05, 0.5, x) * 1.5 + vec3f(1.0, 0.5, 0.12) * smoothstep(0.4, 0.95, x) * 3.6 + vec3f(1.0, 0.78, 0.42) * smoothstep(0.85, 1.35, x) * 10.0;
}

// The fireball: a cloud with real depth, walked through step by step.
fn blast(ro: vec3f, rd: vec3f, far: f32, jit: f32) -> vec4f {
    let t = g.blast_age;
    if (t <= 0.0 || t > 9.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let grow = 5.2 * (1.0 - exp(-t * 3.4)) + t * 0.35;
    let mid = g.blast + vec3f(0.0, 0.7 + grow * 0.5 + t * 0.9, 0.0);
    let bound = grow * 1.35;
    let oc = ro - mid; let b = dot(oc, rd); let h = b * b - dot(oc, oc) + bound * bound;
    if (h < 0.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let a0 = max(-b - sqrt(h), 0.0); let a1 = min(-b + sqrt(h), far);
    if (a1 <= a0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let n = 44; let dt = (a1 - a0) / f32(n);
    var col = vec3f(0.0); var tr = 1.0;
    let cool = exp(-t * 1.15);
    for (var i = 0; i < n; i++) {
        let p = ro + rd * (a0 + (f32(i) + jit) * dt);
        let q = (p - mid) / grow;
        let up = vec3f(0.0, t * 0.9, 0.0);
        let w = fbm3(p * 0.85 - up * 0.7 + 3.0);
        let f = fbm3(p * 1.5 - up + w * 2.2);
        let d = 1.0 - length(q * vec3f(1.0, 0.88, 1.0)) + (f - 0.47) * 1.5;
        if (d <= 0.02) { continue; }
        let dens = smoothstep(0.02, 0.35, d) * mix(0.16, 1.5, exp(-t * 0.75)) * (1.0 - smoothstep(4.0, 9.0, t));
        let heat = clamp(d * 1.45 + (f - 0.4) * 1.1, 0.0, 1.4) * cool * 1.35 - (1.0 - cool) * 0.28;
        let smoke = vec3f(0.05, 0.043, 0.045) * (0.5 + 1.2 * clamp(q.y + 0.4, 0.0, 1.0)) + vec3f(0.5, 0.13, 0.03) * cool * 0.35;
        let e = fire(heat) + smoke;
        let s = 1.0 - exp(-dens * dt);
        col += tr * s * e; tr *= 1.0 - s;
        if (tr < 0.02) { break; }
    }
    return vec4f(col, tr);
}

@fragment fn fs(@builtin(position) fp: vec4f) -> @location(0) vec4f {
    let c = vec2i(fp.xy);
    let z = textureLoad(gz, c, 0);
    let ndc = vec2f(fp.x / g.res.x * 2.0 - 1.0, 1.0 - fp.y / g.res.y * 2.0) - g.jitter;
    let q = g.inv_view_proj * vec4f(ndc, max(z, 1e-6), 1.0);
    let p = q.xyz / q.w;
    let rd = normalize(p - g.cam);
    var far = 400.0;
    var col = sky(rd);
    if (z > 0.0) {
        far = distance(p, g.cam);
        let a = textureLoad(g0, c, 0); let n = textureLoad(g1, c, 0); let coat = textureLoad(g2, c, 0).w;
        let nv = max(dot(n.xyz, -rd), 0.02);
        let f0 = mix(vec3f(0.04), a.rgb, a.w);
        let b = textureLoad(bounce, c, 0).rgb; let m = textureLoad(mirror, c, 0).rgb;
        var f = env_f(f0, n.w, nv);
        if (coat > 0.0 && n.w > 0.1) { f = vec3f(0.06 + 0.86 * pow(1.0 - nv, 4.2)) * coat + env_f(f0, n.w, nv) * 0.55; }
        col = textureLoad(direct, c, 0).rgb + a.rgb * (1.0 - a.w) * b + m * f;
    }
    // Wet air that lights up round every lamp.
    let sig = 0.006;
    var fog = vec3f(0.0);
    let jit = fract(52.9829189 * fract(dot(fp.xy + 5.588238 * f32(g.frame % 64u), vec2f(0.06711056, 0.00583715))));
    for (var i = 0u; i < g.lights; i++) {
        let l = lights[i];
        let to = l.pos - g.cam; let along = dot(to, rd);
        let h = sqrt(max(dot(to, to) - along * along, 0.02));
        if (h > l.radius) { continue; }
        if ((l.kind & 1u) == 0u) {
            let e = min(far, along + l.radius);
            let k = (atan((e - along) / h) - atan(-along / h)) / h * pow(1.0 - h / l.radius, 2.0);
            fog += l.color * max(k, 0.0) * sig * 0.09 * exp(-max(along, 0.0) * 0.012);
        } else {
            let e = min(far, along + l.radius); let s = max(along - l.radius, 0.0);
            let dt = (e - s) / 10.0;
            if (dt <= 0.0) { continue; }
            for (var j = 0; j < 10; j++) {
                fog += l.color * light_at(l, g.cam + rd * (s + (f32(j) + jit) * dt)).w * dt * sig * 0.1;
            }
        }
    }
    if (g.day > 0.5) {
        // Far away things take the colour of the sky near the horizon, warmer towards the sun.
        let far_sky = sky(normalize(vec3f(rd.x, 0.07, rd.z))) * 0.8;
        let warm = pow(max(dot(rd, g.sun), 0.0), 8.0);
        if (z > 0.0) { col = mix(col, far_sky, 1.0 - exp(-far * 0.0013)); }
        col += fog * 0.35 + g.sun_color * warm * 0.035 * (1.0 - exp(-far * 0.012));
        let e = blast(g.cam, rd, far, jit);
        return vec4f(min(valid(col * e.a + e.rgb), vec3f(60.0)), 1.0);
    }
    let haze = 1.0 - exp(-far * 0.0105 * exp(-max(rd.y, 0.0) * 3.0));
    col = mix(col, vec3f(0.017, 0.015, 0.024), haze) + fog;
    let e = blast(g.cam, rd, far, jit);
    col = col * e.a + e.rgb;
    return vec4f(min(valid(col), vec3f(60.0)), 1.0);
}
