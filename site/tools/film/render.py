"""Path traced film of the computer, from the web page's own movement. usage: render.py out size spp f0 f1 step"""
import base64, json, math, os, sys
import bpy, bmesh, numpy as np
from mathutils import Matrix, Vector
out, W, SPP = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
frames = [int(x) for x in sys.argv[4].split(',')] if ',' in sys.argv[4] or len(sys.argv) < 6 else list(range(int(sys.argv[4]), int(sys.argv[5])))
D = '/home/claude/film/'
S = json.load(open(D + 'scene.json'))
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
C = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
M4 = lambda a: Matrix([a[i::4] for i in range(4)])
imgs = {}
def image(t, data=False):
    k = (t[0], data)
    if k not in imgs:
        im = bpy.data.images.load(D + f'tex/{t[0]}.png', check_existing=False)
        if data: im.colorspace_settings.name = 'Non-Color'
        imgs[k] = im
    return imgs[k]
def rgb_glow(nt, strength):
    """Astral's own colours: pink, violet and blue, soft along the height."""
    g = nt.nodes.new('ShaderNodeNewGeometry'); x = nt.nodes.new('ShaderNodeSeparateXYZ'); nt.links.new(g.outputs['Position'], x.inputs[0])
    m = nt.nodes.new('ShaderNodeMapRange'); m.inputs[1].default_value, m.inputs[2].default_value = -2.9, 2.2
    a = nt.nodes.new('ShaderNodeMath'); a.operation = 'MULTIPLY_ADD'; a.inputs[1].default_value = .55; nt.links.new(x.outputs[1], a.inputs[0]); nt.links.new(x.outputs[2], a.inputs[2]); nt.links.new(a.outputs[0], m.inputs[0])
    r = nt.nodes.new('ShaderNodeValToRGB'); e = r.color_ramp.elements
    e[0].position, e[0].color = 0, (.02, .22, 1, 1); e[1].position, e[1].color = 1, (1, .03, .42, 1)
    n = e.new(.5); n.color = (.22, .04, 1, 1); nt.links.new(m.outputs[0], r.inputs[0])
    return r.outputs[0]
