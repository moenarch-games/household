"""Household's people (kits/household-kit.md): a woman, a man and a child in everyday clothes, and what they do all day.

The bodies are the CC0 Quaternius Universal Base Characters (``superhero-female-fullbody``, ``superhero-male-fullbody``),
made less heroic: narrower shoulders, slimmer limbs, a slightly larger head, arms at rest beside the body. Clothes are
cut from the body itself: the skin inside a cut line, smoothed until the muscles are gone, held off the body and turned in
at its edges, so every piece keeps the weights of the skin below it. Hair and shoes are made the same way. No textures:
colours and occlusion are per vertex, and what the game tints is white.

Movements are authored: each says where the hips, hands and feet are, and two-bone solves do the rest. They are made to
the kit's furniture: the seat is at ``SEAT``, a worktop at 0.92 with its things 0.54 ahead of the feet, a plate on a table
0.38 ahead of the hips. ``hold`` is a joint in the right hand whose own frame is the held thing's, so a pot stands level
on the hob while the hand stirs in it. Somebody lies with the back on height 0, the head to -Z.

The child is made from the man's body, with a child's proportions, a round face and nothing of his build. It is dressed
and posed as large as the others and made smaller at the very end (``SIZE``); what it does at the furniture is asked for in
the furniture's own measures (``R``), and on a chair its feet do not reach the floor.

``arguments`` are the schema version and ``figure`` (``woman``, ``man`` or ``child``). The output has the nodes ``person.<figure>.<piece>`` and
``person.<figure>.clips`` on one skeleton, and one animation per clip.
"""
import base64
import json
import math
import os
import tempfile

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

RECIPE = "household-people-v1"
FPS = 12
SEAT = 0.45
# How large a figure is made in the end. A child of eight or so is 1.27 m tall.
SIZE = {"woman": 1.0, "man": 1.0, "child": 0.71}
# While a figure is posed: how many of its metres the furniture's are, the seat in them, and whether it is a child.
R = {"k": 1.0, "seat": SEAT, "child": False}
C, K = {}, {}
PURE = (1.0, 1.0, 1.0)
X, Y, Z = np.eye(3)

# Across, along and through a bone, times what the source has.
PROPORTIONS = {
    "woman": {"Head": (1.10, 1.08, 1.08), "hand": (0.86, 0.94, 0.86), "thigh": (0.95, 1, 0.95), "calf": (0.94, 1, 0.94), "pelvis": (0.95, 1, 1), "upperarm": (0.94, 1, 0.94)},
    "man": {"Head": (1.08, 1.07, 1.06), "neck_01": (0.88, 1, 0.92), "clavicle": (0.95, 0.80, 0.95), "spine_03": (0.88, 1, 0.92), "spine_02": (0.93, 1, 0.95), "hand": (0.90, 0.94, 0.90),
            "upperarm": (0.84, 0.97, 0.84), "lowerarm": (0.86, 0.97, 0.86), "thigh": (0.90, 1, 0.90), "calf": (0.88, 1, 0.88)},
    "child": {"Head": (1.72, 1.56, 1.66), "neck_01": (0.86, 0.55, 0.90), "clavicle": (0.85, 0.66, 0.85), "spine_03": (0.78, 0.92, 0.90), "spine_02": (0.88, 0.92, 0.98), "spine_01": (1.0, 0.92, 1.04),
              "pelvis": (0.92, 0.92, 0.96), "hand": (0.98, 0.90, 0.98), "upperarm": (0.80, 0.84, 0.80), "lowerarm": (0.88, 0.84, 0.88), "thigh": (0.88, 0.88, 0.88), "calf": (0.90, 0.88, 0.90)},
}
# How much larger than the others' a figure's face is, before it is made smaller as a whole.
FACE = {"woman": 1.0, "man": 1.0, "child": 1.58}
# Where the lips meet, from the middle of the eyes.
MOUTH = {"woman": -0.0745, "man": -0.0805, "child": -0.1130}
# How far the arms come down from the source's T.
REST_ARM = math.radians(66)


def rotation(axis, angle):
    """A 3x3 turn about an axis."""
    axis = np.asarray(axis, float) / np.linalg.norm(axis)
    k = np.array(((0, -axis[2], axis[1]), (axis[2], 0, -axis[0]), (-axis[1], axis[0], 0)))
    return np.eye(3) + math.sin(angle) * k + (1 - math.cos(angle)) * k @ k


def between(a, b):
    """The shortest turn from one direction to another."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis = np.cross(a, b)
    if np.linalg.norm(axis) < 1e-8:
        return np.eye(3) if a @ b > 0 else rotation(np.cross(a, X) if abs(a @ X) < 0.9 else np.cross(a, Y), math.pi)
    return rotation(axis, math.atan2(np.linalg.norm(axis), a @ b))


def frame_of(f, n):
    """The axes of a hand whose fingers point along ``f`` and whose palm faces ``n``."""
    f = f / np.linalg.norm(f)
    n = n - f * (n @ f)
    n = n / np.linalg.norm(n)
    return np.column_stack((f, n, np.cross(f, n)))


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


# ---------------------------------------------------------------- the body

class Body:
    """A figure's skin, eyes and brows as arrays, and its joints. Blender's axes: the figure looks along -Y."""

    def __init__(self, figure, files):
        self.figure = figure
        gltf, blob = files
        data = json.load(open(gltf))
        data["buffers"][0]["uri"] = "data:application/octet-stream;base64," + base64.b64encode(open(blob, "rb").read()).decode()
        for unused in ("images", "textures", "samplers"):
            data.pop(unused, None)
        data["materials"] = [{"name": f"source{i}"} for i in range(len(data["materials"]))]
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "body.gltf")
            json.dump(data, open(path, "w"))
            before = set(bpy.data.objects)
            bpy.ops.import_scene.gltf(filepath=path, merge_vertices=True)
        made = [o for o in bpy.data.objects if o not in before]
        rig = next(o for o in made if o.type == "ARMATURE")
        bones = [b for b in rig.data.bones if "_leaf" not in b.name]
        self.names = [b.name for b in bones]
        self.at = {name: i for i, name in enumerate(self.names)}
        self.parent = [self.at[b.parent.name] if b.parent else -1 for b in bones]
        self.B = np.array([b.matrix_local for b in bones], float)
        self.length = [b.length for b in bones]
        self.meshes = {}
        for o in made:
            if o.type == "MESH" and o.find_armature():
                name = "skin" if len(o.data.vertices) > 2000 else "eyes" if "Eye" in o.name and "brow" not in o.name or o.name.startswith("Face.001") else "brows"
                self.meshes[name] = self.read(o)
        for o in made:
            bpy.data.objects.remove(o)

    def read(self, o):
        mesh = o.data
        mesh.calc_loop_triangles()
        V = np.array([v.co for v in mesh.vertices], float)
        F = np.array([t.vertices for t in mesh.loop_triangles], int)
        W = np.zeros((len(V), len(self.names)))
        for v in mesh.vertices:
            for g in v.groups:
                name = o.vertex_groups[g.group].name.replace("_04_leaf", "_03").replace("ball_leaf", "ball")
                W[v.index, self.at[name]] += g.weight
        return {"V": V, "F": F, "W": W / W.sum(1, keepdims=True)}

    def joint(self, name):
        return self.B[self.at[name]][:3, 3]

    def children(self, i):
        return [k for k, p in enumerate(self.parent) if p == i]

    def reshape(self):
        """Other proportions, and the arms down."""
        ground = self.meshes["skin"]["V"][:, 2].min()
        scales = PROPORTIONS[self.figure]
        full, bare = np.zeros_like(self.B), np.zeros_like(self.B)
        for i, name in enumerate(self.names):
            p = self.parent[i]
            stem = name.removesuffix("_l").removesuffix("_r")
            if any(stem.startswith(f) for f in ("thumb", "index", "middle", "ring", "pinky")):
                stem = "hand"
            across, along, through = scales.get(name, scales.get(stem, (1, 1, 1)))
            R = self.B[i][:3, :3]
            lateral = 0 if abs(R[0, 0]) > abs(R[0, 2]) else 2
            size = np.array([through, along, through], float)
            size[lateral] = across
            size[2 - lateral] = through
            if p < 0:
                turned, at = R, self.B[i][:3, 3]
            else:
                rel = np.linalg.inv(self.B[p]) @ self.B[i]
                turned, at = bare[p][:3, :3] @ rel[:3, :3], (full[p] @ rel[:, 3])[:3]
            if stem == "upperarm":
                side = 1 if name.endswith("_l") else -1
                turned = rotation(Y, side * REST_ARM) @ turned
            if stem == "lowerarm":
                turned = rotation(X, 0.16) @ turned
            bare[i] = np.eye(4)
            bare[i][:3, :3], bare[i][:3, 3] = turned, at
            full[i] = bare[i].copy()
            full[i][:3, :3] = turned * size
        move = np.array([f @ np.linalg.inv(b) for f, b in zip(full, self.B)])
        for part in self.meshes.values():
            part["V"] = skinned(part, move)
        self.B = bare
        if self.figure == "child":  # shorter legs stand on the ground as well
            ground -= self.meshes["skin"]["V"][:, 2].min()
            self.B[:, 2, 3] += ground
            for part in self.meshes.values():
                part["V"][:, 2] += ground
        self.soften()

    def soften(self):
        """Everyday people: the source's muscles go, and its stern look."""
        skin = self.meshes["skin"]
        V, W = skin["V"], skin["W"]
        some = lambda *names: np.clip(sum(W[:, i] for n, i in self.at.items() if n.startswith(names)), 0, 1)
        ahead = np.clip((self.joint("spine_03")[1] - V[:, 1]) / 0.06, 0, 1)
        trunk, limbs = some("spine", "clavicle", "pelvis"), some("thigh", "calf", "upperarm", "lowerarm")
        much = smoothed(V, skin["F"], 90)
        little = smoothed(V, skin["F"], 14)
        child = self.figure == "child"
        a, b = (trunk * (1.0 if child else ahead) * {"woman": 0.75, "man": 0.6, "child": 0.9}[self.figure])[:, None], (np.clip(limbs + trunk, 0, 1) * (1.0 if child else 0.8))[:, None]
        V = V * (1 - b) + little * b
        V = V * (1 - a) + much * a
        eyes = self.meshes["eyes"]["V"]
        ey, ez = eyes[:, 1].min(), (eyes[:, 2].min() + eyes[:, 2].max()) / 2
        h = FACE[self.figure]
        front = np.clip((ey + 0.05 * h - V[:, 1]) / (0.03 * h), 0, 1)
        V[:, 2] += 0.0055 * h * np.exp(-(((np.abs(V[:, 0]) - 0.024 * h) / (0.010 * h)) ** 2 + ((V[:, 2] - ez - MOUTH[self.figure]) / (0.012 * h)) ** 2)) * front
        if child:
            V = self.round_face(V, W, ey, ez, h)
            V, self.meshes["eyes"]["V"] = (self.wide_eyed(points, ey, ez, h) for points in (V, eyes))
        skin["V"] = V
        # Level brows, a little thinner. Those of the woman's source hold her lashes too, which stay.
        P = self.meshes["brows"]["V"]
        for side in (-1, 1):
            on = (P[:, 0] * side > 0) & (P[:, 2] > ez + 0.014 * h)
            x, z = np.abs(P[on, 0]), P[on, 2]
            slope, level = np.polyfit(x, z, 1)
            P[on, 2] = (z - slope * x - level) * 0.72 - 0.06 * (x - x.mean()) + slope * x.mean() + level + 0.001
        if child:
            self.meshes["brows"] = self.fine_brows(ey, ez, h)

    def fine_brows(self, ey, ez, h):
        """Two thin arches on the skin, in place of the source's."""
        tree, V, F, steps = tree_of(self.meshes["skin"]), [], [], 9
        for side in (-1, 1):
            for k in range(steps):
                u = k / (steps - 1)
                x, z = side * (0.0135 + 0.0315 * u) * h, ez + (0.0285 + 0.0055 * math.sin(math.pi * min(1, u * 1.15) * 0.8) - 0.0035 * u) * h
                half = (0.0024 - 0.0013 * u) * h
                for up in (-half, half):
                    hit, normal, _, _ = tree.ray_cast(Vector((x, ey - 0.2, z + up)), Vector((0, 1, 0)))
                    V.append(np.array(hit + normal * 0.0016 * h))
                if k:
                    a = len(V) - 4
                    quad = (a, a + 2, a + 3, a + 1) if side > 0 else (a, a + 1, a + 3, a + 2)
                    F += [(quad[0], quad[1], quad[2]), (quad[0], quad[2], quad[3])]
        W = np.zeros((len(V), len(self.names)))
        W[:, self.at["Head"]] = 1
        return {"V": np.array(V), "F": np.array(F, int), "W": W}

    def wide_eyed(self, V, ey, ez, h):
        """Opens the eyes: what is round them moves away from their middle."""
        V = V.copy()
        eyes = self.meshes["eyes"]["V"]
        ahead = np.clip((ey + 0.05 * h - V[:, 1]) / (0.02 * h), 0, 1)
        for side in (-1, 1):
            eye = eyes[eyes[:, 0] * side > 0]
            x, z = (eye[:, 0].min() + eye[:, 0].max()) / 2, ez
            dx, dz = V[:, 0] - x, V[:, 2] - z
            near = np.exp(-((dx / (0.030 * h)) ** 4 + (dz / (0.024 * h)) ** 4)) * ahead
            V[:, 0] += 0.10 * dx * near
            V[:, 2] += 0.72 * dz * near
        return V

    def round_face(self, V, W, ey, ez, h):
        """A child's face: the source's brow, jaw and cheekbones go, the cheeks are full and the chin is small."""
        head = np.clip(W[:, self.at["Head"]], 0, 1)
        soft = smoothed(V, self.meshes["skin"]["F"], 26)
        z = (V[:, 2] - ez) / h
        # The eyes' surroundings and the lips keep their shape.
        near = np.exp(-(((np.abs(V[:, 0]) / h - 0.032) / 0.020) ** 2 + (z / 0.014) ** 2)) + np.exp(-((V[:, 0] / h / 0.026) ** 2 + ((V[:, 2] - ez - MOUTH[self.figure]) / h / 0.012) ** 2))
        much = (head * np.clip(1 - 1.3 * near, 0, 1) * np.where(V[:, 1] < ey + 0.10 * h, 0.75, 0.3))[:, None]
        V = V * (1 - much) + soft * much
        ahead = np.clip((ey + 0.075 * h - V[:, 1]) / (0.05 * h), 0, 1) * head
        # Shorter below the mouth, and full beside it.
        below = np.clip((MOUTH[self.figure] / h - 0.004 - z) / 0.03, 0, 1) * head
        V = V.copy()
        V[:, 2] += 0.010 * h * below
        V[:, 1] += 0.006 * h * below * ahead
        cheek = np.exp(-(((np.abs(V[:, 0]) / h - 0.046) / 0.020) ** 2 + ((z + 0.052) / 0.024) ** 2)) * ahead
        V[:, 0] += np.sign(V[:, 0]) * 0.0065 * h * cheek
        V[:, 1] -= 0.0045 * h * cheek
        # A small nose that points up a little.
        nose = np.exp(-((V[:, 0] / h / 0.016) ** 2 + ((z + 0.034) / 0.020) ** 2)) * ahead
        face = ey - 0.004 * h
        V[:, 1] += np.clip(face - V[:, 1], 0, None) * 0.52 * nose
        V[:, 2] += 0.005 * h * nose
        return V


