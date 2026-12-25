"""Loads Microsoft Rocketbox people in Blender and puts them in the poses of the street."""
import glob
import math
import os

import bpy
from mathutils import Matrix, Vector

SRC = os.environ.get("ASSETS", "/home/claude/assets-src")


def anim(name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=glob.glob(f"{SRC}/rb/Assets/Animations/*/{name}.max.fbx")[0])
    new = [o for o in bpy.data.objects if o not in before]
    arm = next(o for o in new if o.type == "ARMATURE")
    return arm, new


def avatar(name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=glob.glob(f"{SRC}/rb/Assets/Avatars/*/{name}/Export/{name}.fbx")[0])
    new = [o for o in bpy.data.objects if o not in before]
    return next(o for o in new if o.type == "ARMATURE"), [o for o in new if o.type == "MESH"]


def drop(objs):
    for o in objs:
        bpy.data.objects.remove(o, do_unlink=True)


def copy_pose(arm, src):
    """Every bone gets the same direction in space as in the animation. The rest poses differ, so nothing else works."""
    lift = arm.matrix_world.inverted() @ src.matrix_world
    names = [b.name for b in arm.pose.bones if b.name in src.pose.bones]
    want = {n: (lift @ src.pose.bones[n].matrix).copy() for n in names}
    for b in arm.pose.bones:
        if b.name in want:
            m = want[b.name].to_quaternion().to_matrix().to_4x4()
            m.translation = want[b.name].translation if b.parent is None or b.name.endswith("Pelvis") else b.matrix.translation
            b.matrix = m
            bpy.context.view_layer.update()


def bone(arm, end):
    return next(b for b in arm.pose.bones if b.name.endswith(end))


def head(arm, end):
    return arm.matrix_world @ bone(arm, end).head


def point(arm, end, to):
    """Turns a bone so that its child lies towards a place in the world."""
    b = bone(arm, end)
    a = arm.matrix_world @ b.head
    kids = [k for k in b.children if "Twist" not in k.name]
    now = (arm.matrix_world @ (kids[0].head if kids else b.tail)) - a
    q = now.rotation_difference(Vector(to) - a)
    m = arm.matrix_world @ b.matrix
    turned = Matrix.Translation(a) @ q.to_matrix().to_4x4() @ Matrix.Translation(-a) @ m
    b.matrix = arm.matrix_world.inverted() @ turned
    bpy.context.view_layer.update()


def turn(arm, end, axis, deg):
    b = bone(arm, end)
    a = arm.matrix_world @ b.head
    m = arm.matrix_world @ b.matrix
    r = Matrix.Rotation(math.radians(deg), 4, Vector(axis))
    b.matrix = arm.matrix_world.inverted() @ (Matrix.Translation(a) @ r @ Matrix.Translation(-a) @ m)
    bpy.context.view_layer.update()


def reach(arm, side, hand, elbow_dir):
    """Two-bone arm: the hand goes to `hand` and the elbow bends towards `elbow_dir`."""
    s, e, h = (head(arm, f"{side} {n}") for n in ("UpperArm", "Forearm", "Hand"))
    la, lb = (e - s).length, (h - e).length
    hand = Vector(hand)
    d = hand - s
    far = min(d.length, (la + lb) * 0.995)
    d.normalize()
    k = (la * la - lb * lb + far * far) / (2 * far)
    up = Vector(elbow_dir) - d * Vector(elbow_dir).dot(d)
    up.normalize()
    point(arm, f"{side} UpperArm", s + d * k + up * math.sqrt(max(la * la - k * k, 0)))
    point(arm, f"{side} Forearm", s + d * far)


def aim(arm, low=False):
    """Both hands hold a pistol straight ahead (towards -y). Returns where the grip is."""
    for s, deg in (("Spine", -10), ("Spine1", -9), ("Spine2", -8), ("Neck", -8), ("Head", -6)) if low else (("Spine", 3), ("Spine1", 4), ("Spine2", 4), ("Neck", 3)):
        turn(arm, s, (1, 0, 0), deg)
    eye = head(arm, "Head")
    grip = Vector((eye.x - 0.02, eye.y - 0.47, eye.z - 0.03))
    # The person's right side is -x when it looks towards -y.
    reach(arm, "R", grip + Vector((-0.012, 0.075, 0.0)), (-0.75, 0.1, -1))
    reach(arm, "L", grip + Vector((0.05, 0.075, -0.035)), (0.75, 0.1, -1))
    for side, inwards in (("R", 1), ("L", -1)):
        a = head(arm, f"{side} Hand")
        point(arm, f"{side} Hand", a + Vector((0.03 * inwards, -1, -0.02 if side == "R" else 0.12)))
        # Palm towards the grip: thumb on top.
        b, t = bone(arm, f"{side} Hand"), head(arm, f"{side} Finger0") - a
        mid = (head(arm, f"{side} Finger2") - a).normalized()
        side_ = t - mid * t.dot(mid)
        want = Vector((0.25 * inwards, 0, 1))
        want -= mid * want.dot(mid)
        ang = side_.angle(want)
        if side_.cross(want).dot(mid) < 0:
            ang = -ang
        turn(arm, f"{side} Hand", mid, math.degrees(ang))
        curl = Vector((0, 0, 1)) * inwards
        for f in "1234":
            first = 12 if (side == "R" and f == "1") else 62
            for joint, deg in (("", first), ("1", 72 if first > 20 else 40), ("2", 42)):
                turn(arm, f"{side} Finger{f}{joint}", curl, deg)
        turn(arm, f"{side} Finger0", (0, 0, 1), 18 * inwards)
    return grip


def textures(meshes):
    """The files point at folders on another computer. Find the pictures by name instead."""
    global _files
    try:
        _files
    except NameError:
        _files = {os.path.basename(p).lower(): p for p in glob.glob(f"{SRC}/rb/Assets/Avatars/*/*/Textures/*")}
    for m in {s.material for o in meshes for s in o.material_slots}:
        for n in m.node_tree.nodes:
            if n.type == "TEX_IMAGE" and n.image:
                p = _files.get(os.path.basename(n.image.filepath.replace("\\", "/")).lower())
                if p:
                    n.image.filepath = p
                    n.image.reload()
