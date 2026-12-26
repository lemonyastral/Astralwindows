struct V { @builtin(position) pos: vec4f, @location(0) o: vec3f, @location(1) n: vec3f, @location(2) w: vec3f, @location(3) now: vec4f, @location(4) before: vec4f, @location(5) @interpolate(flat) id: u32, @location(6) @interpolate(flat) mat: u32, @location(7) uv: vec2f };

@vertex fn vs(@location(0) p: vec3f, @location(1) m: u32, @location(2) n: vec3f, @location(3) uv: vec2f, @builtin(instance_index) id: u32) -> V {
    var v: V;
    let w = insts[id].model * vec4f(p, 1.0);
    v.w = w.xyz; v.o = p; v.n = n; v.uv = uv; v.id = id; v.mat = m;
    v.now = g.view_proj * w;
    v.before = g.prev_view_proj * (insts[id].prev * vec4f(p, 1.0));
    v.pos = v.now + vec4f(g.jitter * v.now.w, 0.0, 0.0);
    return v;
}

struct Out { @location(0) a: vec4f, @location(1) n: vec4f, @location(2) e: vec4f, @location(3) m: vec4f };

@fragment fn fs(v: V) -> Out {
    let d = v.w - g.cam;
    let mm = insts[v.id].model;
    let vo = normalize(vec3f(dot(mm[0].xyz, d), dot(mm[1].xyz, d), dot(mm[2].xyz, d)));
    var s = surface(v.mat, v.o, normalize(v.n), v.w, vo, dpdx(v.o), dpdy(v.o), v.uv, dpdx(v.uv), dpdy(v.uv), true, v.id);
    // Some thin parts have no usable direction. They get the one of the triangle itself.
    if (!(dot(s.normal, s.normal) > 0.5 && dot(s.normal, s.normal) < 1.5)) { s.normal = normalize(cross(dpdy(v.w), dpdx(v.w)) + vec3f(0.0, 1e-9, 0.0)); }
    s.emit *= g.emit;
    // Leaves and thin sheets are seen from both sides.
    if (dot(s.normal, d) > 0.0 && s.coat < -1.5) { s.normal = -s.normal; }
    var o: Out;
    // Where the surface normal changes a lot within one pixel, the surface looks rougher.
    let nn = normalize(v.n); let var_ = dot(dpdx(nn), dpdx(nn)) + dot(dpdy(nn), dpdy(nn));
    o.a = vec4f(s.albedo, s.metal);
    o.n = vec4f(s.normal, clamp(sqrt(s.rough * s.rough + clamp(var_ * 0.5, 0.0, 0.12)), 0.02, 1.0));
    o.e = vec4f(s.emit, s.coat);
    let a = v.now.xy / v.now.w; let b = v.before.xy / v.before.w;
    o.m = vec4f((a - b) * vec2f(0.5, -0.5), v.now.w, 1.0);
    return o;
}