def skinned(part, move):
    h = np.column_stack((part["V"], np.ones(len(part["V"]))))
    return np.einsum("vb,bij,vj->vi", part["W"], move, h)[:, :3]


def normals(V, F):
    n = np.zeros_like(V)
    a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
    face = np.cross(b - a, c - a)
    for k in range(3):
        np.add.at(n, F[:, k], face)
    return unit(n)


def cut(part, field):
    """What lies where a field (one number a vertex) is above 0, cut along its zero line. Every array of the part follows."""
    F, g = part["F"], field.copy()
    arrays = {k: v for k, v in part.items() if k != "F"}
    count, extra, made, faces = len(g), [], {}, []

    def crossing(i, j):
        key = (min(i, j), max(i, j))
        if key not in made:
            a, b = key
            made[key] = count + len(extra)
            extra.append((a, b, min(max(g[a] / (g[a] - g[b]), 0.02), 0.98)))
        return made[key]

    for tri in F:
        loop = []
        for k in range(3):
            i, j = tri[k], tri[(k + 1) % 3]
            if g[i] > 0:
                loop.append(i)
            if (g[i] > 0) != (g[j] > 0):
                loop.append(crossing(i, j))
        for k in range(1, len(loop) - 1):
            faces.append((loop[0], loop[k], loop[k + 1]))
    faces = np.array(faces, int).reshape(-1, 3)
    if extra:
        a, b, t = (np.array(c) for c in zip(*extra))
        for name, values in arrays.items():
            s = t.reshape((-1,) + (1,) * (values.ndim - 1))
            arrays[name] = np.concatenate((values, values[a] * (1 - s) + values[b] * s))
    used, back = np.unique(faces, return_inverse=True)
    return {**{name: values[used] for name, values in arrays.items()}, "F": back.reshape(-1, 3)}


def rim(F):
    """The open edges, in the direction of their triangle."""
    edges = {}
    for tri in F:
        for k in range(3):
            i, j = tri[k], tri[(k + 1) % 3]
            edges[(i, j)] = edges.get((i, j), 0) + 1
    return [(i, j) for (i, j) in edges if (j, i) not in edges]


def smoothed(V, F, times, much=0.5, edge=0.35):
    """Vertices drawn to the middle of their neighbours; those on an open edge only along it."""
    i = np.concatenate((F[:, 0], F[:, 1], F[:, 2], F[:, 1], F[:, 2], F[:, 0]))
    j = np.concatenate((F[:, 1], F[:, 2], F[:, 0], F[:, 0], F[:, 1], F[:, 2]))
    open_ = np.array(rim(F), int).reshape(-1, 2)
    on_edge = np.zeros(len(V), bool)
    on_edge[open_.ravel()] = True
    keep = ~on_edge[i]
    i, j = np.concatenate((i[keep], open_[:, 0], open_[:, 1])), np.concatenate((j[keep], open_[:, 1], open_[:, 0]))
    degree = np.maximum(np.bincount(i, minlength=len(V)), 1)[:, None]
    rate = np.where(on_edge, edge, much)[:, None]
    for _ in range(times):
        total = np.zeros_like(V)
        np.add.at(total, i, V[j])
        V = V + rate * (total / degree - V)
    return V


def falling(V, axis, top, share=1.0, only=None):
    """Cloth below a height hangs straight: at least as far from an axis as it is there, all round."""
    centre = axis(V[:, 2])
    d = V[:, :2] - centre
    r, turn = np.hypot(d[:, 0], d[:, 1]), np.arctan2(d[:, 0], d[:, 1])
    on = np.ones(len(V), bool) if only is None else only
    bins = np.linspace(-math.pi, math.pi, 25)
    ring = on & (np.abs(V[:, 2] - top) < 0.03)
    if not ring.any():
        return V
    turns, far = turn[ring], r[ring]
    at = [np.max(far[np.abs((turns - b + math.pi) % math.tau - math.pi) < 0.28], initial=np.median(far)) for b in bins]
    want = np.interp(turn, bins, at) * share
    ease = np.clip((top - V[:, 2]) / 0.05, 0, 1) * on
    grown = np.where(r < want, r + (want - r) * ease, r)
    out = V.copy()
    out[:, :2] = centre + d * (grown / np.maximum(r, 1e-6))[:, None]
    return out


def tree_of(part):
    return BVHTree.FromPolygons([Vector(v) for v in part["V"]], [tuple(int(i) for i in f) for f in part["F"]])


def held_off(V, tree, least):
    """Pushes points out to at least a distance from the skin."""
    out = V.copy()
    for i, v in enumerate(V):
        near, normal, _, _ = tree.find_nearest(Vector(v))
        gap = (Vector(v) - near).dot(normal)
        want = least[i] if hasattr(least, "__len__") else least
        if gap < want:
            out[i] = np.array(near + normal * want)
    return out


def shell(part, tree, field, off, smooth, colour=None, turned=0.02, keep=0.7, hang=None):
    """A garment: the skin where ``field`` is above 0, held ``off`` it, its edges turned in."""
    cloth = cut({**part, "g": field}, field)
    if "off" in cloth:
        del cloth["off"]
    g = cloth.pop("g")
    distance = off(cloth["V"], g) if callable(off) else np.full(len(g), off)
    V = smoothed(cloth["V"], cloth["F"], smooth)
    V = V + normals(V, cloth["F"]) * distance[:, None] * 0.8
    for _ in range(3):
        V = held_off(V, tree, distance * keep)
        V = smoothed(V, cloth["F"], 2)
    V = held_off(V, tree, distance * keep * 0.8)
    if hang:
        V, cloth["W"] = hang(V, cloth["W"])
    tone = colour(V, g) if colour else np.ones((len(V), 3))
    F, W = cloth["F"], cloth["W"]
    # The turned-in edge.
    edges = rim(F)
    ring = sorted({i for edge in edges for i in edge})
    inner = {i: len(V) + k for k, i in enumerate(ring)}
    inside = []
    for i in ring:
        near, normal, _, _ = tree.find_nearest(Vector(V[i]))
        inside.append(np.array(near - normal * 0.006) if turned else V[i])
    lip = [tri for i, j in edges for tri in ((j, i, inner[i]), (j, inner[i], inner[j]))]
    return {"V": np.concatenate((V, np.array(inside).reshape(-1, 3))), "F": np.concatenate((F, np.array(lip, int).reshape(-1, 3))),
            "W": np.concatenate((W, W[ring])), "C": np.concatenate((tone, tone[ring] * 0.6))}


def joined(parts):
    out, base = {"V": [], "F": [], "W": [], "C": []}, 0
    for part in parts:
        out["V"].append(part["V"])
        out["F"].append(part["F"] + base)
        out["W"].append(part["W"])
        out["C"].append(part["C"])
        base += len(part["V"])
    return {k: np.concatenate(v) for k, v in out.items()}


def solid(build, colour, weights):
    """A small solid from the furniture recipe's makers, on given weights."""
    s = K["Shape"]("solid")
    build(s)
    V, F = [], []
    for bm, *_ in s.solids:
        bm.verts.index_update()
        base = len(V)
        V += [(v.co.x, -v.co.z, v.co.y) for v in bm.verts]
        for face in bm.faces:
            loop = [base + v.index for v in face.verts]
            F += [(loop[0], loop[k], loop[k + 1]) for k in range(1, len(loop) - 1)]
        bm.free()
    V = np.array(V)
    return {"V": V, "F": np.array(F, int), "W": np.tile(weights, (len(V), 1)), "C": np.tile(np.array(colour, float), (len(V), 1))}


def gltf_point(v):
    return (v[0], v[2], -v[1])


# ---------------------------------------------------------------- dressing