cache = {}
def material(m):
    key = json.dumps({k: v for k, v in m.items() if k not in ('geo', 'name')}, sort_keys=True)
    if key in cache: return cache[key]
    n = m['mat'] or ''
    mat = bpy.data.materials.new(n or 'm'); mat.use_nodes = True; nt = mat.node_tree; L = nt.links
    p = nt.nodes['Principled BSDF']
    col = (m.get('color') or [1, 1, 1])
    p.inputs['Base Color'].default_value = (*col, 1)
    p.inputs['Roughness'].default_value = max(.12, m.get('rough') if m.get('rough') is not None else .5)
    p.inputs['Metallic'].default_value = m.get('metal') or 0
    uvn = None
    def tex(t, data=False):
        x = nt.nodes.new('ShaderNodeTexImage'); x.image = image(t, data); x.interpolation = 'Cubic'
        if t[1]:  # canvas pictures are stored the other way up than glTF ones
            pass
        return x
    def mul(sock, c):
        x = nt.nodes.new('ShaderNodeMix'); x.data_type = 'RGBA'; x.blend_type = 'MULTIPLY'; x.inputs[0].default_value = 1
        L.new(sock, x.inputs[6]); x.inputs[7].default_value = (*c, 1); return x.outputs[2]
    if m.get('map'): L.new(mul(tex(m['map']).outputs[0], col), p.inputs['Base Color'])
    for k, ch, inp in (('rm', 1, 'Roughness'), ('mm', 2, 'Metallic')):
        if m.get(k):
            s = nt.nodes.new('ShaderNodeSeparateColor'); L.new(tex(m[k], True).outputs[0], s.inputs[0])
            q = nt.nodes.new('ShaderNodeMath'); q.operation = 'MULTIPLY'; q.inputs[1].default_value = {'rm': m['rough'], 'mm': m['metal']}[k] or 0
            L.new(s.outputs[ch], q.inputs[0]); L.new(q.outputs[0], p.inputs[inp])
    nrm = None
    if m.get('nm'):
        x = nt.nodes.new('ShaderNodeNormalMap'); x.inputs[0].default_value = (m.get('ns') or [1])[0]; L.new(tex(m['nm'], True).outputs[0], x.inputs[1]); nrm = x.outputs[0]
    if n in ('RGB_ring', 'RGB_strip'):
        L.new(rgb_glow(nt, 1), p.inputs['Emission Color']); p.inputs['Emission Strength'].default_value = 5.5 if n == 'RGB_ring' else 4.0
        p.inputs['Base Color'].default_value = (.02, .02, .03, 1)
        for l in list(p.inputs['Base Color'].links): L.remove(l)
    elif m.get('eg'):
        L.new(tex(m['eg']).outputs[0], p.inputs['Emission Color']); p.inputs['Emission Strength'].default_value = min(1.6, m.get('emi') or 1) * (.3 if 'gskill' in n else 1)
    if n == 'case':
        p.inputs['Base Color'].default_value = (.72, .73, .78, 1); p.inputs['Metallic'].default_value = 0
        for i in ('Base Color', 'Metallic', 'Roughness'):
            for l in list(p.inputs[i].links): L.remove(l)
        p.inputs['Roughness'].default_value = .38; p.inputs['Coat Weight'].default_value = .25; p.inputs['Coat Roughness'].default_value = .15
        # Fine powder coating.
        nz = nt.nodes.new('ShaderNodeTexNoise'); nz.inputs['Scale'].default_value = 260; b = nt.nodes.new('ShaderNodeBump'); b.inputs[0].default_value = .06; b.inputs[1].default_value = .01
        co = nt.nodes.new('ShaderNodeTexCoord'); L.new(co.outputs['Object'], nz.inputs[0]); L.new(nz.outputs[0], b.inputs['Height']); nrm = b.outputs[0]
    if nrm: L.new(nrm, p.inputs['Normal'])
    if n == 'glass' or (m['type'] == 'MeshPhysicalMaterial' and m.get('op', 1) < .3):
        nt.nodes.remove(p); o = nt.nodes['Material Output']
        t = nt.nodes.new('ShaderNodeBsdfTransparent'); t.inputs[0].default_value = (.86, .86, .92, 1); g = nt.nodes.new('ShaderNodeBsdfGlossy'); g.inputs['Roughness'].default_value = .0
        f = nt.nodes.new('ShaderNodeFresnel'); f.inputs[0].default_value = 1.5; x = nt.nodes.new('ShaderNodeMixShader'); k = nt.nodes.new('ShaderNodeMath'); k.operation = 'MULTIPLY'; k.inputs[1].default_value = .06; L.new(f.outputs[0], k.inputs[0]); L.new(k.outputs[0], x.inputs[0]); L.new(t.outputs[0], x.inputs[1]); L.new(g.outputs[0], x.inputs[2]); L.new(x.outputs[0], o.inputs[0])
    cache[key] = mat
    return mat
arr = lambda s, t: np.frombuffer(base64.b64decode(s), t)
objs = []
for i, m in enumerate(S['meta']):
    if not any(f['m'][i] for f in S['F']) or m['type'] == 'MeshBasicMaterial':
        objs.append(None); continue
    g = m['geo']; v = arr(g['position'], '<f4').reshape(-1, 3); ix = arr(g['index'], '<u4').reshape(-1, 3)
    if m['mat'] == '' and np.ptp(v, axis=0).max() > 14: print('skip', i, m['name']); objs.append(None); continue   # the page's round floor
    me = bpy.data.meshes.new(m['name'] or 'x'); me.vertices.add(len(v)); me.vertices.foreach_set('co', v.ravel()); me.loops.add(ix.size); me.loops.foreach_set('vertex_index', ix.ravel().astype('i4')); me.polygons.add(len(ix)); me.polygons.foreach_set('loop_start', np.arange(0, ix.size, 3, dtype='i4'))
    me.update(calc_edges=True)
    if 'uv' in g:
        uv = arr(g['uv'], '<f4').reshape(-1, 2)[ix.ravel()].copy()
        t = m.get('map') or m.get('nm') or m.get('eg')
        if t and not t[1]: uv[:, 1] = 1 - uv[:, 1]
        if t: uv = uv * np.array(t[3]) + np.array(t[2])
        me.uv_layers.new().data.foreach_set('uv', uv.ravel().astype('f4'))
    me.validate(); me.materials.append(material(m))
    if m['mat'] == 'case':   # the panels' own normals are broken (black areas): work them out again
        bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(me); bm.free()
        me.polygons.foreach_set('use_smooth', np.ones(len(me.polygons), bool)); me.set_sharp_from_angle(angle=math.radians(32))
    elif 'normal' in g and len(me.loops) == ix.size:
        me.polygons.foreach_set('use_smooth', np.ones(len(me.polygons), bool)); me.normals_split_custom_set(arr(g['normal'], '<f4').reshape(-1, 3)[ix.ravel()])
    o = bpy.data.objects.new(m['name'] or 'x', me); sc.collection.objects.link(o); objs.append(o)
