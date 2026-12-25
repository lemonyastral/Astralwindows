// For graphics cards without ray tracing: the same questions answered from what is already on the screen.
fn screen_of(p: vec3f) -> vec3f {
    let c = g.view_proj * vec4f(p, 1.0);
    return vec3f(c.xy / c.w * vec2f(0.5, -0.5) + 0.5, c.w);
}
fn march(o: vec3f, d: vec3f, far: f32, steps: i32) -> vec3f {
    for (var i = 1; i <= steps; i++) {
        let t = far * pow(f32(i) / f32(steps), 1.8);
        let s = screen_of(o + d * t);
        if (s.z < 0.05 || any(s.xy < vec2f(0.0)) || any(s.xy > vec2f(1.0))) { break; }
        let z = textureLoad(g3, vec2i(s.xy * g.res), 0).z;
        if (z > 0.0 && s.z > z + 0.03 && s.z < z + 0.35 + t * 0.12) { return vec3f(s.xy, t); }
    }
    return vec3f(-1.0);
}
fn occluded(o: vec3f, d: vec3f, far: f32) -> bool { return march(o, d, min(far, 3.0), 12).z > 0.0; }
fn radiance(o: vec3f, d: vec3f, far: f32, cone: f32) -> vec4f {
    let h = march(o, d, min(far, 50.0), 32);
    if (h.z < 0.0) { return vec4f(sky(d) * 0.8 + vec3f(0.008), far); }
    let c = vec2i(h.xy * g.res);
    let a = textureLoad(g0, c, 0); let n = textureLoad(g1, c, 0);
    var s: Surf;
    s.albedo = a.rgb; s.metal = a.w; s.normal = n.xyz; s.rough = n.w; s.emit = textureLoad(g2, c, 0).rgb; s.coat = 0.0;
    return vec4f(shade_far(s, o + d * h.z, 0u, cone), h.z);
}