class Tailor:
    def __init__(self, body):
        self.body = body
        self.skin = body.meshes["skin"]
        V, W, at = self.skin["V"], self.skin["W"], body.at
        self.tree = tree_of(self.skin)
        limb = lambda stems, side: sum(W[:, i] for n, i in at.items() if n.endswith(side) and n.split("_")[0] in stems)
        arm = ("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky")
        self.arm = np.zeros(len(V), bool)
        self.reach = np.full(len(V), 9.0)  # how far along its arm a point lies
        for side in ("_l", "_r"):
            on = limb(arm, side) > 0.5
            s, e, h = (body.joint(n + side) for n in ("upperarm", "lowerarm", "hand"))
            upper, lower = np.linalg.norm(e - s), np.linalg.norm(h - e)
            along = (V - s) @ ((e - s) / upper)
            beyond = (V - e) @ ((h - e) / lower)
            t = np.where(beyond > 0, upper + beyond, np.minimum(along, upper))
            self.arm |= on
            self.reach = np.where(on, t, self.reach)
            self.elbow, self.wrist = upper, upper + lower
        head = W[:, at["Head"]] + W[:, at["neck_01"]]
        self.head = head > 0.5
        neck = body.joint("neck_01") + (body.joint("Head") - body.joint("neck_01")) * {"woman": 0.05, "man": 0.45, "child": -0.10}[body.figure]
        self.h = FACE[body.figure]
        self.throat = neck
        # The neckline is a plane, lower before than behind.
        self.up = unit(np.array((0, -0.42, 1.0)))
        self.neck = (V - neck) @ self.up
        eyes = body.meshes["eyes"]["V"]
        self.eye = np.array((0, eyes[:, 1].min(), (eyes[:, 2].min() + eyes[:, 2].max()) / 2))
        self.weights = lambda point: W[np.argmin(((V - point) ** 2).sum(1))]

    # -- skin

    def arms(self):
        part = cut(self.skin, np.where(self.arm, np.minimum(self.reach - self.elbow * 0.45, self.wrist - 0.03 - self.reach), -1.0))
        return {**part, "C": np.ones((len(part["V"]), 3))}

    def legs(self, hem):
        """What short trousers leave bare, down to the shins that are always there."""
        V = self.skin["V"]
        part = cut(self.skin, np.where(self.arm | self.head, -1.0, np.minimum(hem + 0.05 - V[:, 2], V[:, 2] - 0.20)))
        return {**part, "C": np.ones((len(part["V"]), 3))}

    def bare(self):
        V, at = self.skin["V"], self.body.at
        field = np.where(self.arm, self.reach - self.wrist + 0.034, np.where(self.head, 1.0, self.neck + 0.075))
        shin = (V[:, 2] < 0.24) & ~self.arm
        field = np.where(shin, np.minimum(0.24 - V[:, 2], V[:, 2] - 0.06), field)
        part = cut(self.skin, field)
        V = part["V"]
        colour = np.ones((len(V), 3))
        ex, ey, ez = self.eye
        s, h = {"woman": 1.0, "man": 1.05, "child": 1.0}[self.body.figure], self.h
        # Warm cheeks, nose and lips; the game tints the whole.
        front = np.clip((ey + 0.055 * h - V[:, 1]) / (0.03 * h), 0, 1)
        spot = lambda x, z, rx, rz: np.exp(-(((np.abs(V[:, 0]) - x * h) / (rx * h)) ** 2 + ((V[:, 2] - ez - z * h) / (rz * h)) ** 2)) * front
        blush = 0.8 * spot(0.040 * s, -0.036, 0.020, 0.016) + 0.5 * spot(0, -0.036, 0.012, 0.012)
        lips = np.clip(1.6 * spot(0, MOUTH[self.body.figure] / h, 0.021 * s, 0.0085) - 0.25, 0, 1)
        for amount, tone in ((blush, (1.0, 0.82, 0.78)), (lips, (0.84, 0.52, 0.50) if self.body.figure == "woman" else (0.90, 0.68, 0.64))):
            colour *= 1 - amount[:, None] * (1 - np.array(tone))
        fingers = sum(part["W"][:, i] for n, i in at.items() if n.endswith(("_03_l", "_03_r")))
        colour *= 1 - 0.25 * np.clip(fingers, 0, 1)[:, None] * (1 - np.array((1.0, 0.84, 0.80)))
        return {**part, "C": colour}

    def face(self):
        """Eyes that look ahead."""
        part = self.body.meshes["eyes"]
        V, colour = part["V"], np.zeros((len(part["V"]), 3))
        for side in (-1, 1):
            on = V[:, 0] * side > 0
            eye = V[on]
            x, z = (eye[:, 0].min() + eye[:, 0].max()) / 2, (eye[:, 2].min() + eye[:, 2].max()) / 2
            x -= side * 0.0008
            child = self.body.figure == "child"
            z -= 0.0036 * self.h * child
            r = np.hypot(V[:, 0] - x, V[:, 2] - z) / self.h
            pupil, iris = (0.0064, 0.0128) if child else (0.0042, 0.0088)
            tone = np.where(r[:, None] < pupil, (0.012, 0.010, 0.010), np.where(r[:, None] < iris, (0.11, 0.060, 0.032), (0.80, 0.78, 0.74)))
            colour = np.where(on[:, None], tone, colour)
        return {**part, "C": colour}

    def brows(self):
        part = self.body.meshes["brows"]
        return {**part, "V": part["V"] + np.array((0, -0.0012 * self.h, 0)), "C": np.full((len(part["V"]), 3), 0.80 if self.body.figure == "child" else 0.55)}

    # -- clothes

    def top(self, sleeve, off, hem, smooth, collar=None, band=0.0, tight=0.7, sleeves=1.0):
        """``sleeve`` is its length along the arm, ``hem`` its height above the hip joints."""
        V = self.skin["V"]
        low = self.body.joint("thigh_l")[2] + hem
        body = np.minimum(V[:, 2] - low, -self.neck + 0.004)
        field = np.where(self.arm, sleeve - self.reach, np.where(self.head, np.minimum(-self.neck + 0.004, 1), body))

        def far(V, g):
            loose = off * (1 + 0.35 * np.clip((self.body.joint("spine_02")[2] - V[:, 2]) / 0.15, 0, 1))
            return np.where(g < band, loose * 1.12, loose) if band else loose

        def colour(V, g):
            tone = np.ones((len(V), 3))
            if band:
                # Ribs of a knitted edge.
                rib = 0.80 + 0.08 * np.sign(np.sin(np.arctan2(V[:, 1], V[:, 0]) * 60))
                tone *= np.where(g < band, rib, 1.0)[:, None]
            else:
                tone *= np.where(g < 0.016, 0.90, 1.0)[:, None]
            if sleeves < 1:
                tone *= np.where(np.abs(V[:, 0]) > self.body.joint("upperarm_l")[0], sleeves, 1.0)[:, None]
            return tone

        hips = self.body.joint("thigh_l")[2] + 0.07
        middle = self.body.joint("pelvis")[1] - 0.005

        def hang(V, W):
            on = np.abs(V[:, 0]) < 0.25
            arms = sum(W[:, i] for n, i in self.body.at.items() if n.startswith(("upperarm", "lowerarm", "hand"))) > 0.3
            V = falling(V, lambda z: np.array((0.0, middle)), hips, 1.0, on & ~arms)
            # The hem goes with the hips more than with either leg.
            share = (np.clip((hips - V[:, 2]) / 0.06, 0, 1) * 0.6 * ~arms)[:, None]
            whole = np.zeros_like(W)
            whole[:, self.body.at["pelvis"]] = 1
            return V, W * (1 - share) + whole * share

        return shell(self.skin, self.tree, field, far, smooth, colour, keep=tight, hang=hang)

    def tee(self, sleeves=1.0):
        return joined([self.top(self.elbow * 0.62, 0.013, -0.03, 24, sleeves=sleeves), self.collar(0.012, 0.008, 0.0, 0.88)])

    def jumper(self):
        cloth = self.top(self.wrist - 0.012, 0.020, -0.015, 34, band=0.042)
        return joined([cloth, self.collar(0.024, 0.012, 0.020, 0.80)])

    def shirt(self):
        cloth = self.top(self.wrist - 0.02, 0.014, -0.045, 24)
        parts = [cloth, self.collar(0.034, 0.015, 0.0, 0.95, fold=0.034)]
        tree = BVHTree.FromPolygons([Vector(v) for v in cloth["V"]], [tuple(int(i) for i in f) for f in cloth["F"]])
        top, low = self.throat[2] - 0.055, self.body.joint("thigh_l")[2] - 0.03
        # The placket with its buttons.
        rows = []
        for k in range(12):
            z = low + (top - low) * k / 11
            for x in (-0.017, 0.017):
                hit, normal, _, _ = tree.ray_cast(Vector((x, -1, z)), Vector((0, 1, 0)))
                rows.append((np.array(hit + normal * 0.0025), self.weights(np.array(hit))))
        V, W = (np.array(c) for c in zip(*rows))
        F = [tri for k in range(11) for a in (2 * k,) for tri in ((a, a + 1, a + 3), (a, a + 3, a + 2))]
        parts.append({"V": V, "F": np.array(F, int), "W": W, "C": np.full((len(V), 3), 0.90)})
        for k in range(6):
            z = low + 0.05 + (top - low - 0.06) * k / 5
            hit, normal, _, _ = tree.ray_cast(Vector((0, -1, z)), Vector((0, 1, 0)))
            p = np.array(hit + normal * 0.004)
            parts.append(solid(lambda s: s.ball(gltf_point(p), (0.013, 0.013, 0.006), "paint", (255,) * 3, 1), (0.93, 0.90, 0.84), self.weights(p)))
        return joined(parts)

    def collar(self, high, out, lean, tone, fold=0.0):
        """A band round the neck that stands up, and maybe folds over."""
        neck, sides = self.throat, 28
        ahead = unit(np.cross(X, self.up))
        rows = []
        steps = [(0.0, 0.004), (high, 0.0), (high, 0.007)] + ([(high - fold * 0.9, out + 0.012), (high - fold * 0.9, out + 0.004)] if fold else [(0.002, 0.012)])
        for h, r in steps:
            row = []
            for k in range(sides):
                turn = math.tau * (k + 0.5) / sides
                d = X * math.sin(turn) + ahead * math.cos(turn)
                # As wide as the neck is there.
                centre = neck + self.up * 0.012 + np.array((0, 0.0, 0))
                hit, _, _, far = self.tree.ray_cast(Vector(centre), Vector(d))
                wide = min(far, 0.074) if hit else 0.066
                low = 0.7 * fold * max(0.0, 1 - abs(((turn + math.pi) % math.tau) - math.pi) / 0.5) if h < high and h > 0.002 else 0
                row.append(centre + d * (wide + out * 0.5 + r) + self.up * (h - 0.004 - low))
            rows.append(row)
        V = np.array(rows).reshape(-1, 3)
        F = []
        for a in range(len(rows) - 1):
            for k in range(sides):
                i, j = a * sides + k, a * sides + (k + 1) % sides
                F += [(i, j + sides, j), (i, i + sides, j + sides)]
        F = np.array(F, int)
        centre = V.mean(0)
        if ((V[F[0]].mean(0) - centre) @ np.cross(V[F[0, 1]] - V[F[0, 0]], V[F[0, 2]] - V[F[0, 0]])) > 0:
            F = F[:, ::-1]
        # The first row is the inside of the band.
        W = np.array([self.weights(v) for v in np.tile(np.array(rows[0]), (len(rows), 1))])
        return {"V": V, "F": F, "W": W, "C": np.full((len(V), 3), tone)}

    def trousers(self, off, long, smooth, turn_up=0.0, flare=0.0):
        V = self.skin["V"]
        waist = self.body.joint("spine_01")[2] - 0.01
        field = np.where(self.arm | self.head, -1.0, np.minimum(waist - V[:, 2], V[:, 2] - long))
        knee = self.body.joint("calf_l")[2]

        def far(V, g):
            loose = off * (1 + 0.9 * np.clip((knee + 0.1 - V[:, 2]) / 0.35, 0, 1))
            if flare:  # wide below the hips
                loose = off + flare * np.clip((self.body.joint("thigh_l")[2] - 0.02 - V[:, 2]) / 0.25, 0, 1)
            return np.where(V[:, 2] < long + turn_up, loose + 0.005, loose) if turn_up else loose

        def colour(V, g):
            tone = np.ones((len(V), 3))
            seam = np.abs(np.abs(V[:, 0]) - (0.09 + 0.05 * (V[:, 2] / knee - 1))) < 0
            tone *= np.where((V[:, 2] < long + turn_up) & (turn_up > 0), 1.0, 0.86 if turn_up else 0.95)[:, None]
            return np.where(seam[:, None], tone * 0.8, tone)

        def hang(V, W):
            for s, sign in (("l", 1), ("r", -1)):
                a, b = self.body.joint(f"calf_{s}"), self.body.joint(f"foot_{s}")
                line = lambda z: a[:2] + (b[:2] - a[:2]) * np.clip((a[2] - z) / (a[2] - b[2]), 0, 1)[:, None]
                V = falling(V, line, a[2] + 0.05, 0.96, V[:, 0] * sign > 0)
            return V, W

        return shell(self.skin, self.tree, field, far, smooth, colour, keep=0.75, hang=hang)

    def shoes(self):
        """Shoes lofted from heel to toe round the foot, on a sole."""
        parts, sides = [], 14
        for s, sign in (("l", 1), ("r", -1)):
            V, W, at = self.skin["V"], self.skin["W"], self.body.at
            foot = V[(W[:, at[f"foot_{s}"]] + W[:, at[f"ball_{s}"]]) > 0.5]
            foot = foot[foot[:, 2] < 0.10]
            ahead = unit((self.body.joint(f"ball_{s}") - self.body.joint(f"foot_{s}")) * (1, 1, 0))
            left = np.array((-ahead[1], ahead[0], 0))
            y, x = foot @ ahead, foot @ left
            low, high = y.min() - 0.010, y.max() + 0.014
            stations = np.linspace(0, 1, 13)
            middle, wide, tall = [], [], []
            for u in stations:
                near = np.abs(y - (low + (high - low) * min(max(u, 0.06), 0.93))) < 0.018
                middle.append((x[near].min() + x[near].max()) / 2)
                wide.append((x[near].max() - x[near].min()) / 2 + 0.007)
                tall.append(min(foot[near, 2].max() + 0.012, 0.085))
            ease = lambda v: np.convolve(np.pad(v, 1, "edge"), (0.25, 0.5, 0.25), "valid")
            middle, wide, tall = ease(ease(middle)), ease(wide), ease(ease(tall))
            rows, tones = [], []
            for u, m, w, h in zip(stations, middle, wide, tall):
                # Round at both ends, seen from above and from the side.
                end = math.sqrt(max(0.0, 1 - max(0.0, (u - 0.72) / 0.28) ** 2.4)) * math.sqrt(max(0.0, 1 - max(0.0, (0.16 - u) / 0.16) ** 2.6))
                w, top = max(w * end, 0.006), SOLE + 0.024 + (h - SOLE - 0.024) * max(end, 0.1) ** 0.7
                here = ahead * (low + (high - low) * u) + left * m
                for r_, z, tone in ((0.97, SOLE, 0.55), (1.03, SOLE + 0.004, 0.62), (1.03, SOLE + 0.020, 0.72)):
                    for e in (-1, 1):
                        rows.append(here * (1, 1, 0) + left * e * w * r_ + Z * z)
                        tones.append(tone)
                for k in range(sides - 6):
                    a = math.pi * k / (sides - 7)
                    c, d = math.cos(a), math.sin(a)
                    rows.append(here * (1, 1, 0) + left * -c * w * (0.98 if d < 0.1 else 1.0) * (1 - 0.18 * d * d) + Z * (SOLE + 0.022 + (top - SOLE - 0.022) * d ** 0.75))
                    tones.append(1.0)
            ring = [0, 2, 4, *range(6, sides), 5, 3, 1]
            F = []
            for a in range(len(stations) - 1):
                for k in range(sides):
                    i, j = a * sides + ring[k], a * sides + ring[(k + 1) % sides]
                    F += [(i, i + sides, j + sides), (i, j + sides, j)]
            last = (len(stations) - 1) * sides
            for k in range(1, sides - 1):
                F += [(ring[0], ring[k], ring[k + 1]), (last + ring[0], last + ring[k + 1], last + ring[k])]
            V_, F = np.array(rows), np.array(F, int)
            a, b, c = V_[F[len(F) // 2]]
            if np.cross(b - a, c - a) @ ((a + b + c) / 3 - V_.mean(0)) < 0:
                F = F[:, ::-1]
            W_ = np.array([self.weights(v) for v in V_])
            parts.append({"V": V_, "F": F, "W": W_, "C": np.tile(np.array(tones)[:, None], (1, 3))})
        return joined(parts)

    # -- hair

    def hair(self, style):
        V = self.skin["V"]
        ex, ey, ez = self.eye
        on = self.head
        skull = V[on & (V[:, 2] > ez)]
        middle = np.array((0, (skull[:, 1].min() + skull[:, 1].max()) / 2, ez + 0.02))
        wide = skull[:, 0].max()
        d = V - middle
        turn = np.degrees(np.arctan2(np.abs(d[:, 0]), -d[:, 1]))  # 0 is ahead, 180 behind
        h = self.h
        line = {"bob": [(0, 0.052), (30, 0.046), (48, 0.010), (62, -0.080), (100, -0.102), (180, -0.104)],
                "short": [(0, 0.082), (35, 0.078), (62, 0.034), (80, 0.0), (98, -0.022), (120, -0.050), (180, -0.092)],
                "bun": [(0, 0.080), (35, 0.070), (62, 0.030), (80, -0.004), (100, -0.030), (125, -0.062), (180, -0.098)],
                "curls": [(0, 0.074), (35, 0.068), (62, 0.030), (80, -0.004), (98, -0.030), (120, -0.062), (180, -0.102)]}[style]
        if self.body.figure == "child":  # hair that grows low, and falls into the forehead
            line = {"short": [(0, 0.050), (30, 0.054), (50, 0.044), (66, 0.012), (80, -0.004), *line[4:]], "curls": [(0, 0.056), (35, 0.052), (55, 0.034), *line[2:]]}.get(style, line)
        line = [(angle, high * h) for angle, high in line]
        field = V[:, 2] - ez - np.interp(turn, *zip(*line))
        ear = np.hypot((V[:, 1] - self.ear[1]) / (0.026 * h), (V[:, 2] - self.ear[2]) / (0.036 * h))
        if style != "bob":  # which covers the ears
            field = np.minimum(field, np.where(np.abs(V[:, 0]) > wide * 0.80, (ear - 1) * 0.03 * h, 1))
        field = np.where(on, field, -1.0)
        thick = {"short": (0.012, 0.030), "bun": (0.012, 0.022), "curls": (0.020, 0.042), "bob": (0.034, 0.030)}[style]
        thick = [deep * h for deep in thick]

        def off(V, g):
            d = unit(V - middle)
            top = np.clip(d[:, 2], 0, 1) ** 0.8
            deep = thick[0] + (thick[1] - thick[0]) * top
            if style == "short":  # combed to one side
                deep = deep + 0.012 * top * np.clip(-d[:, 1], 0, 1) + 0.006 * top * np.sin(V[:, 0] * 45 + 0.6)
            return deep * np.clip(0.30 + g / (0.030 * h), 0, 1)

        def colour(V, g):
            d = V - middle
            if style == "bob":  # straight down from the crown
                strand = np.arctan2(d[:, 0], d[:, 1]) * 30
            elif style == "bun":  # drawn to the back
                strand = np.arctan2(d[:, 0], d[:, 2] + 0.05) * 26
            else:
                strand = (d[:, 0] + 0.35 * d[:, 1]) * 260
            tone = 0.90 + 0.10 * np.sin(strand) * np.sin(strand * 0.37 + 1)
            return np.tile(tone[:, None], (1, 3))

        if style == "bob":  # over a head without ears
            flat = {**self.skin, "V": V.copy()}
            near = on & (np.hypot((V[:, 1] - self.ear[1]) / (0.055 * h), (V[:, 2] - self.ear[2]) / (0.065 * h)) < 1)
            flat["V"][near, 0] = np.clip(V[near, 0], -wide * 0.80, wide * 0.80)
            parts = [shell(flat, tree_of(flat), field, off, 30, colour, keep=0.8), self.brows()]
        else:
            parts = [shell(self.skin, self.tree, field, off, 8, colour, keep=0.9), self.brows()]
        rnd, head = C["rnd"], self.weights(middle + Z * 0.1)
        at = lambda p: gltf_point(p)
        if style == "bun":
            knot = middle + np.array((0, 0.112, 0.085)) * h
            parts.append(solid(lambda s: s.ball(at(knot), (0.088 * h, 0.080 * h, 0.080 * h), "paint", (255,) * 3, 2, 0.10, "bun"), (0.95,) * 3, head))
            parts.append(solid(lambda s: s.ball(at(knot - np.array((0, 0.034, 0.014)) * h), (0.060 * h, 0.056 * h, 0.050 * h), "paint", (255,) * 3, 1), (0.45,) * 3, head))
        if style == "curls":
            for k in range(64):
                y = 1 - 1.25 * (k + 0.5) / 64
                a, flat = 2.39996 * k, math.sqrt(1 - y * y)
                d = np.array((math.sin(a) * flat, -math.cos(a) * flat, y))
                hit, normal, _, _ = self.tree.ray_cast(Vector(middle + d * 0.4), Vector(-d))
                if hit is None:
                    continue
                p = np.array(hit)
                angle = math.degrees(math.atan2(abs(p[0] - middle[0]), -(p[1] - middle[1])))
                if p[2] - ez < np.interp(angle, *zip(*line)) + 0.004 or (abs(p[0]) > wide * 0.8 and np.hypot((p[1] - self.ear[1]) / (0.03 * h), (p[2] - self.ear[2]) / (0.04 * h)) < 1):
                    continue
                size = (0.044 + 0.016 * rnd("curl", k)) * h
                tone = 0.80 + 0.20 * rnd("tone", k)
                parts.append(solid(lambda s: s.ball(at(p + d * (0.018 + 0.010 * d[2]) * h), (size, size * 0.92, size), "paint", (255,) * 3, 1, 0.14, k), (tone,) * 3, head))
        return joined(parts)

    @property
    def ear(self):
        V = self.skin["V"]
        near = self.head & (np.abs(V[:, 2] - self.eye[2]) < 0.05 * self.h)
        far = V[near][np.argsort(-V[near][:, 0])[:12]].mean(0)
        return far + np.array((0, 0.0, 0.0))

    def pieces(self):
        if self.body.figure == "child":
            knee = self.body.joint("calf_l")[2]
            hem = knee + 0.015
            return {
                "skin": self.bare(), "face": self.face(), "hair.short": self.hair("short"), "hair.bob": self.hair("bob"), "hair.curls": self.hair("curls"),
                "top.tee": self.tee(), "top.tee.skin": self.arms(), "top.raglan": self.tee(0.40), "top.raglan.skin": self.arms(), "top.jumper": self.jumper(),
                "legs.jeans": self.trousers(0.012, 0.068, 24, 0.055), "legs.shorts": self.trousers(0.010, hem, 24, 0.035, 0.022), "legs.shorts.skin": self.legs(hem), "feet.shoes": self.shoes(),
            }
        chinos = self.trousers(0.012, 0.085, 24)
        return {
            "skin": self.bare(), "face": self.face(),
            "hair.short": self.hair("short"), "hair.bun": self.hair("bun"), "hair.curls": self.hair("curls"),
            "top.tee": self.tee(), "top.tee.skin": self.arms(), "top.shirt": self.shirt(), "top.jumper": self.jumper(),
            "legs.jeans": self.trousers(0.010, 0.068, 20, 0.045), "legs.chinos": chinos, "feet.shoes": self.shoes(),
        }


SOLE = -0.024  # how far a shoe's sole is below the source's bare foot; the clips stand that much higher

MATERIALS = {"skin": ("skin", 0.55), "face": ("eye", 0.12), "hair": ("hair", 0.6), "top": ("fabric", 0.95), "legs": ("fabric", 0.95), "feet": ("shoe", 0.5)}


def object_of(name, part, body, rig, material, lights, share):
    """A skinned object of a part, thinned out to a ``share`` of its triangles, with its colours and occlusion."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(v) for v in part["V"]], [], [tuple(int(i) for i in f) for f in part["F"]])
    colours = mesh.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    colours.data.foreach_set("color", np.column_stack((part["C"], np.ones(len(part["V"])))).ravel())
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    groups = [obj.vertex_groups.new(name=n) for n in body.names]
    strongest = np.argsort(-part["W"], 1)[:, :4]
    for v, bones in enumerate(strongest):
        weights = part["W"][v, bones]
        for b, w in zip(bones, weights / weights.sum()):
            if w > 0.002:
                groups[b].add([v], float(w), "REPLACE")
    bpy.context.view_layer.objects.active = obj
    if share < 1:
        thin = obj.modifiers.new("thin", "DECIMATE")
        thin.ratio, thin.use_symmetry = share, False
        bpy.ops.object.modifier_apply(modifier="thin")
    mesh = obj.data
    edit = bmesh.new()
    edit.from_mesh(mesh)
    for face in edit.faces:
        face.smooth = True
    for edge in edit.edges:
        if len(edge.link_faces) == 2 and edge.calc_face_angle(0) > math.radians(62) and ".hair." not in name:
            edge.smooth = False
    edit.to_mesh(mesh)
    edit.free()
    if lights is not None:
        colours = mesh.color_attributes["Color"]
        rays = list(K["directions"](24))
        for i, vertex in enumerate(mesh.vertices):
            turn = Vector((0, 0, 1)).rotation_difference(vertex.normal).to_matrix()
            start, dark = vertex.co + vertex.normal * 0.004, 0.0
            for ray in rays:
                hit, facing, _, far = lights.ray_cast(start, turn @ ray, 0.16)
                if hit is not None and facing.dot(turn @ ray) < 0:
                    dark += 1 - far / 0.16
            shade = 1 - 0.6 * dark / len(rays)
            c = colours.data[i].color
            colours.data[i].color = (c[0] * shade, c[1] * shade, c[2] * shade, 1)
    for vertex in mesh.vertices:
        vertex.co *= SIZE[body.figure]
    mesh.color_attributes.active_color = mesh.color_attributes["Color"]
    mesh.materials.append(material)
    obj.parent = rig
    obj.modifiers.new("rig", "ARMATURE").object = rig
    return obj


# ---------------------------------------------------------------- posing

def spec(x, up, ahead):
    """A point or direction as the movements say it: to the figure's left, up, ahead."""
    return np.array((x, -ahead, up), float)


class Poser:
    """A pose in the making: the joints' frames, which a turn hands on to whatever hangs on them."""

    def __init__(self, body):
        self.body, self.at = body, body.at
        self.under = {i: [i] for i in range(len(body.names))}
        for i in reversed(range(len(body.names))):
            if body.parent[i] >= 0:
                self.under[body.parent[i]] += self.under[i]
        self.rest = body.B
        self.hands = {}
        for s, side in (("l", 1), ("r", -1)):
            f = unit(body.joint(f"middle_01_{s}") - body.joint(f"hand_{s}"))
            palm = rotation(Y, side * REST_ARM) @ -Z
            self.hands[s] = frame_of(f, palm)
        self.hips = body.joint("pelvis").copy()
        self.reset()

    def reset(self):
        self.M = self.rest.copy()

    def p(self, name):
        return self.M[self.at[name]][:3, 3].copy()

    def turn(self, name, R):
        i = self.at[name]
        T = np.eye(4)
        T[:3, :3] = R
        T[:3, 3] = self.M[i][:3, 3] - R @ self.M[i][:3, 3]
        for k in self.under[i]:
            self.M[k] = T @ self.M[k]

    def shift(self, by):
        for k in range(len(self.M)):
            self.M[k][:3, 3] += by

    def limb(self, a, b, c, target, pole):
        """Two bones so that the third joint comes to the target, bent towards the pole."""
        A, B, end = self.p(a), self.p(b), self.p(c)
        l1, l2 = np.linalg.norm(B - A), np.linalg.norm(end - B)
        way = target - A
        far = min(np.linalg.norm(way), (l1 + l2) * 0.998)
        way = unit(way)
        side = unit(pole - way * (pole @ way))
        cos = (l1 * l1 + far * far - l2 * l2) / (2 * l1 * far)
        cos = min(max(cos, -1), 1)
        knee = A + way * l1 * cos + side * l1 * math.sqrt(1 - cos * cos)
        self.turn(a, between(B - A, knee - A))
        self.turn(b, between(self.p(c) - self.p(b), A + way * far - self.p(b)))

    def hand(self, s, f, n):
        """Turns a hand, and the forearm half of the twist."""
        name = f"hand_{s}"
        want = frame_of(f, n) @ self.hands[s].T
        now = lambda: self.M[self.at[name]][:3, :3] @ self.rest[self.at[name]][:3, :3].T
        need = want @ now().T
        axis = unit(self.p(name) - self.p(f"lowerarm_{s}"))
        q = Matrix(need.tolist()).to_quaternion()
        twist = 2 * math.atan2(np.array((q.x, q.y, q.z)) @ axis, q.w)
        twist = (twist + math.pi) % math.tau - math.pi
        self.turn(f"lowerarm_{s}", rotation(axis, 0.6 * twist))
        self.turn(name, want @ now().T)

    def curl(self, s, much, thumb=None):
        """Bends the fingers towards the palm; 1 is a fist."""
        now = self.M[self.at[f"hand_{s}"]][:3, :3] @ self.rest[self.at[f"hand_{s}"]][:3, :3].T @ self.hands[s]
        axis = now[:, 2]
        for k, finger in enumerate(("index", "middle", "ring", "pinky")):
            for joint, most in ((1, 78), (2, 95), (3, 60)):
                self.turn(f"{finger}_0{joint}_{s}", rotation(axis, math.radians(most * min(1, much * (1 + 0.06 * k)))))
        thumb = much if thumb is None else thumb
        for joint, most in ((1, 18), (2, 30), (3, 40)):
            self.turn(f"thumb_0{joint}_{s}", rotation(now[:, 0] * (-1 if s == "l" else 1) * 0.6 + axis * 0.4, math.radians(most * thumb)))


def wave(t, turns=1, shift=0.0):
    return math.sin(math.tau * (t * turns + shift))


def pose_of(poser, want):
    """Sets a pose from what a movement asks. Lengths are metres, angles degrees."""
    body = poser.body
    poser.reset()
    get = want.get
    x, up, ahead = get("hips", (0, None, 0))
    stand = poser.hips[2] - SOLE
    height = stand * 1.0 - 0.012 if up is None else up
    poser.shift(spec(x, height, ahead) - np.array((0, poser.hips[1], poser.hips[2])))
    r = math.radians
    tilt, yaw, roll = get("tilt", (0, 0, 0))  # forward, to the left, to the left side
    poser.turn("pelvis", rotation(Z, r(yaw)) @ rotation(Y, r(roll)) @ rotation(X, r(tilt)))
    bend, twist, side = get("spine", (0, 0, 0))
    for bone, share in (("spine_01", 0.3), ("spine_02", 0.35), ("spine_03", 0.35)):
        poser.turn(bone, rotation(Z, r(twist * share)) @ rotation(Y, r(side * share)) @ rotation(X, r(bend * share)))
    nod, look, cock = get("head", (0, 0, 0))
    for bone, share in (("neck_01", 0.4), ("Head", 0.6)):
        poser.turn(bone, rotation(Z, r(look * share)) @ rotation(Y, r(cock * share)) @ rotation(X, r(nod * share)))
    for s, sign in (("l", 1), ("r", -1)):
        foot = get(f"foot_{s}") or {}
        fx, fup, fahead = foot.get("at", (0.095 * sign, 0, 0))
        rest = body.joint(f"foot_{s}")
        ankle = spec(fx, rest[2] - SOLE + fup, fahead - rest[1])
        ankle[1] = -fahead + rest[1]
        pole = spec(*foot.get("knee", (0.10 * sign, 0, 1)))
        poser.limb(f"thigh_{s}", f"calf_{s}", f"foot_{s}", ankle, pole)
        i = poser.at[f"foot_{s}"]
        flat = rotation(Z, r(foot.get("yaw", 7) * sign)) @ rotation(X, r(foot.get("pitch", 0)))
        if "free" not in foot:
            poser.turn(f"foot_{s}", flat @ poser.rest[i][:3, :3] @ poser.M[i][:3, :3].T)
        poser.turn(f"ball_{s}", rotation(X, r(foot.get("toes", 0))))
    for s, sign in (("l", 1), ("r", -1)):
        hand = get(f"hand_{s}")
        if not hand:
            hand = hanging(poser, s)
        poser.turn(f"clavicle_{s}", rotation(Y, r(-sign * hand.get("shrug", 0))))
        poser.limb(f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}", spec(*hand["at"]) if "at" in hand else hand["point"], spec(*hand.get("elbow", (0.45 * sign, -0.6, -0.7))))
        if "f" in hand:
            poser.hand(s, unit(spec(*hand["f"])), unit(spec(*hand["n"])))
        poser.curl(s, hand.get("curl", 0.25), hand.get("thumb"))
    hold = np.eye(4)
    given = get("hold")
    if given:
        hold[:3, 3] = spec(*given["at"])
        pitch, turn, lean = given.get("turn", (0, 0, 0))
        hold[:3, :3] = rotation(Z, r(turn)) @ rotation(X, r(pitch)) @ rotation(Y, r(lean)) @ HOLD
    else:
        i = poser.at["hand_r"]
        now = poser.M[i][:3, :3] @ poser.rest[i][:3, :3].T @ poser.hands["r"]
        hold[:3, 3] = poser.p("hand_r") + now[:, 0] * 0.085 + now[:, 1] * 0.045
        hold[:3, :3] = HOLD
    return poser.M.copy(), hold


# The frame of what is held: its own axes are glTF's, X to the left, Y up, Z ahead.
HOLD = np.column_stack((X, Z, -Y))


def hanging(poser, s, swing=0.0, out=0.05, bend=0.94):
    """An arm at the side."""
    sign = 1 if s == "l" else -1
    shoulder = poser.p(f"upperarm_{s}")
    long = np.linalg.norm(poser.rest[poser.at[f"lowerarm_{s}"]][:3, 3] - poser.rest[poser.at[f"upperarm_{s}"]][:3, 3]) + np.linalg.norm(poser.rest[poser.at[f"hand_{s}"]][:3, 3] - poser.rest[poser.at[f"lowerarm_{s}"]][:3, 3])
    down = rotation(X, math.radians(-swing)) @ unit(spec(sign * (0.10 + out), -1, 0.05))
    return {"point": shoulder + down * long * bend, "elbow": (0.25 * sign, 0, -1), "f": (0.02 * sign, -1, 0.12 + swing / 90), "n": (-sign, -0.05, 0.10), "curl": 0.28}


# ---------------------------------------------------------------- the movements: name -> (seconds, what they ask at a share t of it)

def standing(t, more=None):
    sway = wave(t)
    return {"hips": (0.012 * sway, None, 0), "tilt": (0, 0, 0.8 * sway), "spine": (1.0 + 0.8 * wave(t, 2), 0, -0.8 * sway), "head": (1.5 * wave(t, 1, 0.2), 5 * wave(t, 1, 0.1), 0), **(more or {})}


def stand(t, poser):
    return standing(t)


STRIDE = 1.35  # metres in a cycle of the walk, which the game's pace of 1.5 m/s takes 0.9 s


def walk(t, poser, carry=False):
    out = {"hips": (0.012 * wave(t, 1, 0.0), poser.hips[2] - SOLE - 0.034 + 0.016 * math.cos(2 * math.tau * (t - 0.05)), 0), "tilt": (3, 6 * math.cos(math.tau * t), 2 * wave(t)), "spine": (2, -10 * math.cos(math.tau * t), -2 * wave(t)), "head": (-3, 4 * math.cos(math.tau * t), 0)}
    for s, sign, shift in (("l", 1, 0.0), ("r", -1, 0.5)):
        u = (t + shift) % 1.0
        stance = 0.60
        half = STRIDE * stance / 2
        if u < stance:  # on the ground, going back as fast as the body goes ahead
            z = half - STRIDE * u
            strike, push = max(0, 1 - u / 0.10), max(0, (u - 0.36) / (stance - 0.36))
            foot = {"at": (0.075 * sign, 0.055 * push ** 1.6, z + 0.02 * push), "pitch": -20 * strike + 34 * push ** 1.4, "toes": -30 * push ** 1.4}
        else:
            v = (u - stance) / (1 - stance)
            e = v * v * (3 - 2 * v)
            foot = {"at": (0.075 * sign, 0.055 * (1 - v) ** 1.5 + 0.075 * math.sin(math.pi * min(1, v * 1.05)) * (1 - 0.4 * v), 0.02 * (1 - e) - half + 2 * half * e), "pitch": 34 * (1 - v) ** 1.2 - 20 * v ** 2, "toes": -30 * (1 - v) ** 2}
        out[f"foot_{s}"] = {**foot, "yaw": 5, "knee": (0.03 * sign, 0, 1)}
    if carry:
        out.update(carrying(t, 2))
        out["spine"] = (-1, -5 * math.cos(math.tau * t), -1 * wave(t))
    else:
        out["arms"] = 24 * math.cos(math.tau * t)
    return out


def carrying(t, bobs):
    lift = 0.006 * wave(t, bobs)
    return {"hand_l": {"at": (0.135, 1.03 + lift, 0.30), "f": (-0.55, 0.05, 1), "n": (-0.6, 0.75, -0.3), "curl": 0.35},
            "hand_r": {"at": (-0.135, 1.03 + lift, 0.30), "f": (0.55, 0.05, 1), "n": (0.6, 0.75, -0.3), "curl": 0.35}, "hold": {"at": (0, 1.055 + lift, 0.40)}}


def carry(t, poser):
    return standing(t, carrying(t, 1))


def smooth(t, *keys):
    """A value that eases between keys (time, value)."""
    for (a, x), (b, y) in zip(keys, keys[1:]):
        if t <= b:
            u = min(max((t - a) / (b - a), 0), 1)
            u = u * u * (3 - 2 * u)
            return x + (y - x) * u
    return keys[-1][1]


def reach(t, poser):
    out = smooth(t, (0, 0), (0.35, 1), (0.62, 1), (1, 0))
    return {"hips": (0, None, 0.03 * out), "spine": (4 + 10 * out, 6 * out, 0), "head": (6 - 4 * out, -4 * out, 0),
            "hand_r": {"at": (-0.17 + 0.05 * out, 1.0 + 0.14 * out, 0.26 + 0.24 * out), "f": (0.1, 0.05, 1), "n": (0.55, -0.8, 0.1), "curl": 0.20 + 0.35 * smooth(t, (0.35, 0), (0.5, 1), (1, 0.6))},
            "hand_l": {"at": (0.17, 1.0 - 0.02 * out, 0.27 + 0.03 * out), "f": (-0.2, 0.0, 1), "n": (-0.5, -0.85, 0), "curl": 0.3}, "hold": {"at": (0, 0.955, 0.40)}}


def chop(t, poser):
    cut_ = abs(wave(t, 3))
    slide = 0.05 * wave(t, 1)
    return {"hips": (0.01, None, 0.0), "spine": (11, -3, 0), "head": (20, -4, 0),
            "hand_r": {"at": (-0.11 + 0.02 * slide, 1.015 + 0.055 * cut_, 0.385), "f": (0.35, -0.30, 1), "n": (0.95, -0.25, 0), "curl": 0.8, "elbow": (-0.7, -0.5, -0.5)},
            "hand_l": {"at": (0.14 + slide * 0.4, 1.0, 0.385), "f": (-0.65, -0.35, 1), "n": (-0.2, -1, 0), "curl": 0.45, "elbow": (0.7, -0.5, -0.5)}, "hold": {"at": (0.0, 0.934, 0.54)}}


def stir(t, poser):
    a = math.tau * t * 2
    return {"hips": (-0.015 * wave(t), None, 0.0), "tilt": (0, 0, -1), "spine": (8 + wave(t, 1), 3, 0), "head": (19, 9 + 3 * wave(t), 0),
            "hand_r": {"at": (-0.105 + 0.016 * math.cos(a), 1.145 + 0.004 * math.sin(a), 0.275 + 0.016 * math.sin(a)), "f": (0.75, -0.30, 0.75), "n": (0.35, -0.9, -0.1), "curl": 0.75, "elbow": (-0.7, -0.4, -0.5)},
            "hand_l": {"at": (0.27, 1.0, 0.24), "f": (-0.25, -0.35, 1), "n": (-0.1, -1, -0.2), "curl": 0.25}, "hold": {"at": (0.115, 0.919, 0.415), "turn": (0, 180, 0)}}


def rinse(t, poser):
    a = wave(t, 2)
    return {"spine": (14, 2 * a, 0), "head": (20, 0, 0),
            "hand_r": {"at": (-0.085, 1.005 + 0.012 * a, 0.36 + 0.032 * a), "f": (0.45, -0.45, 1), "n": (0.9, 0.1, -0.35), "curl": 0.35},
            "hand_l": {"at": (0.085, 1.005 - 0.012 * a, 0.36 - 0.032 * a), "f": (-0.45, -0.45, 1), "n": (-0.9, 0.1, -0.35), "curl": 0.35}}


def shower(t, poser):
    a, b = wave(t, 5), wave(t, 5, 0.25)
    head = poser.body.joint("Head")[2]
    return {"spine": (-3, 3 * wave(t), 0), "head": (-10 + 3 * wave(t, 2), 4 * wave(t), 0),
            "hand_r": {"at": (-0.135 + 0.012 * a, head + 0.13 + 0.015 * b, 0.0 + 0.02 * a), "f": (0.55, 0.9, -0.15), "n": (1, -0.45, 0.1), "curl": 0.35, "elbow": (-1, 0.1, 0.35), "shrug": 12},
            "hand_l": {"at": (0.135 + 0.012 * b, head + 0.13 + 0.015 * a, 0.0 - 0.02 * a), "f": (-0.55, 0.9, -0.15), "n": (-1, -0.45, 0.1), "curl": 0.35, "elbow": (1, 0.1, 0.35), "shrug": 12}}


def sit_hips():
    """Where the hips' joints are of somebody on a seat."""
    return R["seat"] + 0.105


def dangling(t, kick):
    """The feet of a child on a grown-up's chair: they hang and swing a little. ``kick`` is how far ahead (rad), so that
    they are before the front of a deep sofa."""
    feet = {}
    for s, k, shift in (("l", 1, 0.0), ("r", -1, 0.4)):
        a = kick + 0.13 * wave(t, 2, shift) * (0.6 + 0.4 * wave(t, 1))
        thigh, calf, ankle = R["leg"]
        up, ahead = sit_hips() - 0.015 - calf * 0.985 * math.cos(a), R["ahead"] + thigh * 0.985 + calf * 0.985 * math.sin(a)
        feet[f"foot_{s}"] = {"at": (0.085 * k, up - ankle[0], ahead - ankle[1]), "yaw": 6, "pitch": 16 - math.degrees(a), "knee": (0.05 * k, 0.5, 1)}
    return feet


def sitting(t, more=None, lean=-9, kick=0.60):
    feet = dangling(t, kick) if R["child"] else {f"foot_{s}": {"at": (0.105 * k, 0, 0.44 + 0.03 * k), "yaw": 8, "knee": (0.12 * k, 0.4, 1)} for s, k in (("l", 1), ("r", -1))}
    return {"hips": (0, sit_hips(), R["ahead"]), "tilt": (lean, 0, 0), "spine": (7 + 0.8 * wave(t, 2), 0, 0), "head": (2 + 1.5 * wave(t), 5 * wave(t, 1, 0.3), 0), **feet, **(more or {})}


def on_lap(sign, x=0.125, ahead=0.24):
    return {"at": (x * sign, R["seat"] + 0.205, ahead + (R["ahead"] + 0.055)), "f": (-0.25 * sign, -0.12, 1), "n": (-0.1 * sign, -1, -0.1), "curl": 0.22}


def sit(t, poser):
    return sitting(t, {"hand_l": on_lap(1), "hand_r": on_lap(-1)})


def bites(t, times):
    """0 at the plate, 1 at the mouth."""
    u = (t * times) % 1.0
    return smooth(u, (0, 0), (0.22, 0), (0.48, 1), (0.64, 1), (0.9, 0), (1, 0))


def mouth_of(poser):
    """Where the hips' joint has the mouth of somebody who sits upright: above it and ahead."""
    head, h = poser.body.joint("Head") - poser.hips, FACE[poser.body.figure]
    return head[2] + 0.045 * h, 0.10 * h


def sit_eat(t, poser, snack=False):
    b = bites(t, 2)
    high, ahead = mouth_of(poser)
    high += sit_hips()
    ahead += R["ahead"] + 0.055
    k = R["k"]
    plate = (-0.035 * k, 0.80 * k, 0.33 * k)
    to = (-0.075, high - 0.085, ahead + 0.085)
    at = tuple(p + (q - p) * b for p, q in zip(plate, to))
    out = sitting(t, {"head": (12 - 4 * b, 0, 0), "spine": (12, 0, 0)}, -4, 0.60 if snack else 0.05)
    out["hand_r"] = {"at": (at[0] - 0.045, at[1], at[2] - 0.03), "f": (0.55, -0.25 + 0.65 * b, 1 - 0.8 * b), "n": (0.45, -0.75 + 0.6 * b, -0.35 - 0.6 * b), "curl": 0.62, "elbow": (-0.6, -0.6, -0.2)}
    out["hand_l"] = {"at": (0.17, 0.79 * k, 0.27 * k), "f": (-0.55, -0.1, 1), "n": (-0.1, -1, 0), "curl": 0.25, "elbow": (0.6, -0.5, -0.4)}
    if not snack:
        out["hold"] = {"at": (0.0, 0.752 * k, 0.40 * k)}
    return out


def sit_snack(t, poser):
    return sit_eat(t, poser, True)


def sit_read(t, poser):
    # Now and then a page is turned.
    page = smooth(t, (0, 0), (0.62, 0), (0.72, 1), (0.80, 1), (0.90, 0), (1, 0))
    out = sitting(t, {"head": (24, 3 * wave(t, 3), 0), "spine": (11, 0, 0)}, -8)
    y, z = R["seat"] + 0.315, 0.27 + (R["ahead"] + 0.055)
    out["hand_l"] = {"at": (0.115, y - 0.02, z - 0.055), "f": (-0.15, 0.45, 1), "n": (-0.75, 0.75, -0.35), "curl": 0.35, "elbow": (0.6, -0.7, -0.3)}
    out["hand_r"] = {"at": (-0.115 + 0.13 * page, y - 0.02 + 0.085 * page, z - 0.055), "f": (0.15, 0.45, 1), "n": (0.75, 0.75 - 1.4 * page, -0.35), "curl": 0.35, "elbow": (-0.6, -0.7, -0.3)}
    out["hold"] = {"at": (0, y + 0.012, z + 0.05), "turn": (-42, 180, 0)}
    return out


def stand_read(t, poser):
    out = standing(t, {"head": (22, 3 * wave(t, 2), 0), "spine": (4, 0, 0)})
    out["hand_l"] = {"at": (0.115, 1.12, 0.245), "f": (-0.15, 0.45, 1), "n": (-0.75, 0.75, -0.35), "curl": 0.35}
    out["hand_r"] = {"at": (-0.115, 1.12, 0.245), "f": (0.15, 0.45, 1), "n": (0.75, 0.75, -0.35), "curl": 0.35}
    out["hold"] = {"at": (0, 1.15, 0.35), "turn": (-42, 180, 0)}
    return out


def stand_eat(t, poser, snack=False):
    b = bites(t, 2)
    high, ahead = mouth_of(poser)
    high += poser.hips[2] - SOLE
    plate, to = (-0.03, 1.15, 0.30), (-0.075, high - 0.085, ahead + 0.085)
    at = tuple(p + (q - p) * b for p, q in zip(plate, to))
    out = standing(t, {"head": (12 - 8 * b, 0, 0)})
    out["hand_r"] = {"at": (at[0] - 0.045, at[1], at[2] - 0.03), "f": (0.55, -0.25 + 0.65 * b, 1 - 0.8 * b), "n": (0.45, -0.75 + 0.6 * b, -0.35 - 0.6 * b), "curl": 0.62, "elbow": (-0.6, -0.6, -0.2)}
    if not snack:
        out["hand_l"] = {"at": (0.115, 1.06, 0.235), "f": (-0.6, 0.1, 1), "n": (-0.1, 1, -0.1), "curl": 0.15}
        out["hold"] = {"at": (0.015, 1.092, 0.32)}
    return out


def stand_snack(t, poser):
    return stand_eat(t, poser, True)


def listen(t, poser):
    a = wave(t, 2)
    out = standing(t, {"hips": (0.022 * a, None, 0), "tilt": (0, 0, 2.5 * a), "spine": (1, 4 * wave(t), -3 * a), "head": (4 * abs(wave(t, 2)), 7 * wave(t), 3 * a)})
    out["hand_l"] = {"at": (0.20, 1.02 + 0.02 * a, 0.13), "f": (-0.7, 0.05, 0.7), "n": (-0.5, -0.4, -0.6), "curl": 0.35, "elbow": (0.8, -0.3, -0.6)}
    return out


def sleep(t, poser):
    breath = 1.2 * wave(t)
    out = {"hips": (0.0, 0.115, 0.02), "tilt": (-90, 0, 0), "spine": (1 + breath, 0, 0), "head": (13, 16, 0)}
    for s, k in (("l", 1), ("r", -1)):
        out[f"foot_{s}"] = {"at": (0.105 * k, 0.03 - poser.body.joint("foot_l")[2] + SOLE + 0.075, 0.86 if s == "l" else 0.82), "free": True, "knee": (0.35 * k, 1, 0)}
    out["hand_l"] = {"at": (0.03, 0.235 + 0.004 * breath, -0.13), "f": (-1, 0.05, 0.25), "n": (0.1, -1, 0), "curl": 0.22, "elbow": (1, -0.1, 0.3)}
    out["hand_r"] = {"at": (-0.27, 0.05, 0.08), "f": (-0.1, 0, 1), "n": (0.4, -1, 0), "curl": 0.35, "elbow": (-1, 0.1, 0)}
    return out


def paint(t, poser):
    a, b = wave(t, 3), wave(t, 1, 0.1)
    x, y = -0.07 + 0.09 * b, 1.13 + 0.07 * wave(t, 1, 0.35) + 0.025 * a
    out = standing(t, {"spine": (3, 5 + 4 * b, 0), "head": (7, -3 + 5 * b, 5 * wave(t, 1, 0.4))})
    out["hand_r"] = {"at": (x - 0.07, y - 0.025, 0.275), "f": (0.45, 0.20, 1), "n": (0.75, -0.6, -0.1), "curl": 0.72, "elbow": (-0.7, -0.7, -0.2)}
    out["hold"] = {"at": (x, y, 0.375), "turn": (6 * a, 0, 0)}
    out["hand_l"] = {"at": (0.17, 1.0, 0.18), "f": (-0.6, 0.1, 0.9), "n": (-0.3, 0.9, 0.1), "curl": 0.3}
    return out


def water(t, poser):
    a = wave(t)
    tip = 30 + 4 * wave(t, 2)
    x = -0.06 + 0.05 * a
    return {"hips": (0, None, 0), "spine": (14, 4 * a, 0), "head": (16, 5 * a, 0),
            "hand_r": {"at": (x - 0.045, 0.985, 0.245), "f": (0.55, -0.45, 0.8), "n": (0.2, -0.95, -0.2), "curl": 0.85, "elbow": (-0.7, -0.2, -0.6)},
            "hold": {"at": (x, 0.94, 0.30), "turn": (tip, 0, 0)}}


def talk(t, poser):
    a, b = wave(t, 2), wave(t, 3, 0.2)
    ease = smooth(t, (0, 0.4), (0.2, 1), (0.55, 1), (0.8, 0.3), (1, 0.4))
    out = standing(t, {"spine": (2, 4 * wave(t), 0), "head": (3 * b, 5 * wave(t, 1, 0.2), 4 * a)})
    out["hand_r"] = {"at": (-0.20 - 0.03 * a * ease, 1.02 + 0.10 * ease + 0.03 * b, 0.25 + 0.05 * ease), "f": (0.15 - 0.3 * ease, 0.25, 1), "n": (0.75, 0.35 * ease - 0.2, 0.1), "curl": 0.25}
    out["hand_l"] = {"at": (0.19 + 0.02 * b, 1.0 + 0.05 * ease * (1 + a), 0.22), "f": (-0.25, 0.15, 1), "n": (-0.8, 0.2, 0), "curl": 0.3}
    return out


def laugh(t, poser):
    a = wave(t, 6)
    big = smooth(t, (0, 0.6), (0.3, 1), (0.7, 1), (1, 0.6))
    out = standing(t, {"spine": (-7 * big + 2.0 * a, 0, 0), "head": (-14 * big + 3 * a, 6 * wave(t), 0)})
    out["hand_r"] = {"at": (-0.10, 1.08 + 0.008 * a, 0.17), "f": (1, 0.05, 0.25), "n": (0.15, 0, -1), "curl": 0.25, "elbow": (-0.9, -0.3, 0)}
    out["hand_l"] = {"at": (0.26, 1.06 + 0.02 * a, 0.18), "f": (0.2, 0.3, 1), "n": (-0.6, 0.6, 0.1), "curl": 0.25, "elbow": (0.7, -0.6, -0.4)}
    return out


def quarrel(t, poser):
    a = wave(t, 4)
    out = standing(t, {"spine": (8, 6 * wave(t), 0), "head": (-4 + 3 * a, 0, 5 * wave(t, 2))})
    out["hand_r"] = {"at": (-0.14, 1.16 + 0.045 * a, 0.36), "f": (0.05, 0.1 + 0.2 * a, 1), "n": (0.6, -0.8, 0), "curl": 0.5, "elbow": (-0.6, -0.7, -0.3)}
    hip = poser.hips[2]
    out["hand_l"] = {"at": (0.215, hip + 0.085, -0.015), "f": (-0.65, -0.45, 0.6), "n": (-0.75, 0.1, -0.35), "curl": 0.3, "elbow": (1, 0.1, -0.45)}
    return out


def sit_keys(t, poser):
    """Both hands on keys 0.74 m high: a piano's or a typewriter's."""
    a, b, drift, k = abs(wave(t, 5)), abs(wave(t, 5, 0.25)), wave(t), R["k"]
    out = sitting(t, {"head": (17, 6 * drift, 0), "spine": (9, 3 * drift, 1.5 * drift)}, -3, 0.05)
    out["hand_r"] = {"at": (-0.15 - 0.05 * drift, 0.80 * k + 0.016 * a, 0.20 * k), "f": (0.10, -0.14, 1), "n": (0.05, -1, -0.1), "curl": 0.34, "elbow": (-0.7, -0.6, -0.4)}
    out["hand_l"] = {"at": (0.15 - 0.04 * drift, 0.80 * k + 0.016 * b, 0.20 * k), "f": (-0.10, -0.14, 1), "n": (-0.05, -1, -0.1), "curl": 0.34, "elbow": (0.7, -0.6, -0.4)}
    return out


def strum(t, poser):
    a, fret = wave(t, 4), smooth(t, (0, 0), (0.45, 0), (0.55, 1), (0.92, 1), (1, 0))
    out = sitting(t, {"head": (14, 12 + 3 * wave(t, 2), 3 * wave(t)), "spine": (9, 0, 2 * wave(t, 2))}, -4)
    y, z = R["seat"] - SEAT, R["ahead"] + 0.055
    out["hold"] = {"at": (-0.035, 0.735 + y, 0.185 + z)}
    out["hand_r"] = {"at": (-0.175, 0.815 + y + 0.020 * a, 0.275 + z), "f": (0.85, -0.35 - 0.25 * a, 0.0), "n": (0.05, -0.15, -1), "curl": 0.40, "elbow": (-0.9, 0.0, 0.1)}
    out["hand_l"] = {"at": (0.385 - 0.075 * fret, 0.835 + y - 0.022 * fret, 0.155 + z), "f": (-0.35, 0.65, 0.65), "n": (-0.55, 0.45, -0.70), "curl": 0.62, "elbow": (0.75, -0.65, 0.0)}
    return out


def sit_game(t, poser):
    # Mostly one thinks; then a piece is moved.
    out_ = smooth(t, (0, 0), (0.52, 0), (0.64, 1), (0.76, 1), (0.90, 0), (1, 0))
    k = R["k"]
    out = sitting(t, {"head": (20 - 2 * out_, 3 * wave(t), 0), "spine": (13 + 7 * out_, 5 * out_, 0)}, -2, 0.05)
    out["hand_l"] = on_lap(1)
    out["hand_r"] = {"at": (-0.17 + 0.10 * out_, 0.80 * k + 0.06 * math.sin(math.pi * out_), (0.24 + 0.17 * out_) * k), "f": (0.30, -0.10 - 0.2 * out_, 1), "n": (0.15, -1, 0), "curl": 0.25 + 0.35 * out_, "elbow": (-0.7, -0.5, -0.4)}
    return out


def saw(t, poser):
    a = wave(t, 2)
    x, y, z = -0.10, 1.005, 0.27 + 0.10 * a
    return {"hips": (0, None, 0.01 * a), "spine": (17 + 2.5 * a, 5 + 3 * a, 0), "head": (20, -4, 0),
            "hand_r": {"at": (x - 0.02, y + 0.01, z - 0.045), "f": (0.10, -0.25, 1), "n": (0.95, 0.05, 0), "curl": 0.85, "elbow": (-0.6, -0.1, -0.9)},
            "hand_l": {"at": (0.17, 0.985, 0.35), "f": (-0.35, -0.30, 1), "n": (-0.1, -1, -0.1), "curl": 0.25, "elbow": (0.7, -0.5, -0.4)},
            "hold": {"at": (x, y, z + 0.03), "turn": (13, 0, 0)}}


def dig(t, poser):
    lift = smooth(t, (0, 0), (0.30, 1), (0.48, 0), (0.60, 0), (1, 0))
    pull = smooth(t, (0, 0), (0.48, 0), (0.95, 1), (1, 0))
    y, z = 1.02 + 0.13 * lift, 0.28 + 0.05 * lift - 0.09 * pull
    tip = -11 * lift
    r = math.radians(tip)
    # The left hand is farther down the same shaft.
    down, ahead = 0.24, 0.165
    left = (0.03, y - (down * math.cos(r) + ahead * math.sin(r)), z + ahead * math.cos(r) - down * math.sin(r))
    return {"hips": (0, None, -0.03 * pull), "spine": (20 - 7 * lift + 4 * pull, 4, 0), "head": (17, 0, 0),
            "foot_l": {"at": (0.11, 0, 0.13), "yaw": 6}, "foot_r": {"at": (-0.12, 0, -0.11), "yaw": 14},
            "hand_r": {"at": (-0.055, y + 0.015, z - 0.055), "f": (0.55, -0.45, 0.70), "n": (0.55, 0.25, -0.35), "curl": 0.85, "elbow": (-0.8, -0.3, -0.6)},
            "hand_l": {"at": (left[0] + 0.03, left[1] + 0.015, left[2] - 0.055), "f": (-0.55, -0.45, 0.70), "n": (-0.55, 0.25, -0.35), "curl": 0.85, "elbow": (0.8, -0.4, -0.4)},
            "hold": {"at": (0.0, y, z), "turn": (tip, 0, 0)}}


def dance(t, poser):
    a, b = wave(t), wave(t, 2)
    bob = abs(wave(t, 1))
    out = {"hips": (0.055 * a, poser.hips[2] - SOLE - 0.020 - 0.030 * (1 - bob), 0), "tilt": (2, 9 * a, 4 * a), "spine": (3, -14 * a, -7 * a), "head": (4 * b, 8 * a, 5 * a)}
    for s, k in (("l", 1), ("r", -1)):
        up = max(0.0, -a * k)
        out[f"foot_{s}"] = {"at": (0.115 * k, 0.055 * up, 0.03 * up), "pitch": 16 * up, "toes": -14 * up, "yaw": 13, "knee": (0.2 * k, 0, 1)}
        out[f"hand_{s}"] = {"at": (0.27 * k + 0.05 * a, 1.13 + 0.09 * a * k, 0.21 + 0.05 * b * k), "f": (-0.15 * k, 0.45, 0.9), "n": (-0.9 * k, 0.1, 0.1), "curl": 0.40, "elbow": (0.8 * k, -0.5, -0.4)}
    return out


def stretch(t, poser):
    # Up to the ceiling, then down to the toes.
    down = smooth(t, (0, 0), (0.18, 0), (0.42, 1), (0.66, 1), (0.90, 0), (1, 0))
    high = poser.body.joint("Head")[2] + 0.36
    out = {"hips": (0, None, -0.11 * down), "tilt": (44 * down, 0, 0), "spine": (-4 + 58 * down, 0, 0), "head": (-9 + 26 * down, 0, 0)}
    for s, k in (("l", 1), ("r", -1)):
        out[f"hand_{s}"] = {"at": (0.13 * k, high * (1 - down) + 0.34 * down, 0.04 + 0.33 * down + 0.22 * math.sin(math.pi * down)), "f": (0, 1 - 2 * down, 0.15 + 0.3 * down), "n": (-0.9 * k, 0, 0.4 - 0.9 * down), "curl": 0.12, "elbow": (0.8 * k, 0.1, 0.45)}
    return out


def bathe(t, poser):
    """Leaning back in a tub: all but the head lies low enough for foam to cover it."""
    breath = wave(t)
    out = {"hips": (0.0, 0.125, -0.20), "tilt": (-56, 0, 0), "spine": (16 + breath, 0, 0), "head": (24 + breath, 10 * wave(t, 1, 0.3), 0)}
    for s, k in (("l", 1), ("r", -1)):
        out[f"foot_{s}"] = {"at": (0.085 * k, 0.03 - poser.body.joint("foot_l")[2] + SOLE + 0.055, 0.63), "free": True, "knee": (0.5 * k, 0.6, 0)}
        out[f"hand_{s}"] = {"at": (0.20 * k, 0.17 + 0.01 * breath, 0.06), "f": (-0.2 * k, -0.1, 1), "n": (-0.2 * k, -1, 0), "curl": 0.25, "elbow": (1.0 * k, -0.4, -0.2)}
    return out


MOVEMENTS = {
    "bathe": (6.0, bathe), "sit-keys": (4.0, sit_keys), "strum": (4.0, strum), "sit-game": (8.0, sit_game), "saw": (2.0, saw), "dig": (2.5, dig), "dance": (1.6, dance), "stretch": (8.0, stretch),
    "stand": (4.0, stand), "walk": (0.9, walk), "walk-carry": (0.9, lambda t, p: walk(t, p, True)), "carry": (4.0, carry), "reach": (2.5, reach), "chop": (2.0, chop), "stir": (3.0, stir), "rinse": (2.0, rinse),
    "shower": (3.0, shower), "sit": (5.0, sit), "sit-eat": (6.0, sit_eat), "sit-snack": (6.0, sit_snack), "sit-read": (7.0, sit_read), "stand-eat": (6.0, stand_eat), "stand-snack": (6.0, stand_snack), "stand-read": (4.0, stand_read),
    "listen": (3.0, listen), "sleep": (5.0, sleep), "paint": (5.0, paint), "water": (4.0, water), "talk": (4.0, talk), "laugh": (3.0, laugh), "quarrel": (3.0, quarrel),
}

# What is done standing at furniture made for grown-ups, and what is done lying in it: how much nearer (m) a child goes.
AT = {"reach": 0.10, "chop": 0.12, "stir": 0.12, "rinse": 0.12, "paint": 0.06, "saw": 0.10, "dig": 0.0}
IN = {"sleep": -0.20, "bathe": -0.10}


def childlike(name, want):
    """What a movement asks, for a child: things stay where they are, and it goes to them."""
    k = R["k"]
    limbs = [want[part] for part in ("hand_l", "hand_r", "foot_l", "foot_r", "hold") if isinstance(want.get(part), dict) and "at" in want[part]]
    if name in AT:
        x, up, ahead = want.get("hips", (0, None, 0))
        near = AT[name] * k
        want["hips"] = (x, up, ahead + near)
        for s, sign in (("l", 1), ("r", -1)):
            foot = want.setdefault(f"foot_{s}", {"at": (0.095 * sign, 0, 0)})
            foot["at"] = (foot["at"][0], foot["at"][1], foot["at"][2] + near)
        for part in ("hand_l", "hand_r", "hold"):
            if part in want:
                want[part]["at"] = tuple(v * k for v in want[part]["at"])
    elif name in IN:
        by = IN[name] * k
        want["hips"] = (*want["hips"][:2], want["hips"][2] + by)
        for limb in limbs:
            limb["at"] = (*limb["at"][:2], limb["at"][2] + by)
    return want


def rig_of(body, name):
    """The skeleton in Blender, with the ``hold`` joint in the right hand."""
    data = bpy.data.armatures.new(name)
    rig = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    for i, bone in enumerate(body.names):
        made = data.edit_bones.new(bone)
        made.head, made.tail = (0, 0, 0), (0, max(body.length[i], 0.01), 0)
        made.matrix = Matrix(sized(body.B[i], body).tolist())
        if body.parent[i] >= 0:
            made.parent = data.edit_bones[body.names[body.parent[i]]]
    made = data.edit_bones.new("hold")
    made.head, made.tail = (0, 0, 0), (0, 0.05, 0)
    rest = np.eye(4)
    rest[:3, :3] = HOLD
    rest[:3, 3] = body.joint("hand_r") + unit(body.joint("middle_01_r") - body.joint("hand_r")) * 0.085
    made.matrix = Matrix(sized(rest, body).tolist())
    made.parent = data.edit_bones["hand_r"]
    bpy.ops.object.mode_set(mode="OBJECT")
    return rig


def sized(frame, body):
    """A joint's frame where it is once the figure has its size."""
    out = np.array(frame, float)
    out[:3, 3] *= SIZE[body.figure]
    return out


def animate(rig, body, clips):
    """One action a movement, keyed on every frame. Returns the lowest and highest of each, for the record."""
    poser = Poser(body)
    k = 1 / SIZE[body.figure]
    child = body.figure == "child"
    R.update(k=k, seat=SEAT * k, child=child, ahead=0.02 * k if child else -0.055)
    joint, foot = body.joint, body.joint("foot_l")
    R["leg"] = (np.linalg.norm(joint("calf_l") - joint("thigh_l")), np.linalg.norm(foot - joint("calf_l")), (foot[2] - SOLE, -foot[1]))
    rests = {b.name: b.matrix_local.copy() for b in rig.data.bones}
    parents = {b.name: b.parent.name if b.parent else None for b in rig.data.bones}
    order = [*body.names, "hold"]
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
    rig.animation_data_create()
    scene = bpy.context.scene
    scene.render.fps, scene.render.fps_base = FPS, 1.0
    made = []
    for name in clips:
        seconds, ask = MOVEMENTS[name]
        if child and name.startswith("walk"):  # shorter steps, and more of them
            seconds = round(seconds * SIZE[body.figure], 2)
        frames = max(4, round(seconds * FPS))
        action = bpy.data.actions.new(name)
        rig.animation_data.action = action
        last = {}
        for k in range(frames + 1):
            t = (k % frames) / frames
            want = ask(t, poser)
            if child:
                want = childlike(name, want)
            swing = want.pop("arms", None)
            if swing is not None:
                for s, sign in (("l", -1), ("r", 1)):
                    want[f"hand_{s}"] = Swing(sign * swing)
            M, hold = pose_with(poser, want)
            world = {n: Matrix(sized(M[i], body).tolist()) for i, n in enumerate(body.names)}
            world["hold"] = Matrix(sized(hold, body).tolist())
            for n in order:
                p = parents[n]
                rel = rests[p].inverted() @ rests[n] if p else rests[n]
                basis = rel.inverted() @ ((world[p].inverted() @ world[n]) if p else world[n])
                bone = rig.pose.bones[n]
                q = basis.to_quaternion()
                if n in last and last[n].dot(q) < 0:
                    q.negate()
                last[n] = q
                bone.rotation_quaternion = q
                bone.keyframe_insert("rotation_quaternion", frame=k * seconds * FPS / frames)
                if n in ("root", "pelvis", "hold"):
                    bone.location = basis.to_translation()
                    bone.keyframe_insert("location", frame=k * seconds * FPS / frames)
        track = rig.animation_data.nla_tracks.new()
        track.name = name
        strip = track.strips.new(name, 0, action)
        strip.name = name
        rig.animation_data.action = None
        made.append({"name": name, "seconds": seconds})
    for bone in rig.pose.bones:
        bone.rotation_quaternion, bone.location = Quaternion(), (0, 0, 0)
    return made


class Swing(dict):
    """An arm that hangs and swings by some degrees; where it hangs is only known once the body stands."""

    def __init__(self, degrees):
        super().__init__()
        self.degrees = degrees

    def __bool__(self):
        return True


def pose_with(poser, want):
    late = {k: v for k, v in want.items() if isinstance(v, Swing)}
    if late:
        # Pose the trunk first, then hang the arms on it.
        pose_of(poser, {k: v for k, v in want.items() if k not in late})
        for k, v in late.items():
            want[k] = hanging(poser, k[-1], v.degrees, 0.03, 0.95 if v.degrees < 4 else 0.91)
    return pose_of(poser, want)


# ---------------------------------------------------------------- the recipe

# The share of its triangles each piece keeps.
SHARES = {"skin": 0.62, "face": 0.6, "hair.short": 0.45, "hair.bun": 0.5, "hair.curls": 0.75, "top.tee": 0.42, "top.shirt": 0.42, "top.jumper": 0.36, "legs.jeans": 0.42, "legs.chinos": 0.42, "feet.shoes": 1, "top.tee.skin": 0.6,
          "hair.bob": 0.45, "top.raglan": 0.42, "top.raglan.skin": 0.6, "legs.shorts": 0.42, "legs.shorts.skin": 0.6}


def validate(arguments, inputs):
    if set(arguments) != {"schemaVersion", "figure"} or arguments["schemaVersion"] != 1 or arguments["figure"] not in PROPORTIONS:
        raise ValueError("household-people arguments must be {schemaVersion: 1, figure: 'woman' | 'man' | 'child'}")
    if set(inputs) != {"common", "kit", "body", "bodyData"}:
        raise ValueError("household-people takes the inputs 'common' (kit_common.py), 'kit' (household_kit.py), 'body' and 'bodyData'")


def generate(output_path, arguments, inputs):
    validate(arguments, inputs)
    C.update(inputs.load_source("common"))
    K.update(inputs.load_source("kit"))
    K["C"].update(C)
    figure = arguments["figure"]
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    body = Body(figure, (inputs["body"], inputs["bodyData"]))
    body.reshape()
    rig = rig_of(body, f"person.{figure}")
    tailor = Tailor(body)
    materials = {}
    for name, rough in dict(MATERIALS.values()).items():
        material = materials[name] = bpy.data.materials.new(name)
        material.use_nodes, material.use_backface_culling = True, True
        node = material.node_tree.nodes["Principled BSDF"]
        node.inputs["Base Color"].default_value, node.inputs["Roughness"].default_value = (1, 1, 1, 1), rough
    whole = tree_of(body.meshes["skin"])
    objects = []
    for name, part in tailor.pieces().items():
        lights = None if name == "face" else tree_of(part) if name.startswith(("hair", "feet")) else whole
        objects.append(object_of(f"person.{figure}.{name}", part, body, rig, materials[MATERIALS["skin" if name.endswith("skin") else name.split(".")[0]][0]], lights, SHARES[name]))
    # A speck inside the chest, for the movements to belong to.
    chest = body.joint("spine_03")
    speck = {"V": np.array([chest, chest + X * 0.001, chest + Z * 0.001]), "F": np.array([(0, 1, 2)]), "W": np.tile(np.eye(len(body.names))[body.at["spine_03"]], (3, 1)), "C": np.ones((3, 3))}
    objects.append(object_of(f"person.{figure}.clips", speck, body, rig, materials["skin"], None, 1))
    clips = animate(rig, body, list(MOVEMENTS))
    bpy.ops.object.select_all(action="DESELECT")
    for obj in (rig, *objects):
        obj.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.export_scene.gltf(
        filepath=output_path, export_format="GLB", use_selection=True, export_yup=True, export_texcoords=False, export_normals=True, export_tangents=False,
        export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_skins=True, export_influence_nb=4, export_def_bones=False, export_morph=False,
        export_animations=True, export_animation_mode="NLA_TRACKS", export_force_sampling=True, export_optimize_animation_size=True, export_frame_step=1,
        export_cameras=False, export_lights=False, export_extras=False)
    pieces = []
    for obj in objects:
        obj.data.calc_loop_triangles()
        pieces.append({"name": obj.name, "triangles": len(obj.data.loop_triangles)})
    return {"recipe": RECIPE, "unit": "meter", "axes": "right-handed-y-up", "figure": figure, "pieces": pieces, "clips": clips, "joints": [*body.names, "hold"],
            "seat": SEAT, "stride": STRIDE * SIZE[figure], "triangleCount": sum(p["triangles"] for p in pieces)}