# Floor: dark, a little rough, so that it mirrors softly.
bpy.ops.mesh.primitive_plane_add(size=120, location=C @ Vector((8.5, -2.875, .7))); fl = bpy.context.object
fm = bpy.data.materials.new('floor'); fm.use_nodes = True; nt = fm.node_tree; nt.nodes.clear(); L = nt.links
BG = (.0036, .0022, .0078, 1)
ge = nt.nodes.new('ShaderNodeNewGeometry'); ds = nt.nodes.new('ShaderNodeVectorMath'); ds.operation = 'DISTANCE'; ds.inputs[1].default_value = C @ Vector((8.5, -2.875, .7)); L.new(ge.outputs['Position'], ds.inputs[0])
fa = nt.nodes.new('ShaderNodeMapRange'); fa.interpolation_type = 'SMOOTHERSTEP'; fa.inputs[1].default_value = 2.5; fa.inputs[2].default_value = 13; fa.inputs[3].default_value = .15; fa.inputs[4].default_value = 0; L.new(ds.outputs['Value'], fa.inputs[0])
gl = nt.nodes.new('ShaderNodeBsdfGlossy'); gl.inputs['Roughness'].default_value = .2; em = nt.nodes.new('ShaderNodeEmission'); em.inputs[0].default_value = BG
df = nt.nodes.new('ShaderNodeBsdfDiffuse'); df.inputs[0].default_value = (.10, .055, .2, 1); m1 = nt.nodes.new('ShaderNodeMixShader'); m2 = nt.nodes.new('ShaderNodeMixShader'); m1.inputs[0].default_value = .72
ou = nt.nodes.new('ShaderNodeOutputMaterial'); L.new(gl.outputs[0], m1.inputs[1]); L.new(df.outputs[0], m1.inputs[2]); L.new(fa.outputs[0], m2.inputs[0]); L.new(em.outputs[0], m2.inputs[1]); L.new(m1.outputs[0], m2.inputs[2]); L.new(m2.outputs[0], ou.inputs[0]); fl.data.materials.append(fm)
def area(name, at, to, sx, sy, power, col):
    l = bpy.data.lights.new(name, 'AREA'); l.shape = 'RECTANGLE'; l.size, l.size_y = sx, sy; l.energy = power; l.color = col
    o = bpy.data.objects.new(name, l); a, t = C @ Vector(at), C @ Vector(to); o.location = a; o.rotation_euler = (t - a).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(o); return o
