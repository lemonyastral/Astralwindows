"""Builds assets/city.pack from free models. Run with Python 3.13, `pip install bpy opencv-python-headless`.

Sources (see CREDITS.md): Microsoft Rocketbox (MIT), Poly Haven (CC0), Khronos CarConcept (CC BY 4.0).
"""
import glob
import json
import os
import random
import re
import struct
import sys

import bpy
import cv2
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import people as P

SRC = P.SRC
SIZE = 2048
OUT = sys.argv[1]
GENERIC, PAINT, GLASS, HEAD, TAIL, WINDOW, SKIN, CLOTH, LEAF = 0, 7, 8, 16, 17, 6, 1, 2, 3

textures, tex_id = [], {}
materials, mat_id = [], {}
meshes = []


def jpg(img, q=91, gray=False):
    ok, b = cv2.imencode(".jpg", img, [cv2.IMWRITE_JPEG_QUALITY, q, cv2.IMWRITE_JPEG_SAMPLING_FACTOR, 0x111111])
    return b.tobytes()


def read(p, gray=False):
    if isinstance(p, np.ndarray):
        return p
    # Pillow reads TGA too, which OpenCV does not.
    i = np.array(Image.open(p).convert("L" if gray else "RGB"))
    return i if gray else i[..., ::-1].copy()


def fit(i, s):
    return i if i.shape[0] == s and i.shape[1] == s else cv2.resize(i, (s, s), interpolation=cv2.INTER_AREA if i.shape[0] > s else cv2.INTER_CUBIC)


