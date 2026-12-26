// Real ray tracing, done by the graphics card's ray tracing hardware.
@group(2) @binding(0) var world: acceleration_structure;

fn occluded(o: vec3f, d: vec3f, far: f32) -> bool {
    var q: ray_query;
    rayQueryInitialize(&q, world, RayDesc(0x05u, 1u, 0.02, max(far, 0.021), o, d));
    rayQueryProceed(&q);
    return rayQueryGetCommittedIntersection(&q).kind != RAY_QUERY_INTERSECTION_NONE;
}

fn radiance(o: vec3f, d: vec3f, far: f32, cone: f32) -> vec4f {
    var q: ray_query;
    rayQueryInitialize(&q, world, RayDesc(0x01u, 0xffu, 0.02, far, o, d));
    rayQueryProceed(&q);
    let h = rayQueryGetCommittedIntersection(&q);
    if (h.kind == RAY_QUERY_INTERSECTION_NONE) { return vec4f(sky(d), far); }
    let id = h.instance_custom_data;
    let inst = insts[id];
    let f = inst.first_index + h.primitive_index * 3u;
    let i = vec3u(idx[f], idx[f + 1u], idx[f + 2u]) + inst.base_vertex;
    let b = vec3f(1.0 - h.barycentrics.x - h.barycentrics.y, h.barycentrics);
    let v0 = verts[i.x * 3u]; let v1 = verts[i.y * 3u]; let v2 = verts[i.z * 3u];
    let po = v0.xyz * b.x + v1.xyz * b.y + v2.xyz * b.z;
    let no = normalize(verts[i.x * 3u + 1u].xyz * b.x + verts[i.y * 3u + 1u].xyz * b.y + verts[i.z * 3u + 1u].xyz * b.z);
    let uv = verts[i.x * 3u + 2u].xy * b.x + verts[i.y * 3u + 2u].xy * b.y + verts[i.z * 3u + 2u].xy * b.z;
    let p = o + d * h.t;
    let vo = vec3f(dot(inst.model[0].xyz, d), dot(inst.model[1].xyz, d), dot(inst.model[2].xyz, d));
    let foot = vec3f(0.004 + h.t * (0.0012 + cone));
    var s = surface(bitcast<u32>(v0.w), po, no, p, normalize(vo), foot, foot.zxy * vec3f(1, -1, 1), uv, vec2f(foot.x, 0.0), vec2f(0.0, foot.x), false, id);
    s.emit *= g.emit;
    if (dot(s.normal, d) > 0.0) { s.normal = -s.normal; }
    return vec4f(shade_far(s, p, bitcast<u32>(v0.w), cone), h.t);
}