mid = (8.5, -.3, .7)
area('top', (6.5, 9, 1), mid, 9, 7, 1100, (1, .97, 1))
area('front', (-4.5, 3.2, 5), mid, 6, 5, 1250, (1, .95, .98))
area('low', (-5, 1.0, -5), mid, 3, 4, 520, (.80, .74, 1))
area('pink', (6, 2.5, 13), mid, 2.2, 8, 700, (1, .28, .62)).visible_glossy = False
area('blue', (9, 3, -12), mid, 2.2, 8, 800, (.3, .42, 1)).visible_glossy = False
area('back', (17, 5, 1), mid, 10, 4, 420, (.62, .5, 1)).visible_glossy = False
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; nt = w.node_tree; bg = nt.nodes['Background']
# The eye sees a near black room; reflections see a soft studio, so that metal has something to mirror.
lp = nt.nodes.new('ShaderNodeLightPath'); tc = nt.nodes.new('ShaderNodeTexCoord'); sx = nt.nodes.new('ShaderNodeSeparateXYZ'); rp = nt.nodes.new('ShaderNodeValToRGB'); mx = nt.nodes.new('ShaderNodeMix'); mx.data_type = 'RGBA'
nt.links.new(tc.outputs['Generated'], sx.inputs[0]); mr = nt.nodes.new('ShaderNodeMapRange'); mr.inputs[1].default_value = -1; nt.links.new(sx.outputs[2], mr.inputs[0]); nt.links.new(mr.outputs[0], rp.inputs[0])
e = rp.color_ramp.elements; e[0].position, e[0].color = .35, (.012, .008, .03, 1); e[1].position, e[1].color = .85, (.30, .27, .36, 1); q2 = e.new(.52); q2.color = (.085, .06, .14, 1)
nt.links.new(lp.outputs['Is Camera Ray'], mx.inputs[0]); nt.links.new(rp.outputs[0], mx.inputs[6]); mx.inputs[7].default_value = (.0036, .0022, .0078, 1); nt.links.new(mx.outputs[2], bg.inputs[0])
cam = bpy.data.cameras.new('c'); co = bpy.data.objects.new('c', cam); sc.collection.objects.link(co); sc.camera = co
H = W * 9 // 16
r = sc.render; r.engine = 'CYCLES'; r.resolution_x, r.resolution_y = W, H; r.image_settings.file_format = 'PNG'; r.use_persistent_data = True
cy = sc.cycles; cy.samples = SPP; cy.use_adaptive_sampling = True; cy.adaptive_threshold = .03; cy.use_denoising = True; cy.denoiser = 'OPENIMAGEDENOISE'; cy.max_bounces = 7; cy.transparent_max_bounces = 12; cy.sample_clamp_indirect = 6; cy.caustics_reflective = cy.caustics_refractive = False
sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'AgX - Medium High Contrast'; sc.view_settings.exposure = .35
if os.environ.get('PROBE'):
    F = S['F'][int(os.environ['PROBE'])]
    for i, o in enumerate(objs):
        if o is None: continue
        if F['m'][i]: o.matrix_world = C @ M4(F['m'][i])
        else: o.hide_viewport = True
    bpy.context.view_layer.update(); dg = bpy.context.evaluated_depsgraph_get(); M = C @ M4(F['cam']); P = F['proj']
    for px, py in ((862, 175), (800, 330), (870, 380), (862, 230)):
        x, y = px / 960 * 2 - 1, 1 - py / 540 * 2; d = Vector(((x + P[8]) / P[0], (y + P[9]) / P[5], -1)); a = M.translation; dd = (M.to_3x3() @ d).normalized(); a2 = a
        for _ in range(4):
            h = sc.ray_cast(dg, a2, dd)
            if not h[0]: break
            i = objs.index(h[4]) if h[4] in objs else -1; print('PROBE', px, py, i, h[4].name, h[4].data.materials[0].name, tuple(round(z,2) for z in h[2]), h[3], round((h[1] - a).length, 2)); a2 = h[1] + dd * .002
    sys.exit()
def side(q):
    '''Moves the picture to the right, away from the words, in the chapters about memory and Game Mode.'''
    st = lambda a, b: (lambda x: x * x * (3 - 2 * x))(min(1, max(0, (q - a) / (b - a))))
    return .30 * st(.53, .585) * (1 - st(.665, .71)) + .18 * st(.835, .88) * (1 - st(.93, .965))
for f in frames:
    p = f'{out}{f:04d}.png'
    if os.path.exists(p): continue
    F = S['F'][f]
    for i, o in enumerate(objs):
        if o is None: continue
        m = F['m'][i]; hide = not m or (F['op'][i] < .02)
        o.hide_render = hide
        if not hide: o.matrix_world = C @ M4(m)
    co.matrix_world = C @ M4(F['cam']); P = list(F['proj']); P[8] -= side(f / (len(S["F"]) - 1))
    cam.sensor_fit = 'HORIZONTAL'; cam.sensor_width = 36; cam.lens = P[0] * 18; cam.shift_x = P[8] / 2; cam.shift_y = P[9] / 2 * H / W
    cam.clip_start = .05
    r.filepath = p; bpy.ops.render.render(write_still=True)