def texture(key, color=None, normal=None, rough=None, metal=None, height=None, ao=None, flip=False):
    """One layer: colour + height, and bumps + roughness + metal."""
    if key in tex_id:
        return tex_id[key]
    flat = np.full((8, 8), 255, np.uint8)
    c = read(color) if color is not None else np.full((8, 8, 3), 255, np.uint8)
    n = read(normal) if normal is not None else np.dstack([flat, flat // 2 + 1, flat // 2 + 1])
    s = max(c.shape[0], n.shape[0], 8)
    s = min(SIZE, s)
    c, n = fit(c, s), fit(n, s)
    if ao is not None:
        a = fit(read(ao, True), s).astype(np.float32) / 255
        c = (c * (0.35 + 0.65 * a)[..., None]).astype(np.uint8)
    r = fit(rough if isinstance(rough, np.ndarray) else read(rough, True), s) if rough is not None else np.full((s, s), 255, np.uint8)
    g = n[..., 1]
    if flip:
        g = 255 - g
    e = {"size": s, "a": jpg(c), "b": jpg(np.dstack([r, g, n[..., 2]]), 93)}
    if height is not None:
        e["h"] = jpg(fit(read(height, True), s), 88)
    if metal is not None:
        m = fit(metal if isinstance(metal, np.ndarray) else read(metal, True), s)
        if m.max() > 12:
            e["m"] = jpg(m, 88)
    tex_id[key] = len(textures)
    textures.append(e)
    return tex_id[key]


def material(key, **k):
    if key not in mat_id:
        mat_id[key] = len(materials)
        materials.append({"tex": -1, "color": [1, 1, 1], "rough": 1.0, "metal": 0.0, "kind": GENERIC, "bump": 1.0, "glow": 0.0, **k})
    return mat_id[key]


def pictures(m):
    out = []
    if m and m.node_tree:
        for n in m.node_tree.nodes:
            if n.type == "TEX_IMAGE" and n.image:
                out.append(bpy.path.abspath(n.image.filepath))
    return out


def haven(m):
    """Material of a Poly Haven model."""
    name = m.name.split(".")[0]
    if "facade" in name and "glass" in name:
        return material("window", kind=WINDOW, rough=0.05)
    if "glass" in name:
        return material("clear", color=[0.5, 0.52, 0.52], rough=0.06)
    if "clearwater" in name:
        return material("bottle", color=[0.02, 0.05, 0.02], rough=0.06)
    pics = pictures(m)
    pick = lambda *k: next((p for p in pics if any(x in os.path.basename(p).lower() for x in k)), None)
    d, n, arm = pick("_diff", "_col"), pick("_nor"), pick("_arm", "_rough_metal", "_orm")
    if not d:
        return material("plain-" + name, color=[0.3, 0.3, 0.3], rough=0.6)
    a = read(arm) if arm else None
    t = texture(d, d, n, rough=a[..., 1] if a is not None else None, metal=a[..., 0] if a is not None else None, ao=a[..., 2].copy() if a is not None else None)
    return material("hav-" + name, tex=t, metal=1.0 if "m" in textures[t] else 0.0, kind=LEAF if "leaves" in name else GENERIC)


def person(m):
    name = m.name.split(".")[0]
    pics = pictures(m)
    pick = lambda k: next((p for p in pics if k in os.path.basename(p).lower()), None)
    c, n, s = pick("_color"), pick("_normal"), pick("_specular")
    spec = read(s, True) if s else np.full((8, 8), 40, np.uint8)
    head = "head" in name
    rough = np.clip(235 - spec.astype(np.float32) * (1.0 if not head else 1.2), 70, 235).astype(np.uint8)
    t = texture("p-" + name, c, n, rough=rough, flip=False)
    return material("p-" + name, tex=t, kind=SKIN if head else CLOTH)


CAR = {
    "Paint 1 Carmine": dict(kind=PAINT, rough=0.3), "Paint 2 Carmine": dict(color=[0.012] * 3, rough=0.16),
    "Glass": dict(kind=GLASS, rough=0.03), "Headlight": dict(kind=HEAD), "Brakelight": dict(kind=TAIL),
    "Signallight": dict(color=[0.55, 0.12, 0.01], rough=0.15), "Mirror": dict(color=[0.9] * 3, metal=1.0, rough=0.02),
    "Material_2": dict(color=[0.018] * 3, rough=0.5), "Mechanical": dict(color=[0.1] * 3, metal=0.6, rough=0.45),
    "Hardware": dict(color=[0.6] * 3, metal=1.0, rough=0.25), "Rim1": dict(color=[0.55, 0.56, 0.6], metal=1.0, rough=0.2),
    "Rim2": dict(color=[0.03] * 3, metal=0.7, rough=0.3), "Disc": dict(color=[0.5] * 3, metal=1.0, rough=0.3),
    "Brake": dict(color=[0.6, 0.05, 0.02], rough=0.35), "Interior 1": dict(color=[0.03] * 3, rough=0.7),
    "Interior 2": dict(color=[0.25, 0.23, 0.2], rough=0.65), "Interior 3 Carmine": dict(color=[0.16, 0.02, 0.02], rough=0.6),
    "Panel Sides": dict(color=[0.02] * 3, rough=0.5), "Floormat": dict(color=[0.02] * 3, rough=0.9),
    "Dashboard": dict(color=[0.2, 0.5, 0.9], rough=0.3, glow=0.12), "License": dict(color=[0.7] * 3, rough=0.4),
}


def car_material(m):
    name = m.name
    k = CAR.get(name, dict(color=[0.05] * 3, rough=0.5))
    if name in ("Tireside", "Tiretread"):
        n = next((p for p in pictures(m) if "_N" in os.path.basename(p)), None)
        t = texture("car-" + name, None, n)
        k = dict(color=[0.016] * 3, rough=0.72, tex=t)
    return material("car-" + name, **k)


def grab(objs, turn, mapper, only=None, skip=None, uv_fix=True):
    """All triangles of some objects as arrays: place, direction, picture place, material."""
    deps = bpy.context.evaluated_depsgraph_get()
    pos, nor, uv, mat = [], [], [], []
    for o in objs:
        ev = o.evaluated_get(deps)
        me = ev.to_mesh()
        if not me.polygons:
            ev.to_mesh_clear()
            continue
        me.calc_loop_triangles()
        nt = len(me.loop_triangles)
        loops = np.empty(nt * 3, np.int32)
        me.loop_triangles.foreach_get("loops", loops)
        mi = np.empty(nt, np.int32)
        me.loop_triangles.foreach_get("material_index", mi)
        lv = np.empty(len(me.loops), np.int32)
        me.loops.foreach_get("vertex_index", lv)
        co = np.empty(len(me.vertices) * 3, np.float32)
        me.vertices.foreach_get("co", co)
        cn = np.empty(len(me.loops) * 3, np.float32)
        me.corner_normals.foreach_get("vector", cn)
        w = np.array(turn @ o.matrix_world, np.float64)
        p = co.reshape(-1, 3)[lv[loops]] @ w[:3, :3].T + w[:3, 3]
        inv = np.linalg.inv(w[:3, :3])
        n = cn.reshape(-1, 3)[loops] @ inv
        n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        if np.linalg.det(w[:3, :3]) < 0:
            p, n = p.reshape(-1, 3, 3)[:, ::-1].reshape(-1, 3), n.reshape(-1, 3, 3)[:, ::-1].reshape(-1, 3)
            loops = loops.reshape(-1, 3)[:, ::-1].reshape(-1)
        if me.uv_layers:
            u = np.empty(len(me.loops) * 2, np.float32)
            (me.uv_layers.active or me.uv_layers[0]).data.foreach_get("uv", u)
            u = u.reshape(-1, 2)[loops].copy()
            u[:, 1] = 1 - u[:, 1]
        else:
            u = np.zeros((nt * 3, 2), np.float32)
        slots = [s.material for s in o.material_slots] or [None]
        ids = np.array([mapper(s) if s else material("none", color=[0.2] * 3) for s in slots], np.int32)
        m = np.repeat(ids[np.clip(mi, 0, len(ids) - 1)], 3)
        pos.append(p), nor.append(n), uv.append(u), mat.append(m)
        ev.to_mesh_clear()
    return [np.concatenate(x) for x in (pos, nor, uv, mat)]


def join(parts):
    return [np.concatenate([p[i] for p in parts]) for i in range(4)]


def move(a, x=0, y=0, z=0, turn=0.0, scale=(1, 1, 1)):
    c, s = np.cos(turn), np.sin(turn)
    r = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
    return [a[0] * np.array(scale) @ r.T + np.array([x, y, z]), a[1] @ r.T, a[2], a[3]]


def add(name, a, **extra):
    pos, nor, uv, mat = a
    v = np.zeros(len(pos), np.dtype([("p", "<f4", 3), ("n", "<i2", 3), ("m", "<u2"), ("uv", "<f4", 2)]))
    v["p"], v["n"], v["m"], v["uv"] = pos, np.round(nor * 32767), mat, uv
    u, inv = np.unique(v.view(np.dtype((np.void, v.dtype.itemsize))).ravel(), return_inverse=True)
    tri = inv.reshape(-1, 3)
    tri = tri[(tri[:, 0] != tri[:, 1]) & (tri[:, 1] != tri[:, 2]) & (tri[:, 0] != tri[:, 2])]
    # Neighbouring triangles next to each other in the file: faster to draw and packs smaller.
    first = np.full(len(u), len(inv), np.int64)
    np.minimum.at(first, tri.ravel(), np.arange(tri.size))
    order = np.argsort(first, kind="stable")
    rank = np.empty_like(order)
    rank[order] = np.arange(len(order))
    meshes.append({"name": name, "v": u[order].tobytes(), "i": rank[tri].astype("<u4").tobytes(), "nv": len(u), "ni": int(tri.size), **extra})
    print(f"{name}: {len(tri)} triangles", flush=True)


def empty():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def load(path):
    empty()
    bpy.ops.import_scene.gltf(filepath=glob.glob(f"{SRC}/{path}/*.gltf")[0])
    bpy.context.view_layer.update()
    return {o.name: o for o in bpy.data.objects if o.type == "MESH"}


# Blender has z up. Things look towards -z here, house fronts towards +x.
THING = Matrix(((-1, 0, 0, 0), (0, 0, 1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
FRONT = Matrix(((0, -1, 0, 0), (0, 0, 1, 0), (-1, 0, 0, 0), (0, 0, 0, 1)))


def thin(o, angle=0.6):
    """Flat walls are cut into thousands of pieces in the original. Join the flat ones."""
    m = o.modifiers.new("flat", "DECIMATE")
    m.decimate_type, m.angle_limit, m.delimit = "DISSOLVE", np.radians(angle), {"UV", "MATERIAL", "SHARP"}


def do_people():
    who = [
        ("cop1", "Police_Male_02", "m_idle_neutral_01", 5), ("cop2", "Police_Female_01", "m_idle_neutral_01", 60),
        ("cop3", "Police_Male_06", "m_idle_neutral_01", 120), ("bad1", "Male_Adult_20", "m_idle_neutral_01", 30),
        ("bad2", "Male_Adult_10", "m_idle_neutral_01", 90), ("bad3", "Male_Adult_07", "m_idle_neutral_01", 150),
    ]
    runs = [("run1", "Male_Adult_13", "m_run_neutral_01"), ("run2", "Female_Adult_08", "f_run_neutral_01"), ("run3", "Male_Adult_01", "m_run_fast_01"), ("run4", "Police_Male_02", "m_run_neutral_01")]
    for name, av, an, fr in who:
        empty()
        arm, ms = P.avatar(av)
        arm.animation_data_clear()
        P.textures(ms)
        for low in (False, True):
            src, new = P.anim("m_crouch_idle" if low else an)
            bpy.context.scene.frame_set(int(src.animation_data.action.frame_range[0]) + fr)
            bpy.context.view_layer.update()
            P.copy_pose(arm, src)
            P.drop(new)
            g = P.aim(arm, low)
            q = THING @ g
            add(name + ("-low" if low else ""), grab(ms, THING, person), grip=list(q))
    for name, av, an in runs:
        empty()
        arm, ms = P.avatar(av)
        arm.animation_data_clear()
        P.textures(ms)
        src, new = P.anim(an)
        a, b = src.animation_data.action.frame_range
        n = int(b - a)
        for i in range(n):
            bpy.context.scene.frame_set(int(a) + i)
            bpy.context.view_layer.update()
            P.copy_pose(arm, src)
            root = P.bone(arm, "Pelvis")
            c = arm.matrix_world @ root.head
            add(f"{name}-{i}", move(grab(ms, THING, person), x=c.x, z=-c.y))


def do_car():
    o = load("gltf/Models/CarConcept/glTF")
    wheel = [x for n, x in o.items() if n.startswith("WheelFrontL") or n == "Mesh_89"]
    others = [x for n, x in o.items() if not n.startswith("Wheel") and not re.match(r"Mesh_\d+", n)]
    for n in ("BodyWindshieldWipers", "BodyWindshieldWipersBase"):
        if n in o:
            m = o[n].modifiers.new("less", "DECIMATE")
            m.ratio = 0.15
    a = grab(others, THING, car_material)
    glass = a[3] == mat_id["car-Glass"]
    add("car", [x[~glass] for x in a])
    add("car-glass", [x[glass] for x in a])
    w = grab(wheel, THING, car_material)
    c = (w[0].max(0) + w[0].min(0)) / 2
    add("wheel", move(w, -c[0], -c[1], -c[2]), at=[float(x) for x in c])
    o = load("ph-models-vehicles-and-transport/covered_car/2k")
    add("covered", grab(o.values(), THING, haven))


def pieces(name, o):
    # Some files hold several versions next to each other. Parts that touch belong together.
    parts = [grab([x], THING, haven) for _, x in sorted(o.items())]
    groups = []
    for a in parts:
        lo, hi = a[0].min(0) - 0.004, a[0].max(0) + 0.004
        hit = [g for g in groups if all(g[1] <= hi) and all(g[2] >= lo)]
        new = [[a], lo, hi]
        for g in hit:
            new = [new[0] + g[0], np.minimum(new[1], g[1]), np.maximum(new[2], g[2])]
        groups = [g for g in groups if not any(g is h for h in hit)] + [new]
    for i, g in enumerate(groups):
        a = join(g[0])
        lo, hi = a[0].min(0), a[0].max(0)
        c = (lo + hi) / 2
        # Stands on the ground, in the middle.
        print([round(float(v), 2) for v in hi - lo], end=" ")
        add(f"{name}-{i}", move(a, -c[0], -lo[1], -c[2]), size=[float(v) for v in hi - lo])


def do_props():
    for path, names in [
        ("ph-models-industrial-and-infrastructure/fire_hydrant/1k", None), ("ph-models-industrial-and-infrastructure/utility_box_01/1k", None),
        ("ph-models-industrial-and-infrastructure/concrete_road_barrier/1k", None), ("ph-models-industrial-and-infrastructure/exterior_aircon_unit/1k", None),
        ("ph-models-industrial-and-infrastructure/water_manhole_cover/1k", None), ("ph-models-containers-and-storage/metal_trash_can/1k", None),
        ("ph-models-containers-and-storage/trashbag/1k", None), ("ph-models-containers-and-storage/cardboard_box_01/1k", None),
        ("ph-models-containers-and-storage/barrel_03/1k", None), ("ph-models-weapons/service_pistol/1k", None),
        ("ph-models-lighting/street_lamp_01/1k", None), ("ph-models-architecture/rollershutter_door/1k", None),
    ]:
        o = load(path)
        name = path.split("/")[1]
        pieces(name, o)


def do_houses():
    rng = random.Random(7)
    kits = {}
    for kit, path in (("flat", "modular_urban_apartments_facade"), ("mill", "modular_factory_facade")):
        o = load(f"ph-models-architecture/{path}/2k")
        want = [n for n in o if re.match(r"(wall_window_centered|window_centered|wall_standard|crown_standard_standard|crown_end|cornice0?1?_standard_standard|cornice_pier_standard|cornice01_pier_standard|wall_pier_standard|crown_pier_pedestal|dado_standard_standard|base_standard)", n)]
        kits[kit] = {}
        for n in want:
            if n.startswith("wall"):
                thin(o[n])
            o[n].matrix_world = Matrix()
        bpy.context.view_layer.update()
        for n in want:
            kits[kit][n] = grab([o[n]], FRONT, haven)
        for n in o:
            o[n].matrix_world = o[n].matrix_world
    print(sorted(kits["flat"]), sorted(kits["mill"]))
    o = load("ph-models-architecture/modular_fire_escape/1k")
    base = o["modular_fire_escape_platform_middle"].matrix_world.translation.copy()
    esc = {}
    for n, x in o.items():
        x.matrix_world = Matrix.Translation(-base) @ x.matrix_world
    bpy.context.view_layer.update()
    for n, x in o.items():
        esc[n.replace("modular_fire_escape_", "")] = grab([x], FRONT, haven)
    plans = [("h0", "flat", 4, 5), ("h1", "mill", 5, 6), ("h2", "flat", 5, 8), ("h3", "mill", 4, 4), ("h4", "flat", 6, 12), ("h5", "mill", 6, 9)]
    for name, kit, bays, floors in plans:
        k = kits[kit]
        left = -(bays // 2) * 3
        parts = []
        put = lambda n, bay, y, dx=0.0: parts.append(move(k[n], x=dx, y=y, z=(left + bay * 3)))
        kinds = ["centered_large_03", "centered_double_03", "centered_small_03", "centered_large_02"] if kit == "flat" else ["centered_large_02", "centered_double_02", "centered_medium_02", "centered_large_01"]
        cols = [rng.choice(kinds) for _ in range((bays + 1) // 2)]
        cols = cols + cols[::-1][bays % 2:]
        cor, cpier = ("cornice_standard_standard_01", "cornice_pier_standard_01") if kit == "flat" else ("cornice01_standard_standard_01", "cornice01_pier_standard_01")
        for f in range(floors):
            y = 4.5 + f * 3
            for b in range(bays):
                put("wall_window_" + cols[b], b, y)
                put("window_" + cols[b], b, y)
                put(cor, b, y)
                if f == floors - 1:
                    put("crown_standard_standard_01", b, y + 3)
            for b in range(bays + 1):
                put("wall_pier_standard_01", b, y)
                put(cpier, b, y)
                if f == floors - 1:
                    put("crown_pier_pedestal_01", b, y + 3)
        if name in ("h0", "h1", "h3"):
            for f in range(1, floors):
                y = 4.5 + f * 3 + 0.1
                for n in ("platform_middle", "railing_middle") + (("stairs",) if f > 1 else ()):
                    parts.append(move(esc[n], x=0.95, y=y, z=left + 4.5, scale=(1, 0.75, 1)))
        a = join(parts)
        # Pieces face the wall's own way; make sure the first bay starts at `left`.
        add(name, a, bays=bays, floors=floors, left=left, size=[float(v) for v in a[0].max(0) - a[0].min(0)], low=[float(v) for v in a[0].min(0)])


def do_ground():
    for name, path in (("asphalt", "asphalt-and-bitumen/asphalt_02"), ("paving", "brick-and-block-2/concrete_pavement_02"), ("plaster", "concrete-2/grey_plaster_02"), ("shutter", "metal/worn_shutter"), ("brick", "brick-and-block-2/dark_brick_wall")):
        f = lambda k: glob.glob(f"{SRC}/ph-textures-{path}/2k/*_{k}_2k.jpg")[0]
        texture("tile-" + name, f("diff"), f("nor_gl"), rough=f("rough"), height=f("disp"), ao=f("ao"))


def few(o, faces):
    """Fewer triangles for things that are seen in great numbers."""
    n = len(o.data.polygons)
    if n > faces:
        m = o.modifiers.new("few", "DECIMATE")
        m.ratio = faces / n


def do_green():
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components

    for name, path, leaves in (("tree-small", "ph-models-nature-5/tree_small_02/1k", 80000),):
        a = grab(load(path).values(), THING, haven)
        tri = a[0].reshape(-1, 3, 3)
        leaf = np.array([materials[i]["kind"] == LEAF for i in a[3][::3]])
        wood = [x[np.repeat(~leaf, 3)] for x in a]
        # Every leaf is its own little piece. Keep some of them and make those bigger, so the crown stays as dense.
        p = np.round(tri[leaf].reshape(-1, 3), 5)
        _, ids = np.unique(p, axis=0, return_inverse=True)
        ids = ids.reshape(-1, 3)
        n = ids.max() + 1
        e = np.concatenate([ids[:, :2], ids[:, 1:]])
        _, part = connected_components(coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), shape=(n, n)), directed=False)
        of = part[ids[:, 0]]
        count = of.max() + 1
        share = min(1.0, leaves / leaf.sum())
        keep = np.random.default_rng(3).random(count) < share
        sel = np.repeat(keep[of], 3)
        green = [x[np.repeat(leaf, 3)][sel] for x in a]
        who = np.repeat(of[keep[of]], 3)
        mid = np.stack([np.bincount(who, green[0][:, i], count) for i in range(3)], 1) / np.maximum(np.bincount(who, minlength=count), 1)[:, None]
        green[0] = mid[who] + (green[0] - mid[who]) * min(3.2, share ** -0.5)
        print(name, "wood", len(wood[0]) // 3, "leaves", leaf.sum(), "pieces", count)
        lo = a[0].min(0)
        at = wood[0][wood[0][:, 1] < lo[1] + 0.4].mean(0)
        add(name, move(join([wood, green]), -at[0], -lo[1], -at[2]), size=[float(v) for v in a[0].max(0) - lo])


def do_shop():
    """Things for the shops, the cafes and the pavement."""
    for path, faces in [
        ("furniture/wooden_display_shelves_01", 9e9), ("furniture/steel_frame_shelves_03", 9e9), ("furniture/outdoor_table_chair_set_01", 9e9),
        ("furniture/modular_street_seating", 9e9), ("furniture/coffee_table_round_01", 9e9), ("furniture/bar_chair_round_01", 2500), ("furniture/sofa_02", 9e9), ("furniture/modern_wooden_cabinet", 3000),
        ("furniture/dining_chair_02", 3500), ("furniture/round_wooden_table_01", 9e9), ("furniture/mid_century_lounge_chair", 9e9), ("containers-and-storage/wooden_crate_02", 450), ("containers-and-storage/wooden_crate_01", 450),
        ("containers-and-storage/planter_box_01", 9e9), ("containers-and-storage/planter_box_02", 9e9), ("containers-and-storage/plastic_crate_02", 9e9), ("electronics-and-appliances/CashRegister_01", 9e9),
        ("electronics-and-appliances/Television_01", 9e9), ("electronics-and-appliances/boombox", 3000), ("decor-and-art/hanging_picture_frame_01", 9e9),
        ("decor-and-art/fancy_picture_frame_01", 9e9), ("decor-and-art/ceramic_vase_01", 1500), ("decor-and-art/ceramic_vase_03", 1500), ("decor-and-art/brass_vase_03", 1200), ("food-and-kitchen/wine_bottles_01", 700),
        ("food-and-kitchen/russian_food_cans_01", 9e9), ("food-and-kitchen/long_life_food", 9e9), ("nature-3/pachira_aquatica_01", 9e9), ("nature-5/potted_plant_04", 9e9), ("containers-and-storage/cardboard_box_01", 350),
    ]:
        o = load(f"ph-models-{path}/1k")
        for x in o.values():
            few(x, faces)
        bpy.context.view_layer.update()
        pieces(path.split("/")[1] + ("-few" if "cardboard" in path or "crate_0" in path else ""), o)


def do_sky():
    """A photographed sky. The sun itself is taken out: it is a light of its own, with sharp shadows."""
    h = cv2.imread(f"{SRC}/ph-hdris-pure-skies/table_mountain_1_puresky/table_mountain_1_puresky_2k.hdr", -1)[..., ::-1]
    lum = h @ np.array([0.2126, 0.7152, 0.0722])
    y, x = np.unravel_index(lum.argmax(), lum.shape)
    h = h * np.minimum(1, 14 / np.maximum(lum, 1e-6))[..., None]
    sky.update(size=[h.shape[1], h.shape[0]], sun=[float((x + 0.5) / h.shape[1]), float(90 - (y + 0.5) / h.shape[0] * 180)], data=np.dstack([h, np.ones(h.shape[:2])]).astype("<f2").tobytes())


sky = {}
do_ground()  # The first five layers: the shaders know them by number.
do_car()
do_props()
do_houses()
do_people()
do_shop()
do_green()
do_sky()

blob, off = [], 0


def put(b):
    global off
    b += b"\0" * (-len(b) % 4)
    blob.append(b)
    off += len(b)
    return off - len(b)


head = {"materials": materials, "textures": [], "meshes": []}
for t in textures:
    head["textures"].append({"size": t["size"], **{k: [put(t[k]), len(t[k])] for k in "abhm" if k in t}})
for m in meshes:
    head["meshes"].append({**{k: v for k, v in m.items() if k not in "vi"}, "v": put(m["v"]), "i": put(m["i"])})
head["sky"] = {"size": sky["size"], "sun": sky["sun"], "at": put(sky["data"])}
h = json.dumps(head).encode()
h += b" " * (-len(h) % 4)
with open(OUT, "wb") as f:
    f.write(b"CITY" + struct.pack("<I", len(h)) + h)
    for b in blob:
        f.write(b)
print(f"{len(textures)} textures, {len(materials)} materials, {len(meshes)} meshes, {sum(m['ni'] for m in meshes) // 3} triangles, {os.path.getsize(OUT) / 1e6:.0f} MB")
