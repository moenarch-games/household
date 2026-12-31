"""Household kit (kit/README.md): the walls, floors, openings, furniture, small things and garden of Household.

Every piece is modelled here from a few kinds of solid (rounded boxes, turned bodies, rods, cushions) in the look of a
painted wooden model house: soft edges, plain warm colours, no wear. Colours, their unevenness and the occlusion of a
piece against itself and the ground are per vertex (``COLOR_0``); two small tiling textures give grain and weave.

``arguments`` are the schema version and which ``part`` of the pieces to make. The output GLB has one node per piece, each about its own origin.

Frame: metres, glTF axes (+Y up), right-handed; a piece's front looks along +Z. ``assets/household-kit.shapes.json`` states what
the game's rules need of each piece of furniture (footprint, seats, slots, lamps); the pieces are modelled to it and
kit/build.ts holds them against each other.
"""
import math

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

RECIPE = "household-kit-v1"
C = {}

# ---------------------------------------------------------------- colours (sRGB, 0 to 255)

BIRCH, OAK, WALNUT = (217, 176, 124), (186, 134, 84), (124, 80, 52)
CREAM, WHITE, LINEN = (243, 232, 210), (246, 243, 236), (234, 222, 200)
CLAY, SAGE, MUSTARD, BLUE, PLUM = (196, 100, 68), (136, 158, 124), (218, 164, 66), (86, 118, 146), (124, 72, 88)
BLUSH, TEAL = (224, 170, 148), (62, 118, 116)
STEEL, BRASS, DARK, INK = (186, 188, 188), (206, 160, 86), (58, 52, 52), (30, 30, 36)
PURE = (255, 255, 255)
LEAF, LEAF_DARK, GRASS = (92, 134, 74), (52, 92, 58), (128, 160, 84)

# name -> roughness, metalness, glow, texture
MATERIALS = {
    "wood": (0.55, 0.0, 0.0, "grain"), "cloth": (0.95, 0.0, 0.0, "weave"), "paint": (0.62, 0.0, 0.0, None), "plaster": (0.92, 0.0, 0.0, None),
    "gloss": (0.16, 0.0, 0.0, None), "metal": (0.34, 0.9, 0.0, None), "screen": (0.12, 0.0, 0.0, None), "leaf": (0.7, 0.0, 0.0, None),
    "glow": (0.8, 0.0, 1.0, None), "picture": (0.85, 0.0, 0.0, None),
}
TILE = {"grain": 0.8, "weave": 0.16}


def linear(colour):
    return [C["srgb_to_linear"](c / 255) for c in colour]


# ---------------------------------------------------------------- solids

class Shape:
    """Collects a piece's solids. Coordinates are glTF's; nothing is Blender's until ``finish``."""

    def __init__(self, name, ground=True):
        self.name, self.ground = name, ground
        self.solids = []

    def add(self, bm, material, colour, uv=None, even=False):
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        self.solids.append((bm, material, colour, uv, even))
        return bm

    def box(self, lo, hi, material, colour, r=0.008, frame=None, segments=2, fine=0, **more):
        """A box with rounded edges between two corners."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1)
        size, middle = [abs(b - a) for a, b in zip(lo, hi)], [(a + b) / 2 for a, b in zip(lo, hi)]
        for v in bm.verts:
            v.co = Vector([c * s + m for c, s, m in zip(v.co, size, middle)])
        if fine:
            bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=fine, use_grid_fill=True)
        r = min(r, 0.48 * min(size))
        if r > 0:
            sharp = [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > 1]
            bmesh.ops.bevel(bm, geom=sharp, offset=r, segments=segments, profile=0.5, affect="EDGES", clamp_overlap=True)
        if frame is not None:
            bm.transform(frame)
        return self.add(bm, material, colour, **more)

    def lathe(self, profile, material, colour, at=(0, 0, 0), sides=20, frame=None, squash=1.0, **more):
        """A body turned about +Y: ``profile`` is [(radius, height)] from below, then maybe back down inside."""
        bm = bmesh.new()
        rings = []
        for radius, y in profile:
            count = sides if radius > 1e-6 else 1
            rings.append([bm.verts.new((radius * math.sin(math.tau * i / sides), y, squash * radius * math.cos(math.tau * i / sides))) for i in range(count)])
        for a, b in zip(rings, rings[1:]):
            for i in range(sides):
                j = (i + 1) % sides
                loop = []
                for v in (a[i % len(a)], a[j % len(a)], b[j % len(b)], b[i % len(b)]):
                    if v not in loop:
                        loop.append(v)
                if len(loop) > 2:
                    bm.faces.new(loop)
        for ring, turn in ((rings[0], -1), (rings[-1], 1)):
            if len(ring) > 1:
                bm.faces.new(ring[::turn])
        bm.transform(Matrix.Translation(at) @ (frame or Matrix.Identity(4)))
        return self.add(bm, material, colour, **more)

    def rod(self, points, radius, material, colour, sides=8, taper=None, **more):
        """A round bar through points; ``taper`` is its radius at the end."""
        points = [Vector(p) for p in points]
        bm, rings = bmesh.new(), []
        side = None
        for k, point in enumerate(points):
            ahead = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
            side = (side - ahead * side.dot(ahead)).normalized() if side else ahead.orthogonal().normalized()
            other, share = ahead.cross(side), k / (len(points) - 1)
            r = radius + (taper - radius) * share if taper is not None else radius
            rings.append([bm.verts.new(point + side * r * math.cos(math.tau * i / sides) + other * r * math.sin(math.tau * i / sides)) for i in range(sides)])
        for a, b in zip(rings, rings[1:]):
            for i in range(sides):
                bm.faces.new((a[i], a[(i + 1) % sides], b[(i + 1) % sides], b[i]))
        bm.faces.new(rings[0][::-1])
        bm.faces.new(rings[-1])
        return self.add(bm, material, colour, **more)

    def cushion(self, middle, size, material, colour, soft=4.0, cuts=5, frame=None, shape=None, **more):
        """A stuffed box: the smaller ``soft``, the rounder. ``shape`` moves its points."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=2)
        bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=cuts, use_grid_fill=True)
        for v in bm.verts:
            # Points drawn to the edges give the rounding its share of the mesh.
            p = Vector([math.copysign(abs(c) ** 0.8, c) for c in v.co])
            length = sum(abs(c) ** soft for c in p) ** (1 / soft)
            p = p / max(length, 1e-6) * max(abs(c) for c in p)
            p = Vector([c * s / 2 for c, s in zip(p, size)])
            v.co = Vector(shape(p)) if shape else p
        bm.transform(Matrix.Translation(middle) @ (frame or Matrix.Identity(4)))
        return self.add(bm, material, colour, **more)

    def ball(self, middle, size, material, colour, detail=2, lumps=0.0, key="", **more):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=0.5)
        for i, v in enumerate(bm.verts):
            grow = 1 + lumps * (C["rnd"]("lump", self.name, key, i) - 0.5)
            v.co = Vector([c * s * grow for c, s in zip(v.co, size)]) + Vector(middle)
        return self.add(bm, material, colour, **more)

    def sheet(self, corner, right, up, material, colour, both=False, uv=None, cuts=0, **more):
        corner, right, up = Vector(corner), Vector(right), Vector(up)
        bm = bmesh.new()
        n = cuts + 1
        grid = [[bm.verts.new(corner + right * i / n + up * j / n) for i in range(n + 1)] for j in range(n + 1)]
        for j in range(n):
            for i in range(n):
                bm.faces.new((grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]))
        if both:
            behind = bmesh.ops.duplicate(bm, geom=bm.faces[:])["geom"]
            bmesh.ops.reverse_faces(bm, faces=[g for g in behind if isinstance(g, bmesh.types.BMFace)])
        self.solids.append((bm, material, colour, uv, more.get("even", False)))
        return bm

    def leaf(self, root, ahead, up, long, wide, colour, material="leaf", droop=0.25):
        """A leaf, seen from both sides."""
        root, ahead, up = Vector(root), Vector(ahead).normalized(), Vector(up)
        side = ahead.cross(up).normalized()
        up = side.cross(ahead)
        bm = bmesh.new()
        outline = [(0.0, 0.0), (0.22, 0.36), (0.55, 0.5), (0.85, 0.28), (1.0, 0.0)]
        spine, left, right = [], [], []
        for along, half in outline:
            at = root + ahead * along * long - up * droop * long * along * along
            spine.append(bm.verts.new(at))
            left.append(bm.verts.new(at + (side * half * wide + up * 0.18 * half * wide)) if half else spine[-1])
            right.append(bm.verts.new(at + (-side * half * wide + up * 0.18 * half * wide)) if half else spine[-1])
        for k in range(4):
            for edge, turn in ((left, 1), (right, -1)):
                loop = []
                for v in (spine[k], spine[k + 1], edge[k + 1], edge[k])[::turn]:
                    if v not in loop:
                        loop.append(v)
                bm.faces.new(loop)
        behind = bmesh.ops.duplicate(bm, geom=bm.faces[:])["geom"]
        bmesh.ops.reverse_faces(bm, faces=[g for g in behind if isinstance(g, bmesh.types.BMFace)])
        self.solids.append((bm, material, colour, None, False))

    def finish(self, collection, materials):
        """One mesh of all solids, with colours, occlusion and texture coordinates."""
        used = list(dict.fromkeys(material for _, material, _, _, _ in self.solids))
        points, faces, tones, slots, uvs, owners, evens = [], [], [], [], [], [], []
        for k, (bm, material, colour, uv, even) in enumerate(self.solids):
            base = len(points)
            bm.verts.index_update()
            bm.normal_update()
            low = [min(v.co[i] for v in bm.verts) for i in range(3)]
            high = [max(v.co[i] for v in bm.verts) for i in range(3)]
            long = max(range(3), key=lambda i: high[i] - low[i])
            tone = 1 + (0 if even else 0.07 * (C["rnd"]("tone", self.name, k) - 0.5))
            tint = [min(c * tone, 1) for c in linear(colour)]
            shift = [C["rnd"]("uv", self.name, k, i) for i in range(2)]
            tile = TILE.get(MATERIALS[material][3], 1.0)
            for v in bm.verts:
                points.append(tuple(v.co))
                tones.append(tint)
                evens.append(even)
            for face in bm.faces:
                faces.append([base + v.index for v in face.verts])
                slots.append(used.index(material))
                axis = max(range(3), key=lambda i: abs(face.normal[i]))
                plane = [i for i in range(3) if i != axis]
                if long in plane:
                    plane = [long, next(i for i in plane if i != long)]
                for v in face.verts:
                    if uv:
                        uvs.append(uv(v.co))
                    else:
                        uvs.append((v.co[plane[0]] / tile + shift[0], v.co[plane[1]] / tile + shift[1]))
            bm.free()
        mesh = bpy.data.meshes.new(self.name)
        to_blender = lambda p: (p[0], -p[2], p[1])
        mesh.from_pydata([to_blender(p) for p in points], [], faces)
        for name in used:
            mesh.materials.append(materials[name])
        mesh.polygons.foreach_set("material_index", slots)
        mesh.polygons.foreach_set("use_smooth", [True] * len(faces))
        layer = mesh.uv_layers.new(name="UVMap")
        layer.data.foreach_set("uv", [c for uv in uvs for c in uv])
        # Edges that no rounding softens stay sharp.
        edit = bmesh.new()
        edit.from_mesh(mesh)
        for edge in edit.edges:
            if len(edge.link_faces) == 2 and edge.calc_face_angle(0) > math.radians(50):
                edge.smooth = False
        edit.to_mesh(mesh)
        edit.free()
        obj = bpy.data.objects.new(self.name, mesh)
        collection.objects.link(obj)
        weighted = obj.modifiers.new("normals", "WEIGHTED_NORMAL")
        weighted.keep_sharp, weighted.weight = True, 70
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.ops.object.modifier_apply(modifier="normals")
        shade = occlusion(mesh, self.ground)
        colours = mesh.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
        for i, tint in enumerate(tones):
            dark = 1.0 if evens[i] else shade[i]
            colours.data[i].color = (*[c * dark for c in tint], 1)
        mesh.color_attributes.active_color = colours
        return obj


def directions(count):
    """Directions over a half sphere about +Z, more of them near its top."""
    golden = math.pi * (3 - math.sqrt(5))
    for i in range(count):
        share = (i + 0.5) / count
        r = math.sqrt(share)
        yield Vector((r * math.cos(golden * i), r * math.sin(golden * i), math.sqrt(1 - share)))


def occlusion(mesh, ground, reach=0.45, count=28):
    """How much light each vertex gets, from 0.35 to 1."""
    tree = BVHTree.FromPolygons([v.co for v in mesh.vertices], [p.vertices for p in mesh.polygons])
    rays = list(directions(count))
    shade = []
    for vertex in mesh.vertices:
        normal = vertex.normal
        turn = Vector((0, 0, 1)).rotation_difference(normal).to_matrix()
        start, dark = vertex.co + normal * 0.004, 0.0
        for ray in rays:
            ray = turn @ ray
            hit, facing, _, far = tree.ray_cast(start, ray, reach)
            if hit is not None and facing.dot(ray) > 0:  # from inside another solid: nobody sees this corner
                continue
            if ground and ray.z < 0:
                down = max(start.z, 0) / -ray.z
                if down < reach and (hit is None or down < far):
                    hit, far = True, down
            if hit is not None:
                dark += 1 - far / reach
        shade.append(1 - 0.65 * dark / count)
    return shade


# ---------------------------------------------------------------- textures

def textures():
    """Two tiling greys that a vertex colour tints: long grain, and a plain weave with uneven threads."""
    n = 256
    v, u = np.mgrid[0:n, 0:n] / n
    warp = C["periodic_noise"](n, (2, 5), 3)
    fine = C["periodic_noise"](n, (3, 64), 5)
    rings = 0.5 + 0.5 * np.sin(math.tau * (v * 9 + 1.1 * warp))
    grain = 0.90 + 0.07 * rings - 0.09 * np.clip(fine - 0.15, 0, 1) - 0.03 * warp
    thread = 16
    over = (np.floor(u * thread) + np.floor(v * thread)) % 2
    across, along = np.abs(np.sin(math.pi * u * thread)), np.abs(np.sin(math.pi * v * thread))
    weave = 0.74 + 0.26 * np.where(over > 0, across ** 0.5 * (0.75 + 0.25 * along), along ** 0.5 * (0.75 + 0.25 * across))
    weave = weave * (1 + 0.05 * C["periodic_noise"](n, (16, 16), 9))
    images = {}
    for name, grey in (("grain", grain), ("weave", weave)):
        pixels = np.repeat(np.clip(grey, 0, 1)[:, :, None], 3, axis=2)
        images[name] = C["make_image"](f"household-{name}", pixels, True)
    return images


def make_materials():
    images = textures()
    made = {}
    for name, (rough, metal, glow, texture) in MATERIALS.items():
        material = made[name] = bpy.data.materials.new(name)
        material.use_nodes = True
        material.use_backface_culling = True
        tree = material.node_tree
        node = tree.nodes["Principled BSDF"]
        node.inputs["Base Color"].default_value = (1, 1, 1, 1)
        node.inputs["Roughness"].default_value, node.inputs["Metallic"].default_value = rough, metal
        if texture:
            image = tree.nodes.new("ShaderNodeTexImage")
            image.image = images[texture]
            tree.links.new(image.outputs["Color"], node.inputs["Base Color"])
        if glow:
            node.inputs["Emission Color"].default_value = (1.0, 0.72, 0.42, 1)
            node.inputs["Emission Strength"].default_value = glow
    return made


# ---------------------------------------------------------------- the house

HALF, TALL, LOW = 0.06, 2.6, 0.3
CUT = (222, 200, 168)
HOLES = {"wall.side": None, "wall.door": (0.0, 2.1), "wall.door.front": (0.0, 2.1), "wall.window": (0.95, 2.05), "wall.window.tall": (0.25, 2.15)}


def panel(s, x, y, colour=PURE):
    if x[1] > x[0] and y[1] > y[0]:
        s.sheet((x[0], y[0], HALF), (x[1] - x[0], 0, 0), (0, y[1] - y[0], 0), "plaster", colour, even=True)


def skirting(s, x0, x1):
    """Its ends move with the wall's, see the client's ``Models::side``."""
    z, high = HALF + 0.014, 0.10
    tone = (236, 232, 226)
    s.sheet((x0, 0, z), (x1 - x0, 0, 0), (0, high - 0.012, 0), "plaster", tone, even=True)
    s.sheet((x0, high - 0.012, z), (x1 - x0, 0, 0), (0, 0.012, HALF - z), "plaster", PURE, even=True)


def wall(name):
    s = Shape(name, ground=False)
    top = LOW if name.endswith(".low") else TALL
    hole = HOLES[name.removesuffix(".low")]
    if hole is None:
        panel(s, (-0.5, 0.5), (0, top))
        skirting(s, -0.5, 0.5)
        return s
    w = 0.42
    panel(s, (-0.5, -w), (0, top))
    panel(s, (w, 0.5), (0, top))
    panel(s, (-w, w), (0, min(hole[0], top)))
    panel(s, (-w, w), (hole[1], top))
    if hole[0] > 0.12:
        skirting(s, -0.5, 0.5)
    else:
        skirting(s, -0.5, -0.47)
        skirting(s, 0.47, 0.5)
    return s


def cap(name):
    s = Shape(name, ground=False)
    top = LOW if name.endswith(".low") else TALL
    s.sheet((HALF - 0.5, top, HALF), (1 - 2 * HALF, 0, 0), (0, 0, -2 * HALF), "wood", CUT, even=True)
    return s


def post(name):
    s = Shape(name, ground=False)
    top, h = LOW if name.endswith(".low") else TALL, HALF - 0.001
    s.sheet((-h, top, h), (2 * h, 0, 0), (0, 0, -2 * h), "wood", CUT, even=True)
    for turn in range(4):
        frame = Matrix.Rotation(turn * math.pi / 2, 4, "Y")
        s.sheet(frame @ Vector((-h, 0, h)), frame @ Vector((2 * h, 0, 0)), (0, top, 0), "plaster", (240, 232, 218), even=True)
    return s


def frame(s, low, high, colour, sill=False, material="paint"):
    """Lining and architraves of an opening, alike on both sides."""
    w, deep = 0.42, HALF + 0.004
    for side in (-1, 1):
        s.box((side * (w - 0.032), low, -deep), (side * w, high, deep), material, colour, 0.004)
    s.box((-w, high - 0.032, -deep), (w, high, deep), material, colour, 0.004)
    for face in (-1, 1):
        z0, z1 = sorted((face * (HALF + 0.001), face * (HALF + 0.022)))
        for side in (-1, 1):
            x0, x1 = sorted((side * (w - 0.018), side * (w + 0.052)))
            s.box((x0, low if low > 0 else 0, z0), (x1, high + 0.05, z1), material, colour, 0.005)
        s.box((-w - 0.064, high - 0.016, z0), (w + 0.064, high + 0.062, z1 + 0.004 * face if face > 0 else z1), material, colour, 0.005)
        if sill:
            a, b = sorted((face * HALF, face * (HALF + 0.075)))
            s.box((-w - 0.085, low - 0.035, a), (w + 0.085, low, b), material, colour, 0.008)
    if sill:
        s.box((-w, low - 0.02, -HALF), (w, low + 0.012, HALF), material, colour, 0.003)


def door():
    s = Shape("door", ground=False)
    frame(s, 0.0, 2.1, CREAM)
    return s


def door_front():
    s = Shape("door.front", ground=False)
    frame(s, 0.0, 2.1, WALNUT, material="wood")
    s.box((-0.42, 0.0, -0.075), (0.42, 0.022, 0.075), "wood", WALNUT, 0.006)
    return s


def handle(s, x, y, z, colour=BRASS):
    for face in (-1, 1):
        s.lathe([(0.024, 0), (0.024, 0.006), (0.010, 0.010), (0.009, 0.034)], "metal", colour, (x, y, face * z), 12, Matrix.Rotation(face * math.pi / 2, 4, "X"))
        s.rod([(x + 0.004, y, face * (z + 0.034)), (x - 0.05, y, face * (z + 0.038)), (x - 0.10, y - 0.004, face * (z + 0.034))], 0.008, "metal", colour, 8)


def leaf():
    """An inner door with two panels, from its hinge."""
    s = Shape("door.leaf", ground=False)
    wide, high, z = 0.776, 2.055, 0.019
    s.box((0.002, 0.012, -z), (wide, high, z), "paint", CREAM, 0.004)
    for face in (-1, 1):
        for y0, y1 in ((0.16, 0.86), (1.02, 1.92)):
            for a, b in (((0.11, y0), (wide - 0.11, y0 + 0.018)), ((0.11, y1 - 0.018), (wide - 0.11, y1)), ((0.11, y0), (0.128, y1)), ((wide - 0.128, y0), (wide - 0.11, y1))):
                za, zb = sorted((face * (z - 0.002), face * (z + 0.009)))
                s.box((*a, za), (*b, zb), "paint", (228, 214, 188), 0.003, segments=1)
    handle(s, wide - 0.05, 0.98, z)
    return s


def leaf_front():
    s = Shape("door.front.leaf", ground=False)
    wide, high, z = 0.776, 2.055, 0.022
    s.box((0.002, 0.024, -z), (wide, 1.28, z), "paint", TEAL, 0.004)
    for x0, x1 in ((0.002, 0.13), (wide - 0.128, wide), (0.375, 0.405)):
        s.box((x0, 1.27, -z), (x1, high, z), "paint", TEAL, 0.004)
    for y0, y1 in ((1.90, high), (1.565, 1.595)):
        s.box((0.1, y0, -z), (wide - 0.1, y1, z), "paint", TEAL, 0.004)
    s.box((0.12, 1.26, -0.004), (wide - 0.12, 1.92, 0.004), "gloss", (206, 226, 226), 0, even=True)
    for face in (-1, 1):
        za, zb = sorted((face * (z - 0.002), face * (z + 0.010)))
        for x in (0.13, 0.30, 0.47):
            s.box((x, 0.18, za), (x + 0.15, 1.12, zb), "paint", (54, 106, 104), 0.004, segments=1)
        s.box((0.30, 1.165, za), (0.48, 1.205, zb), "metal", BRASS, 0.004)
    handle(s, wide - 0.055, 0.98, z)
    return s


def window(name, low, high, bars):
    s = Shape(name, ground=False)
    frame(s, low, high, CREAM, sill=True)
    w = 0.388
    for x in (-w + 0.018, -0.012, w - 0.030):
        s.box((x - 0.006, low + 0.01, -0.02), (x + 0.036 - 0.006, high - 0.03, 0.02), "paint", WHITE, 0.004)
    for y in (low + 0.012, high - 0.066):
        s.box((-w, y, -0.02), (w, y + 0.036, 0.02), "paint", WHITE, 0.004)
    for y in bars:
        s.box((-w, y - 0.01, -0.014), (w, y + 0.01, 0.014), "paint", WHITE, 0.003)
    s.box((0.012, (low + high) / 2 - 0.05, 0.02), (0.026, (low + high) / 2 + 0.05, 0.034), "metal", BRASS, 0.003)
    return s


# ---------------------------------------------------------------- floors: a square metre, near white, tinted by the game

TOP = 0.012


def boards():
    s = Shape("floor.boards", ground=False)
    for k in range(5):
        z0, z1 = -0.5 + 0.2 * k, -0.3 + 0.2 * k
        cut = -0.5 + 0.2 + 0.6 * C["rnd"]("cut", k)
        for x0, x1 in ((-0.5, cut), (cut, 0.5)):
            grey = 226 + int(29 * C["rnd"]("board", k, x0))
            s.box((x0 + 0.001, -0.02, z0 + 0.001), (x1 - 0.001, TOP, z1 - 0.001), "wood", (grey, grey - 3, grey - 7), 0.003, segments=1)
    s.sheet((-0.5, 0.004, 0.5), (1, 0, 0), (0, 0, -1), "wood", (120, 112, 104), even=True)
    return s


def tiles():
    s = Shape("floor.tiles", ground=False)
    n = 3
    for i in range(n):
        for k in range(n):
            x, z, grey = -0.5 + i / n, -0.5 + k / n, 232 + int(22 * C["rnd"]("tile", i, k))
            s.box((x + 0.004, -0.01, z + 0.004), (x + 1 / n - 0.004, TOP, z + 1 / n - 0.004), "gloss", (grey, grey, grey - 2), 0.003, segments=1)
    s.sheet((-0.5, 0.008, 0.5), (1, 0, 0), (0, 0, -1), "plaster", (176, 170, 162), even=True)
    return s


def carpet():
    s = Shape("floor.carpet", ground=False)
    s.sheet((-0.5, TOP + 0.002, 0.5), (1, 0, 0), (0, 0, -1), "cloth", PURE, even=True)
    return s


def paving():
    s = Shape("floor.paving", ground=False)
    slabs = [(0.0, 0.0, 0.58, 0.42), (0.58, 0.0, 1.0, 0.62), (0.0, 0.42, 0.36, 1.0), (0.36, 0.42, 0.58, 0.62), (0.36, 0.62, 1.0, 1.0)]
    for k, (x0, z0, x1, z1) in enumerate(slabs):
        grey = 220 + int(34 * C["rnd"]("slab", k))
        s.box((x0 - 0.494, -0.02, z0 - 0.494), (x1 - 0.506, TOP, z1 - 0.506), "plaster", (grey, grey - 2, grey - 6), 0.010)
    s.sheet((-0.5, 0.002, 0.5), (1, 0, 0), (0, 0, -1), "plaster", (150, 146, 128), even=True)
    return s


# ---------------------------------------------------------------- kitchen

def legs(s, x, z, high, colour=WALNUT, thick=0.022, thin=0.014, lean=0.0):
    for sx in (-1, 1):
        for sz in (-1, 1):
            s.rod([(sx * x, high, sz * z), (sx * (x + lean), 0, sz * (z + lean))], thick, "wood", colour, 10, thin)


def cabinet(s, colour, doors=2, top=BIRCH, gap=None):
    """A kitchen unit a metre wide with a wooden top at 0.92."""
    s.box((-0.48, 0.0, -0.23), (0.48, 0.09, 0.17), "paint", DARK, 0.004)
    s.box((-0.495, 0.08, -0.245), (0.495, 0.875, 0.205), "paint", colour, 0.006)
    wide = 0.97 / doors
    for k in range(doors):
        x0 = -0.485 + k * wide
        s.box((x0 + 0.006, 0.10, 0.20), (x0 + wide - 0.006, 0.655, 0.226), "paint", colour, 0.007)
        s.box((x0 + 0.055, 0.15, 0.222), (x0 + wide - 0.055, 0.605, 0.230), "paint", tuple(int(c * 0.93) for c in colour), 0.005)
        s.box((x0 + 0.006, 0.675, 0.20), (x0 + wide - 0.006, 0.855, 0.226), "paint", colour, 0.007)
        s.ball((x0 + (wide - 0.06 if k % 2 == 0 else 0.06), 0.585, 0.240), (0.026,) * 3, "metal", BRASS, 1)
        s.rod([(x0 + wide / 2 - 0.05, 0.765, 0.243), (x0 + wide / 2 + 0.05, 0.765, 0.243)], 0.006, "metal", BRASS, 6)
    if gap is None:
        s.box((-0.5, 0.875, -0.25), (0.5, 0.92, 0.25), "wood", top, 0.010)
    else:
        x0, x1, z0, z1 = gap
        for a, b in (((-0.5, -0.25), (x0, 0.25)), ((x1, -0.25), (0.5, 0.25)), ((x0, -0.25), (x1, z0)), ((x0, z1), (x1, 0.25))):
            s.box((a[0], 0.875, a[1]), (b[0], 0.92, b[1]), "wood", top, 0.003)


def counter():
    s = Shape("counter")
    cabinet(s, SAGE)
    # A jar with wooden spoons and a small pot of herbs, out of the way at the back.
    s.lathe([(0.04, 0.92), (0.05, 0.925), (0.052, 1.02), (0.046, 1.04), (0.040, 1.04), (0.040, 0.95)], "gloss", BLUSH, (-0.43, 0, -0.18), 14)
    for k, (dx, dz) in enumerate(((0.02, 0.0), (-0.015, 0.012), (0.0, -0.018))):
        s.rod([(-0.43, 0.95, -0.18), (-0.43 + dx * 1.5, 1.14 + 0.02 * k, -0.18 + dz * 1.5)], 0.005, "wood", OAK, 6)
        s.ball((-0.43 + dx * 1.6, 1.16 + 0.02 * k, -0.18 + dz * 1.6), (0.030, 0.05, 0.012), "wood", OAK, 1)
    s.lathe([(0.032, 0.92), (0.045, 0.99), (0.038, 0.99), (0.0, 0.985)], "plaster", CLAY, (0.42, 0, -0.18), 12)
    for k in range(16):
        turn, r = 2.4 * k, 0.5 + 0.5 * C["rnd"]("herb", k)
        s.leaf((0.42, 0.985, -0.18), (math.sin(turn) * 0.7 * r, 1.0, math.cos(turn) * 0.7 * r), (math.sin(turn), 0, math.cos(turn)), 0.07 + 0.04 * r, 0.022, LEAF)
    # Boards to chop on.
    for x in (-0.25, 0.25):
        s.box((x - 0.15, 0.92, -0.10), (x + 0.15, 0.934, 0.11), "wood", OAK, 0.006)
    return s


def sink():
    s = Shape("sink")
    cabinet(s, SAGE, gap=(-0.42, 0.05, -0.16, 0.17))
    x0, x1, z0, z1, deep = -0.42, 0.05, -0.16, 0.17, 0.74
    rim = 0.024
    for a, b in (((x0 - 0.012, z0 - 0.012), (x0 + rim, z1 + 0.012)), ((x1 - rim, z0 - 0.012), (x1 + 0.012, z1 + 0.012)), ((x0, z0 - 0.012), (x1, z0 + rim)), ((x0, z1 - rim), (x1, z1 + 0.012))):
        s.box((a[0], deep, a[1]), (b[0], 0.934, b[1]), "gloss", WHITE, 0.008)
    s.box((x0, deep - 0.02, z0), (x1, deep, z1), "gloss", WHITE, 0.002)
    s.lathe([(0.024, 0.0), (0.022, 0.004), (0.0, 0.003)], "metal", STEEL, (-0.19, deep, 0.0), 12)
    s.lathe([(0.026, 0.92), (0.022, 0.935), (0.013, 0.95)], "metal", BRASS, (-0.19, 0, -0.205), 12)
    s.rod([(-0.19, 0.94, -0.205), (-0.19, 1.12, -0.205), (-0.19, 1.17, -0.185), (-0.19, 1.19, -0.14), (-0.19, 1.17, -0.095), (-0.19, 1.13, -0.08)], 0.011, "metal", BRASS, 10)
    for side in (-1, 1):
        s.rod([(-0.19 + side * 0.07, 0.925, -0.205), (-0.19 + side * 0.07, 0.965, -0.205)], 0.009, "metal", BRASS, 8)
        s.rod([(-0.19 + side * 0.045, 0.968, -0.205), (-0.19 + side * 0.095, 0.968, -0.205)], 0.007, "metal", BRASS, 6)
    # Where the washed dishes drain.
    for k in range(6):
        s.box((0.12 + 0.05 * k, 0.92, -0.20), (0.135 + 0.05 * k, 0.930, 0.02), "wood", OAK, 0.003, segments=1)
    for k in range(3):
        s.lathe([(0.0, 0.0), (0.05, 0.002), (0.078, 0.012), (0.076, 0.016), (0.05, 0.007), (0.0, 0.006)], "gloss", (WHITE, BLUSH, WHITE)[k], (0.16 + 0.055 * k, 1.005, -0.17), 16, Matrix.Rotation(1.42, 4, "Z"))
    return s


def stove():
    s = Shape("stove")
    s.box((-0.225, 0.0, -0.22), (0.225, 0.07, 0.17), "paint", DARK, 0.004)
    s.box((-0.242, 0.06, -0.245), (0.242, 0.885, 0.205), "gloss", CREAM, 0.022, segments=3)
    s.box((-0.222, 0.20, 0.20), (0.222, 0.67, 0.232), "gloss", CREAM, 0.014, segments=3)
    s.box((-0.165, 0.29, 0.228), (0.165, 0.55, 0.237), "screen", (44, 34, 32), 0.012)
    s.rod([(-0.17, 0.625, 0.232), (-0.17, 0.625, 0.262), (0.17, 0.625, 0.262), (0.17, 0.625, 0.232)], 0.009, "metal", BRASS, 8)
    s.box((-0.222, 0.085, 0.20), (0.222, 0.18, 0.226), "gloss", CREAM, 0.010)
    s.box((-0.235, 0.70, 0.19), (0.235, 0.86, 0.222), "gloss", (234, 220, 194), 0.010)
    for k in range(5):
        s.lathe([(0.024, 0.0), (0.021, 0.022), (0.0, 0.024)], "paint", CLAY if k == 2 else DARK, (-0.17 + 0.085 * k, 0.78, 0.220), 12, Matrix.Rotation(math.pi / 2, 4, "X"))
    s.box((-0.248, 0.880, -0.25), (0.248, 0.905, 0.232), "metal", STEEL, 0.008)
    for x in (-0.115, 0.115):
        for z, r in ((-0.115, 0.075), (0.105, 0.085)):
            s.lathe([(r, 0.905), (r, 0.915), (r * 0.8, 0.919), (r * 0.76, 0.913), (0, 0.913)], "paint", (48, 44, 44), (x, 0, z), 20)
            for k in range(3):
                turn = k * math.pi / 3 + 0.3
                d = Vector((math.cos(turn), 0, math.sin(turn))) * r * 0.86
                s.rod([Vector((x, 0.918, z)) - d, Vector((x, 0.918, z)) + d], 0.005, "paint", INK, 5)
    s.box((-0.242, 0.90, -0.25), (0.242, 1.02, -0.228), "gloss", CREAM, 0.010)
    # A tea towel over the rail.
    s.box((0.03, 0.40, 0.264), (0.15, 0.632, 0.274), "cloth", CLAY, 0.004)
    s.box((0.03, 0.46, 0.2715), (0.15, 0.475, 0.2755), "cloth", CREAM, 0.0)
    return s


def fridge():
    s = Shape("fridge")
    for x in (-0.18, 0.18):
        for z in (-0.18, 0.16):
            s.lathe([(0.02, 0.0), (0.025, 0.05), (0.02, 0.07)], "metal", STEEL, (x, 0, z), 10)
    s.box((-0.243, 0.05, -0.245), (0.243, 1.70, 0.18), "gloss", BLUSH, 0.05, segments=5)
    s.box((-0.243, 0.075, 0.172), (0.243, 1.225, 0.236), "gloss", BLUSH, 0.030, segments=4)
    s.box((-0.243, 1.243, 0.172), (0.243, 1.692, 0.236), "gloss", BLUSH, 0.030, segments=4)
    for y0, y1 in ((0.80, 1.10), (1.32, 1.50)):
        s.rod([(-0.19, y0, 0.235), (-0.19, y0 + 0.012, 0.265), (-0.19, y1 - 0.012, 0.265), (-0.19, y1, 0.235)], 0.011, "metal", STEEL, 8)
    s.box((0.05, 1.60, 0.234), (0.19, 1.622, 0.241), "metal", STEEL, 0.004)
    # What is stuck to the door.
    for x, y, w, h, colour in ((0.06, 0.96, 0.075, 0.095, MUSTARD), (0.10, 0.85, 0.08, 0.07, WHITE), (0.0, 0.84, 0.06, 0.075, BLUE)):
        s.box((x, y, 0.235), (x + w, y + h, 0.2385), "paint", colour, 0.0)
    return s


def table():
    s = Shape("table")
    s.box((-0.72, 0.712, -0.47), (0.72, 0.75, 0.47), "wood", BIRCH, 0.016, segments=3)
    for z in (-0.38, 0.38):
        s.box((-0.60, 0.635, z - 0.012), (0.60, 0.715, z + 0.012), "wood", OAK, 0.004)
    for x in (-0.62, 0.62):
        s.box((x - 0.012, 0.635, -0.37), (x + 0.012, 0.715, 0.37), "wood", OAK, 0.004)
    for x in (-0.61, 0.61):
        for z in (-0.37, 0.37):
            s.lathe([(0.018, 0.0), (0.022, 0.02), (0.026, 0.30), (0.034, 0.56), (0.026, 0.585), (0.034, 0.60), (0.034, 0.715)], "wood", OAK, (x, 0, z), 14)
    s.box((-0.30, 0.750, -0.145), (0.30, 0.754, 0.145), "cloth", LINEN, 0.0)
    for x in (-0.285, 0.270):
        s.box((x, 0.754, -0.145), (x + 0.015, 0.7555, 0.145), "cloth", CLAY, 0.0)
    return s


def table_small():
    s = Shape("table.small")
    s.lathe([(0.0, 0.712), (0.44, 0.712), (0.462, 0.720), (0.466, 0.732), (0.460, 0.745), (0.445, 0.75), (0.0, 0.75)], "wood", BIRCH, sides=36)
    s.lathe([(0.055, 0.05), (0.040, 0.10), (0.030, 0.20), (0.046, 0.40), (0.032, 0.50), (0.040, 0.62), (0.12, 0.70), (0.12, 0.712)], "wood", OAK, sides=18)
    for k in range(4):
        turn = Matrix.Rotation(math.tau * (k + 0.5) / 4, 4, "Y")
        s.rod([turn @ Vector(p) for p in ((0.0, 0.16, 0.02), (0.0, 0.13, 0.14), (0.0, 0.05, 0.27), (0.0, 0.018, 0.33))], 0.027, "wood", OAK, 8, 0.016)
    return s


def chair():
    s = Shape("chair")
    s.cushion((0, 0.435, 0.015), (0.42, 0.05, 0.42), "wood", BIRCH, 6.0, 5, shape=lambda p: (p.x * (1 + 0.12 * p.z / 0.21), p.y, p.z))
    s.cushion((0, 0.463, 0.02), (0.37, 0.035, 0.36), "cloth", MUSTARD, 4.0, 5)
    for sx in (-1, 1):
        s.rod([(sx * 0.165, 0.43, 0.175), (sx * 0.195, 0.0, 0.205)], 0.018, "wood", OAK, 9, 0.012)
        s.rod([(sx * 0.150, 0.43, -0.155), (sx * 0.175, 0.0, -0.215)], 0.018, "wood", OAK, 9, 0.012)
        s.rod([(sx * 0.180, 0.19, 0.19), (sx * 0.164, 0.19, -0.188)], 0.009, "wood", OAK, 7)
        s.rod([(sx * 0.165, 0.44, -0.165), (sx * 0.185, 0.80, -0.228)], 0.013, "wood", OAK, 8, 0.011)
    s.rod([(-0.172, 0.19, 0.0), (0.172, 0.19, 0.0)], 0.009, "wood", OAK, 7)
    for x in (-0.10, -0.034, 0.034, 0.10):
        s.rod([(x * 0.9, 0.44, -0.168), (x, 0.80, -0.230)], 0.0075, "wood", OAK, 6)
    s.cushion((0, 0.815, -0.226), (0.43, 0.085, 0.028), "wood", BIRCH, 5.0, 5, shape=lambda p: (p.x, p.y, p.z + 0.10 * p.x * p.x))
    return s


# ---------------------------------------------------------------- living room

def seat_cover(s, colour, places, wide, seat, deep=0.60, back=0.36, arms=0.17, half=0.5):
    """An upholstered seat: a base on wooden feet, cushions for each place, arms at both ends."""
    w = half
    for sx in (-1, 1):
        for z in (-0.36, 0.34):
            s.rod([(sx * (w - 0.09), 0.13, z), (sx * (w - 0.07), 0.0, z + (0.02 if z > 0 else -0.02))], 0.022, "wood", WALNUT, 9, 0.014)
    s.cushion((0, 0.20, -0.01), (2 * w - 0.05, 0.17, 0.84), "cloth", colour, 7.0, 6)
    for x in places:
        s.cushion((x, seat - 0.075, 0.075), (wide, 0.165, deep + 0.06), "cloth", tuple(min(255, int(c * 1.06)) for c in colour), 5.0, 6)
        lean = Matrix.Rotation(-0.20, 4, "X")
        s.cushion((x, seat + 0.19, -0.275), (wide, back + 0.02, 0.17), "cloth", tuple(min(255, int(c * 1.06)) for c in colour), 4.0, 6, lean)
    s.cushion((0, 0.45, -0.395), (2 * w - 0.06, 0.62, 0.16), "cloth", colour, 6.0, 6, Matrix.Rotation(-0.06, 4, "X"))
    for sx in (-1, 1):
        s.cushion((sx * (w - arms / 2 - 0.01), 0.37, -0.01), (arms, 0.40, 0.88), "cloth", colour, 4.5, 6)


def sofa():
    s = Shape("sofa")
    seat_cover(s, TEAL, (-0.41, 0.41), 0.80, 0.43, half=1.0)
    s.cushion((0.70, 0.60, -0.10), (0.36, 0.34, 0.12), "cloth", MUSTARD, 2.8, 5, Matrix.Rotation(-0.25, 4, "Y") @ Matrix.Rotation(-0.35, 4, "X"))
    s.cushion((-0.70, 0.59, -0.11), (0.34, 0.32, 0.12), "cloth", BLUSH, 2.8, 5, Matrix.Rotation(0.3, 4, "Y") @ Matrix.Rotation(-0.35, 4, "X"))
    return s


def armchair():
    s = Shape("armchair")
    seat_cover(s, MUSTARD, (0,), 0.62, 0.42, half=0.48)
    # A blanket over one arm.
    s.cushion((-0.385, 0.40, 0.06), (0.21, 0.40, 0.34), "cloth", LINEN, 5.0, 5)
    s.box((-0.495, 0.21, -0.02), (-0.485, 0.24, 0.14), "cloth", CLAY, 0.0)
    return s


def coffee_table():
    s = Shape("coffee-table")
    s.cushion((0, 0.40, 0), (0.94, 0.04, 0.46), "wood", OAK, 7.0, 7)
    legs(s, 0.34, 0.13, 0.385, WALNUT, 0.018, 0.011, 0.05)
    s.box((-0.30, 0.17, -0.11), (0.30, 0.182, 0.11), "wood", OAK, 0.005)
    for k, (colour, x, w) in enumerate(((BLUE, -0.12, 0.24), (CREAM, -0.10, 0.21), (CLAY, -0.11, 0.19))):
        s.box((x, 0.182 + 0.022 * k, -0.08), (x + w, 0.203 + 0.022 * k, 0.075), "paint", colour, 0.003)
    return s


def bookshelf():
    s = Shape("bookshelf")
    deep0, deep1 = -0.245, 0.075
    for x in (-0.48, 0.46):
        s.box((x, 0.0, deep0), (x + 0.02, 1.90, deep1), "wood", OAK, 0.005)
    s.box((-0.47, 0.05, deep0), (0.47, 1.89, deep0 + 0.012), "wood", (168, 118, 74), 0.0)
    heights = [0.06, 0.42, 0.78, 1.13, 1.47, 1.88]
    for y in heights:
        s.box((-0.465, y, deep0), (0.465, y + 0.02, deep1 - 0.003), "wood", OAK, 0.004)
    colours = [CLAY, SAGE, MUSTARD, BLUE, PLUM, CREAM, TEAL, BLUSH, WALNUT, DARK, LINEN]
    for row, (low, high) in enumerate(zip(heights, heights[1:])):
        x, end = -0.445, (0.44, 0.12, 0.44, 0.20, -0.05)[row]
        k = 0
        while x < end:
            r = lambda what: C["rnd"]("book", row, k, what)
            wide, tall, deep = 0.018 + 0.030 * r("w"), (high - low - 0.05) * (0.68 + 0.30 * r("h")), 0.15 + 0.07 * r("d")
            colour = colours[int(r("c") * len(colours))]
            lean = Matrix.Translation((x, low + 0.02, 0)) @ Matrix.Rotation(-0.16 if r("lean") > 0.93 else 0.0, 4, "Z")
            s.box((0, 0, deep1 - 0.03 - deep), (wide - 0.002, tall, deep1 - 0.03), "paint", colour, 0.003, lean, segments=1)
            if r("band") > 0.5:
                s.box((0.001, tall * 0.78, deep1 - 0.031), (wide - 0.003, tall * 0.83, deep1 - 0.0285), "paint", CREAM if sum(colour) < 420 else CLAY, 0, lean)
            x += wide + (0.012 if r("lean") > 0.93 else 0.0005)
            k += 1
    # Things between the books.
    s.lathe([(0.03, 0), (0.06, 0.05), (0.065, 0.10), (0.03, 0.16), (0.022, 0.20), (0.03, 0.215), (0.02, 0.21)], "gloss", BLUE, (0.30, 0.44, -0.06), 16)
    s.box((0.27, 1.15, -0.10), (0.42, 1.27, 0.02), "wood", BIRCH, 0.006)
    s.lathe([(0.045, 0), (0.06, 0.09), (0.052, 0.09), (0, 0.08)], "plaster", CLAY, (0.12, 1.49, -0.05), 14)
    for k in range(18):
        turn = 2.4 * k
        out = Vector((math.sin(turn), 0.5 + 0.7 * C["rnd"]("ivy", k), math.cos(turn) * 0.6))
        s.leaf((0.12, 1.57, -0.05), out, (0, 1, 0.1), 0.13, 0.045, LEAF if k % 3 else LEAF_DARK, droop=0.7)
    s.lathe([(0.0, 0.0), (0.05, 0.0), (0.05, 0.004), (0.02, 0.01), (0.0, 0.01)], "metal", BRASS, (0.33, 1.49, -0.05), 14)
    s.lathe([(0.012, 0.0), (0.012, 0.12), (0.0, 0.12)], "plaster", CREAM, (0.33, 1.50, -0.05), 10)
    return s


def television():
    s = Shape("television")
    s.box((-0.70, 0.13, -0.235), (0.70, 0.46, 0.165), "wood", WALNUT, 0.010)
    for x0, x1 in ((-0.685, -0.235), (0.235, 0.685)):
        s.box((x0, 0.147, 0.155), (x1, 0.443, 0.176), "wood", (146, 98, 64), 0.006)
        for k in range(11):
            x = x0 + 0.03 + (x1 - x0 - 0.06) * k / 10
            s.box((x - 0.012, 0.155, 0.172), (x + 0.012, 0.435, 0.184), "wood", (146, 98, 64), 0.004, segments=1)
    s.box((-0.225, 0.155, -0.18), (0.225, 0.435, 0.168), "paint", INK, 0.0)
    s.box((-0.225, 0.285, -0.18), (0.225, 0.297, 0.160), "wood", WALNUT, 0.002)
    s.box((-0.15, 0.30, -0.05), (0.13, 0.345, 0.14), "paint", DARK, 0.006)
    for x in (-0.58, 0.58):
        for z in (-0.17, 0.10):
            s.rod([(x, 0.135, z), (x * 1.03, 0.0, z * 1.1)], 0.018, "wood", OAK, 8, 0.012)
    s.box((-0.12, 0.46, -0.11), (0.12, 0.474, 0.06), "metal", DARK, 0.005)
    s.box((-0.03, 0.47, -0.07), (0.03, 0.56, -0.04), "metal", DARK, 0.005)
    s.box((-0.56, 0.53, -0.065), (0.56, 1.19, -0.02), "paint", INK, 0.012, segments=3)
    s.box((-0.54, 0.555, -0.022), (0.54, 1.172, -0.016), "screen", (26, 32, 42), 0.004)
    s.lathe([(0.035, 0.46), (0.055, 0.50), (0.05, 0.56), (0.022, 0.62), (0.03, 0.64)], "gloss", CLAY, (0.62, 0, -0.03), 14)
    return s


def easel():
    s = Shape("easel")
    for sx in (-1, 1):
        s.rod([(sx * 0.30, 0.0, 0.20), (sx * 0.06, 1.62, -0.10)], 0.014, "wood", BIRCH, 7, 0.011)
    s.rod([(0, 0.0, -0.23), (0, 1.50, -0.09)], 0.013, "wood", BIRCH, 7)
    s.box((-0.30, 0.74, 0.03), (0.30, 0.765, 0.115), "wood", OAK, 0.004)
    s.box((-0.20, 0.34, 0.123), (0.20, 0.362, 0.143), "wood", BIRCH, 0.004)
    lean = Matrix.Translation((0, 0.768, 0.062)) @ Matrix.Rotation(-0.185, 4, "X")
    s.box((-0.33, 0.0, -0.012), (0.33, 0.52, 0.012), "cloth", WHITE, 0.003, lean)
    # A picture begun: hills, a sun, a house.
    hills = [(((-0.31, 0.02), (0.31, 0.50)), (196, 214, 216)), (((-0.31, 0.02), (0.31, 0.22)), SAGE), (((-0.31, 0.02), (0.05, 0.13)), (110, 138, 96)), (((0.06, 0.16), (0.20, 0.27)), CLAY), (((0.09, 0.27), (0.17, 0.31)), PLUM)]
    for k, ((a, b), colour) in enumerate(hills):
        s.sheet(lean @ Vector((a[0], a[1], 0.0128 + 0.0007 * k)), lean.to_3x3() @ Vector((b[0] - a[0], 0, 0)), lean.to_3x3() @ Vector((0, b[1] - a[1], 0)), "paint", colour)
    s.lathe([(0.0, 0.0), (0.05, 0.0), (0.05, 0.003), (0.0, 0.003)], "paint", MUSTARD, lean @ Vector((-0.17, 0.38, 0.0135)), 16, Matrix.Rotation(math.pi / 2 - 0.185, 4, "X"))
    s.box((-0.03, 1.27, -0.055), (0.03, 1.325, 0.005), "wood", OAK, 0.004)
    for k, colour in enumerate((CLAY, MUSTARD, BLUE, WHITE)):
        s.lathe([(0.013, 0.765), (0.013, 0.80), (0.0, 0.80)], "paint", colour, (-0.24 + 0.035 * k, 0, 0.095), 8)
    return s


def plant():
    s = Shape("plant")
    s.lathe([(0.11, 0.0), (0.125, 0.01), (0.155, 0.27), (0.165, 0.275), (0.165, 0.31), (0.145, 0.31), (0.14, 0.27), (0.0, 0.265)], "plaster", CREAM, sides=20)
    s.lathe([(0.1395, 0.13), (0.1475, 0.135), (0.1545, 0.20), (0.150, 0.205)], "plaster", CLAY, sides=20)
    s.lathe([(0.14, 0.268), (0.0, 0.275)], "plaster", (86, 62, 46), sides=16)
    for stem, (dx, dz, tall) in enumerate(((0.03, 0.02, 1.0), (-0.05, 0.03, 0.78), (0.01, -0.05, 0.64))):
        path = [(dx * (0.6 + k / 4), 0.27 + tall * k / 5, dz * (0.6 + k / 4)) for k in range(6)]
        s.rod(path, 0.011, "wood", WALNUT, 6, 0.006)
        for k in range(11 if stem == 0 else 8):
            share = 0.22 + 0.78 * k / (10 if stem == 0 else 7)
            turn = 2.4 * k + 1.3 * stem
            at = Vector(path[0]).lerp(Vector(path[-1]), share)
            out = Vector((math.sin(turn), 0.55 + 0.7 * share, math.cos(turn)))
            s.leaf(at, out, (0, 1, 0), 0.23 - 0.06 * share, 0.105, LEAF_DARK if k % 3 else LEAF, droop=0.45)
    return s


# ---------------------------------------------------------------- bedroom and bathroom

def bed(name, half, pillows, cover, band):
    s = Shape(name)
    w = half - 0.02
    for x in (-w + 0.05, w - 0.05):
        for z in (-0.93, 0.92):
            s.rod([(x, 0.2, z), (x, 0.0, z)], 0.026, "wood", WALNUT, 9, 0.019)
    s.box((-w, 0.15, -0.97), (w, 0.30, 0.97), "wood", OAK, 0.012)
    # The headboard, with a rounded top.
    s.cushion((0, 0.60, -0.965), (2 * w, 0.72 if half > 0.6 else 0.62, 0.05), "wood", OAK, 7.0, 7, shape=lambda p: (p.x, p.y + (0.05 * math.cos(p.x / w * 1.4) if p.y > 0 else 0), p.z))
    s.cushion((0, 0.385, 0.0), (2 * w - 0.03, 0.22, 1.88), "cloth", WHITE, 8.0, 7)
    # The blanket lies over the mattress and hangs a little at its sides, a turned-down band at its head.
    def drape(p):
        over = max(abs(p.x) - (w - 0.10), 0)
        return (p.x, p.y + 0.012 * math.sin(p.z * 9 + p.x * 5) * (1 if p.y > 0 else 0) - 0.5 * over, p.z)
    s.cushion((0, 0.42, 0.24), (2 * w + 0.03, 0.235, 1.44), "cloth", cover, 7.0, 11, shape=drape)
    s.cushion((0, 0.525, -0.40), (2 * w + 0.036, 0.055, 0.24), "cloth", band, 5.0, 9)
    for x in pillows:
        s.cushion((x, 0.555, -0.735), (0.60 if half > 0.6 else 0.66, 0.135, 0.38), "cloth", LINEN, 3.2, 7, Matrix.Rotation(0.10, 4, "X"), shape=lambda p: (p.x, p.y * (1.0 - 0.25 * math.exp(-(p.x * p.x + p.z * p.z) / 0.02)), p.z))
    s.cushion((0, 0.545, 0.72), (2 * w + 0.05, 0.05, 0.34), "cloth", band, 5.0, 9)
    return s


def curtain(s, a, b, low, high, colour, folds):
    """A hung cloth between two points of a rail."""
    a, b = Vector(a), Vector(b)
    along = b - a
    out = Vector((along.z, 0, -along.x)).normalized()
    n = folds * 4
    for face in (1, -1):
        bm = bmesh.new()
        rows = []
        for y in (low, low + (high - low) * 0.5, high):
            deep = 0.028 if y < high else 0.016
            rows.append([bm.verts.new(a + along * i / n + out * (deep * math.sin(i * math.pi / 2) + 0.002 * face) + Vector((0, y, 0))) for i in range(n + 1)])
        for lower, upper in zip(rows, rows[1:]):
            for i in range(n):
                loop = (lower[i], lower[i + 1], upper[i + 1], upper[i])
                bm.faces.new(loop if face > 0 else loop[::-1])
        s.solids.append((bm, "cloth", colour, None, False))


def shower():
    s = Shape("shower")
    s.box((-0.49, 0.0, -0.49), (0.49, 0.085, 0.49), "gloss", WHITE, 0.022, segments=3)
    s.box((-0.43, 0.080, -0.43), (0.43, 0.0865, 0.43), "gloss", (232, 230, 222), 0.0)
    s.lathe([(0.03, 0.0), (0.03, 0.004), (0.0, 0.003)], "metal", STEEL, (0.0, 0.0865, 0.1), 14)
    # Two tiled screens behind and to the left; a curtain before and to the right.
    n = 6
    for frame_ in (Matrix.Identity(4), Matrix.Rotation(math.pi / 2, 4, "Y")):
        s.box((-0.49, 0.08, -0.49), (0.49, 2.08, -0.462), "paint", (188, 200, 190), 0.004, frame_)
        for i in range(n):
            for k in range(12):
                x, y = -0.462 + 0.154 * i, 0.10 + 0.164 * k
                tone = 0.92 + 0.10 * C["rnd"]("shower", i, k)
                colour = tuple(min(255, int(c * tone)) for c in ((122, 164, 160) if k == 8 else (214, 228, 220)))
                s.box((x + 0.004, y + 0.004, -0.464), (x + 0.150, y + 0.160, -0.455), "gloss", colour, 0.0025, frame_, segments=1)
    s.rod([(-0.475, 2.02, 0.455), (0.455, 2.02, 0.455), (0.455, 2.02, -0.475)], 0.011, "metal", BRASS, 8)
    curtain(s, (-0.45, 0, 0.455), (0.44, 0, 0.455), 0.13, 2.0, LINEN, 9)
    curtain(s, (0.455, 0, 0.44), (0.455, 0, -0.45), 0.13, 2.0, LINEN, 9)
    s.rod([(-0.02, 1.05, -0.445), (-0.02, 1.98, -0.445), (-0.02, 2.04, -0.42), (-0.02, 2.05, -0.30), (-0.02, 2.0, -0.20)], 0.011, "metal", BRASS, 8)
    s.lathe([(0.075, 0.0), (0.078, 0.008), (0.03, 0.03), (0.012, 0.05)], "metal", BRASS, (-0.02, 1.955, -0.19), 18, Matrix.Rotation(0.25, 4, "X"))
    for x in (-0.10, 0.06):
        s.lathe([(0.028, 0.0), (0.026, 0.03), (0.0, 0.034)], "metal", BRASS, (x, 1.05, -0.455), 10, Matrix.Rotation(math.pi / 2, 4, "X"))
    s.rod([(-0.13, 1.05, -0.445), (0.09, 1.05, -0.445)], 0.012, "metal", BRASS, 8)
    return s


def toilet():
    s = Shape("toilet")
    s.lathe([(0.115, 0.0), (0.12, 0.02), (0.095, 0.09), (0.10, 0.20), (0.155, 0.31), (0.180, 0.375), (0.180, 0.395), (0.13, 0.395), (0.11, 0.30), (0.0, 0.24)], "gloss", WHITE, (0, 0, 0.09), 24, squash=1.28)
    s.box((-0.10, 0.0, -0.30), (0.10, 0.36, -0.02), "gloss", WHITE, 0.03, segments=3)
    s.lathe([(0.115, 0.395), (0.183, 0.395), (0.186, 0.408), (0.180, 0.42), (0.120, 0.42)], "wood", OAK, (0, 0, 0.09), 24, squash=1.26)
    s.box((-0.20, 0.36, -0.455), (0.20, 0.73, -0.275), "gloss", WHITE, 0.028, segments=4)
    s.box((-0.21, 0.725, -0.465), (0.21, 0.76, -0.265), "gloss", WHITE, 0.014, segments=3)
    s.lathe([(0.02, 0.76), (0.02, 0.77), (0.0, 0.772)], "metal", BRASS, (0, 0, -0.365), 12)
    lid = Matrix.Translation((0, 0.42, -0.135)) @ Matrix.Rotation(-0.16, 4, "X")
    s.cushion((0, 0.0, 0.0), (0.35, 0.40, 0.022), "wood", OAK, 3.4, 6, lid @ Matrix.Translation((0, 0.195, 0)))
    return s


def basin():
    s = Shape("basin")
    s.lathe([(0.10, 0.0), (0.105, 0.02), (0.062, 0.10), (0.055, 0.50), (0.085, 0.70)], "gloss", WHITE, (0, 0, -0.08), 18)
    s.lathe([(0.07, 0.68), (0.16, 0.74), (0.215, 0.82), (0.222, 0.85), (0.215, 0.86), (0.185, 0.86), (0.165, 0.81), (0.07, 0.755), (0.0, 0.75)], "gloss", WHITE, (0, 0, 0.0), 26, squash=0.98)
    s.box((-0.20, 0.80, -0.245), (0.20, 0.86, -0.13), "gloss", WHITE, 0.018, segments=3)
    s.rod([(0, 0.855, -0.185), (0, 0.95, -0.185), (0, 0.975, -0.165), (0, 0.965, -0.09), (0, 0.945, -0.08)], 0.011, "metal", BRASS, 9)
    for x in (-0.085, 0.085):
        s.lathe([(0.013, 0.86), (0.012, 0.89), (0.022, 0.895), (0.022, 0.91), (0.0, 0.914)], "metal", BRASS, (x, 0, -0.185), 10)
    s.lathe([(0.022, 0.0), (0.030, 0.006), (0.030, 0.020), (0.0, 0.026)], "paint", BLUSH, (0.155, 0.86, -0.17), 12, squash=0.7)
    # A towel at its side.
    s.rod([(0.212, 0.72, -0.10), (0.24, 0.72, -0.10), (0.24, 0.72, 0.10), (0.212, 0.72, 0.10)], 0.006, "metal", BRASS, 6)
    s.box((0.232, 0.42, -0.075), (0.249, 0.728, 0.075), "cloth", BLUE, 0.006)
    return s


# ---------------------------------------------------------------- lamps and what hangs

def lamp_floor():
    s = Shape("lamp.floor")
    s.lathe([(0.13, 0.0), (0.135, 0.008), (0.13, 0.022), (0.03, 0.034), (0.014, 0.05)], "metal", BRASS, sides=24)
    s.rod([(0, 0.04, 0), (0, 1.40, 0)], 0.010, "metal", BRASS, 9)
    shade(s, 0, 1.30, 0, 0.115, 0.19, 0.30)
    return s


def shade(s, x, y, z, top, bottom, tall):
    """A linen shade: outside and inside glow, its rims do not."""
    s.lathe([(bottom, 0.0), (top, tall), (top - 0.004, tall), (bottom - 0.004, 0.0)], "glow", (255, 236, 204), (x, y, z), 24, even=True)
    for r, h in ((bottom, 0.0), (top, tall - 0.012)):
        s.lathe([(r + 0.001, h), (r + 0.0025 - (0.003 if h else 0), h + 0.012)], "cloth", CLAY, (x, y, z), 24)
    s.rod([(x - top, y + tall - 0.02, z), (x + top, y + tall - 0.02, z)], 0.0025, "metal", BRASS, 5)


def lamp_wall():
    s = Shape("lamp.wall", ground=False)
    back = -0.19
    s.lathe([(0.055, 0.0), (0.055, 0.010), (0.02, 0.022), (0.0, 0.022)], "metal", BRASS, (0, 1.76, back), 18, Matrix.Rotation(math.pi / 2, 4, "X"))
    s.rod([(0, 1.76, back + 0.015), (0, 1.735, back + 0.07), (0, 1.745, back + 0.115), (0, 1.80, back + 0.12)], 0.008, "metal", BRASS, 8)
    shade(s, 0, 1.79, back + 0.12, 0.062, 0.098, 0.16)
    return s


def rug():
    s = Shape("rug", ground=False)
    s.box((-0.90, 0.0, -0.66), (0.90, 0.010, 0.66), "cloth", LINEN, 0.004)
    stripes = [(-0.80, 0.05, CLAY), (-0.71, 0.10, MUSTARD), (-0.57, 0.03, TEAL), (0.80, 0.05, CLAY), (0.71, 0.10, MUSTARD), (0.57, 0.03, TEAL)]
    for x, wide, colour in stripes:
        s.box((x - wide / 2, 0.009, -0.66), (x + wide / 2, 0.0112, 0.66), "cloth", colour, 0.0)
    for k in range(5):  # a row of lozenges along the middle
        for size, colour, y in ((0.125, TEAL, 0.0112), (0.075, CREAM, 0.0118), (0.035, CLAY, 0.0124)):
            z = -0.50 + 0.25 * k
            for x in (-0.25, 0.0, 0.25):
                bm = bmesh.new()
                bm.faces.new([bm.verts.new((x + size * a, y, z + size * b)) for a, b in ((-1, 0), (0, 1), (1, 0), (0, -1))])
                s.solids.append((bm, "cloth", colour, None, True))
    for side in (-1, 1):
        for k in range(34):
            z = -0.645 + 1.29 * k / 33
            s.rod([(side * 0.895, 0.006, z), (side * 0.965, 0.005, z + 0.008 * math.sin(k * 5))], 0.0045, "cloth", CREAM, 4)
    return s


def pictured(corner, right, up):
    """Coordinates of a picture over a sheet."""
    corner, right, up = Vector(corner), Vector(right), Vector(up)
    return lambda p: ((Vector(p) - corner).dot(right) / right.length_squared, (Vector(p) - corner).dot(up) / up.length_squared)


def rug_picture():
    s = Shape("rug.picture", ground=False)
    s.box((-0.95, 0.0, -0.72), (0.95, 0.010, 0.72), "cloth", PLUM, 0.004)
    corner, right, up = (-0.88, 0.0114, 0.66), (1.76, 0, 0), (0, 0, -1.32)
    s.sheet(corner, right, up, "picture", PURE, uv=pictured(corner, right, up), even=True)
    return s


def picture():
    s = Shape("picture", ground=False)
    x, y, back = 0.42, 1.55, -0.188
    h = 0.315
    for a, b in (((-x - 0.045, y - h - 0.045), (x + 0.045, y - h)), ((-x - 0.045, y + h), (x + 0.045, y + h + 0.045)), ((-x - 0.045, y - h), (-x, y + h)), ((x, y - h), (x + 0.045, y + h))):
        s.box((*a, back), (*b, back + 0.035), "wood", OAK, 0.006)
    s.box((-x, y - h, back), (x, y + h, back + 0.012), "paint", CREAM, 0.0)
    corner, right, up = (-x, y - h, back + 0.016), (2 * x, 0, 0), (0, 2 * h, 0)
    s.sheet(corner, right, up, "picture", PURE, uv=pictured(corner, right, up), even=True)
    return s


# ---------------------------------------------------------------- small things

def plate(s, colour=WHITE, y=0.0, x=0.0, z=0.0, scale=1.0):
    k = scale
    s.lathe([(0.0, 0.0), (0.055 * k, 0.0), (0.062 * k, 0.006), (0.108 * k, 0.016), (0.110 * k, 0.020), (0.064 * k, 0.012), (0.0, 0.010)], "gloss", colour, (x, y, z), 22)


def pot():
    s = Shape("prop.pot")
    s.lathe([(0.115, 0.0), (0.125, 0.008), (0.130, 0.10), (0.134, 0.105), (0.124, 0.105), (0.118, 0.02), (0.0, 0.018)], "gloss", CLAY, sides=24)
    s.lathe([(0.121, 0.085), (0.0, 0.089)], "paint", (206, 122, 58), sides=20)
    for k in range(9):
        turn, r = 2.4 * k, 0.03 * math.sqrt(k + 0.5)
        s.ball((r * math.sin(turn), 0.090, r * math.cos(turn)), (0.030, 0.018, 0.026), "paint", (LEAF, MUSTARD, (232, 208, 160))[k % 3], 1)
    for side in (-1, 1):
        s.rod([(side * 0.128, 0.078, -0.03), (side * 0.165, 0.080, -0.022), (side * 0.165, 0.080, 0.022), (side * 0.128, 0.078, 0.03)], 0.008, "gloss", CLAY, 7)
    s.rod([(0.05, 0.09, 0.03), (0.16, 0.18, 0.09)], 0.006, "wood", OAK, 6)
    return s


def cake():
    """On a foot, with candles that burn."""
    s = Shape("prop.cake")
    s.lathe([(0.075, 0.0), (0.024, 0.018), (0.020, 0.045), (0.143, 0.058), (0.108, 0.066)], "gloss", WHITE, sides=16)
    s.lathe([(0.111, 0.064), (0.111, 0.128)], "paint", (196, 138, 84), sides=16)
    s.lathe([(0.1125, 0.092), (0.115, 0.098), (0.1125, 0.104)], "paint", CLAY, sides=16)
    s.lathe([(0.114, 0.124), (0.118, 0.136), (0.108, 0.147), (0.0, 0.149)], "paint", CREAM, sides=16)
    for k in range(7):
        turn = math.tau * k / 7
        s.ball((0.107 * math.sin(turn), 0.128 - 0.004 * (k % 3), 0.107 * math.cos(turn)), (0.022, 0.030 + 0.006 * (k % 2), 0.022), "paint", CREAM, 1)
        s.ball((0.086 * math.sin(turn + 0.45), 0.153, 0.086 * math.cos(turn + 0.45)), (0.024, 0.022, 0.024), "paint", CLAY, 1)
    for k in range(5):
        turn = math.tau * k / 5
        x, z = 0.046 * math.sin(turn), 0.046 * math.cos(turn)
        s.rod([(x, 0.145, z), (x, 0.200, z)], 0.0045, "paint", (TEAL, MUSTARD, BLUE)[k % 3], 5)
        s.ball((x, 0.212, z), (0.009, 0.022, 0.009), "glow", (255, 214, 120), 1)
    return s


def helping():
    s = Shape("prop.plate")
    plate(s)
    s.ball((0.0, 0.014, 0.0), (0.10, 0.034, 0.085), "paint", (214, 134, 62), 2, 0.12)
    for k in range(5):
        turn = 1.3 * k
        s.ball((0.045 * math.sin(turn), 0.022, 0.040 * math.cos(turn)), (0.026, 0.020, 0.024), "paint", (LEAF, (232, 208, 160))[k % 2], 1)
    s.rod([(0.075, 0.026, 0.07), (0.125, 0.020, 0.115)], 0.004, "metal", STEEL, 5)
    return s


def dirty():
    s = Shape("prop.dirty")
    for k, (x, z, colour) in enumerate(((0, 0, WHITE), (0.008, -0.006, BLUSH), (-0.006, 0.004, WHITE))):
        plate(s, colour, 0.013 * k, x, z)
    s.ball((0.02, 0.040, 0.01), (0.05, 0.008, 0.035), "paint", (150, 92, 52), 1)
    s.rod([(-0.06, 0.046, 0.02), (0.09, 0.050, -0.03)], 0.0045, "metal", STEEL, 5)
    s.lathe([(0.030, 0.0), (0.036, 0.075), (0.032, 0.075), (0.027, 0.01), (0.0, 0.01)], "gloss", BLUE, (0.12, 0, 0.09), 14)
    return s


def book():
    """Open, to be read: its spine at the origin, its pages up and towards the reader."""
    s = Shape("prop.book", ground=False)
    for side in (-1, 1):
        turn = Matrix.Rotation(side * -0.30, 4, "Z") if side > 0 else Matrix.Rotation(0.30, 4, "Z")
        s.box((0 if side > 0 else -0.125, 0.0, -0.095), (0.125 if side > 0 else 0, 0.004, 0.095), "paint", CLAY, 0.0015, turn @ Matrix.Identity(4) if side > 0 else turn.inverted())
        s.box((0.002 if side > 0 else -0.118, 0.004, -0.09), (0.118 if side > 0 else -0.002, 0.016, 0.09), "paint", CREAM, 0.002, turn if side > 0 else turn.inverted())
    return s


def brush():
    s = Shape("prop.brush", ground=False)
    s.rod([(0, -0.06, -0.05), (0, 0.03, 0.10)], 0.0045, "wood", OAK, 6)
    s.rod([(0, 0.03, 0.10), (0, 0.045, 0.125)], 0.006, "metal", STEEL, 6)
    s.rod([(0, 0.045, 0.125), (0, 0.062, 0.153)], 0.007, "paint", CLAY, 6, 0.001)
    return s


def can():
    s = Shape("prop.can", ground=False)
    s.lathe([(0.07, -0.20), (0.078, -0.19), (0.070, -0.07), (0.060, -0.065), (0.0, -0.075)], "paint", TEAL, sides=16)
    s.rod([(0, -0.17, 0.06), (0, -0.10, 0.15), (0, -0.04, 0.21)], 0.013, "paint", TEAL, 7, 0.009)
    s.lathe([(0.010, 0.0), (0.028, 0.022), (0.0, 0.026)], "metal", BRASS, (0, -0.042, 0.205), 10, Matrix.Rotation(0.9, 4, "X"))
    s.rod([(0, -0.08, -0.06), (0, -0.01, -0.05), (0, 0.0, 0.0), (0, -0.07, 0.055)], 0.007, "paint", TEAL, 7)
    return s


def groceries():
    s = Shape("prop.groceries", ground=False)
    s.box((-0.10, -0.10, -0.06), (0.10, 0.14, 0.06), "paint", (204, 168, 122), 0.004)
    s.ball((-0.04, 0.15, 0.0), (0.09, 0.09, 0.08), "paint", CLAY, 2)
    s.ball((0.05, 0.14, 0.02), (0.08, 0.08, 0.075), "paint", MUSTARD, 2)
    s.rod([(0.02, 0.10, -0.03), (0.05, 0.24, -0.04)], 0.014, "paint", WHITE, 7)
    for k in range(5):
        s.leaf((0.05, 0.23, -0.04), (0.5 * math.sin(k * 1.3), 1.2, 0.5 * math.cos(k * 1.3)), (math.sin(k), 0, math.cos(k)), 0.13, 0.03, LEAF)
    return s


def snack():
    s = Shape("prop.snack", ground=False)
    for y, colour, grow in ((0.0, (222, 178, 118), 1.0), (0.018, LEAF, 1.08), (0.026, (236, 200, 96), 1.04), (0.034, (222, 178, 118), 1.0)):
        s.cushion((0, y, 0), (0.10 * grow, 0.018, 0.085 * grow), "paint", colour, 4.0, 3)
    return s


# ---------------------------------------------------------------- the garden

def lawn():
    s = Shape("garden.lawn", ground=False)
    s.sheet((-2, 0, 2), (4, 0, 0), (0, 0, -4), "leaf", GRASS, cuts=7, even=True)
    return s


def tufts(name, count, flowers):
    """Grass for a metre of lawn; the game leaves it out where there is a floor."""
    s = Shape(name, ground=False)
    for k in range(count):
        x, z = 0.84 * (C["rnd"](name, "x", k) - 0.5), 0.84 * (C["rnd"](name, "z", k) - 0.5)
        for i in range(3):
            turn = C["rnd"](name, "t", k, i) * math.tau
            bm = bmesh.new()
            side = Vector((math.cos(turn), 0, math.sin(turn))) * 0.018
            tip = Vector((0.05 * math.sin(turn * 3), 0.07 + 0.05 * C["rnd"](name, "h", k, i), 0.05 * math.cos(turn * 3)))
            at = Vector((x + 0.03 * math.sin(i * 2), 0, z + 0.03 * math.cos(i * 2)))
            for flip in (1, -1):
                bm.faces.new([bm.verts.new(p) for p in (at - side, at + side, at + tip)][::flip])
            s.solids.append((bm, "leaf", (118, 154, 76), None, True))
        if flowers:
            s.ball((x, 0.08, z), (0.035, 0.022, 0.035), "leaf", WHITE if k % 2 else MUSTARD, 1, even=True)
    return s


def street():
    """Four metres of pavement and road, from the lot's edge on, and the green beyond."""
    s = Shape("garden.street", ground=False)
    for i in range(4):
        for k in range(2):
            grey = 208 + int(20 * C["rnd"]("pave", i, k))
            s.box((-2 + i + 0.006, -0.06, 0.8 * k + 0.006), (-1 + i - 0.006, 0.0, 0.8 * k + 0.794), "plaster", (grey, grey - 6, grey - 16), 0.010)
    s.sheet((-2, -0.012, 1.62), (4, 0, 0), (0, 0, -1.62), "plaster", (140, 134, 120), even=True)
    for i in range(4):
        s.box((-2 + i + 0.004, -0.14, 1.60), (-1 + i - 0.004, 0.004, 1.74), "plaster", (222, 214, 198), 0.014)
        s.box((-2 + i + 0.004, -0.14, 6.76), (-1 + i - 0.004, 0.004, 6.90), "plaster", (222, 214, 198), 0.014)
    s.sheet((-2, -0.09, 6.76), (4, 0, 0), (0, 0, -5.02), "plaster", (122, 118, 116), even=True)
    s.box((-0.9, -0.10, 4.19), (0.9, -0.086, 4.31), "paint", CREAM, 0.003)
    s.sheet((-2, 0.0, 34), (4, 0, 0), (0, 0, -27.1), "leaf", GRASS, even=True)
    return s


def hedge():
    s = Shape("garden.hedge")
    s.cushion((0, 0.46, 0), (1.03, 0.92, 0.52), "leaf", LEAF_DARK, 5.0, 5, shape=lambda p: tuple(c + 0.035 * (C["rnd"]("hedge", round(p.x, 3) if abs(p.x) < 0.5 else 0, round(p.y, 3), round(p.z, 3), i) - 0.5) for i, c in enumerate(p)))
    for k in range(120):
        r = lambda what: C["rnd"]("spray", k, what)
        face = int(r("f") * 5)
        u, w = r("u") - 0.5, r("w")
        at, out = ((u, 0.92, 0.46 * (w - 0.5)), (0, 1, 0)) if face == 0 else ((u, 0.10 + 0.78 * w, 0.255 * (1 if face % 2 else -1)), (0, 0.3, 1 if face % 2 else -1))
        out = Vector(out) + Vector((r("a") - 0.5, r("b") - 0.3, r("c") - 0.5)) * 1.1
        s.leaf(at, out, (r("d") - 0.5, 1, r("e") - 0.5), 0.10, 0.05, LEAF if r("g") > 0.4 else (112, 150, 84))
    return s


def fence():
    s = Shape("garden.fence")
    for y in (0.24, 0.60):
        s.box((-0.5, y, -0.016), (0.5, y + 0.06, 0.010), "paint", CREAM, 0.004)
    for k in range(6):
        x = -0.5 + (k + 0.5) / 6
        s.box((x - 0.038, 0.03, 0.010), (x + 0.038, 0.78, 0.028), "paint", WHITE, 0.004)
        s.lathe([(0.038, 0.0), (0.034, 0.018), (0.0, 0.034)], "paint", WHITE, (x, 0.775, 0.019), 8, squash=0.24)
    return s


def tree():
    s = Shape("garden.tree")
    s.rod([(0, 0, 0), (0.04, 0.8, 0.02), (-0.03, 1.6, 0.0), (0.05, 2.5, 0.05)], 0.17, "wood", WALNUT, 9, 0.07)
    crowns = [((0.0, 3.35, 0.0), 2.0), ((0.8, 2.85, 0.3), 1.5), ((-0.75, 2.9, 0.35), 1.5), ((0.1, 2.75, -0.8), 1.5), ((-0.25, 3.95, -0.2), 1.35), ((0.45, 3.65, 0.6), 1.3)]
    for at, size in crowns:
        s.rod([(0.02, 1.7, 0.0), Vector(at) * 0.6 + Vector((0, 1.0, 0)), at], 0.06, "wood", WALNUT, 6, 0.02)
    for k, (at, size) in enumerate(crowns):
        s.ball(at, (size, size * 0.86, size), "leaf", LEAF_DARK, 2, 0.16, k)
        for i in range(56):
            r = lambda what: C["rnd"]("crown", k, i, what)
            y = 1 - 1.75 * (i + 0.5) / 56
            turn, flat = 2.4 * i, math.sqrt(max(0, 1 - y * y))
            out = Vector((math.sin(turn) * flat, y, math.cos(turn) * flat))
            root = Vector(at) + Vector((out.x * size, out.y * size * 0.86, out.z * size)) * 0.47
            s.leaf(root, out + Vector((r("a") - 0.5, r("b") - 0.5, r("c") - 0.5)) * 1.2, (0, 1, 0.01), 0.30, 0.17, (LEAF, (112, 150, 84), (86, 124, 70))[int(r("t") * 3)])
    return s


def streetlamp():
    s = Shape("garden.streetlamp")
    s.lathe([(0.11, 0.0), (0.12, 0.03), (0.075, 0.09), (0.055, 0.35), (0.04, 0.42), (0.034, 2.75)], "metal", (54, 74, 72), sides=12)
    s.rod([(0, 2.7, 0), (0, 2.98, 0.04), (0, 3.08, 0.20), (0, 3.02, 0.42)], 0.026, "metal", (54, 74, 72), 8)
    s.lathe([(0.17, 2.90), (0.16, 2.93), (0.05, 3.03), (0.0, 3.04)], "metal", (54, 74, 72), (0, 0, 0.42), 16)
    s.lathe([(0.0, 2.84), (0.07, 2.85), (0.10, 2.90), (0.09, 2.92)], "glow", (255, 236, 204), (0, 0, 0.42), 14, even=True)
    return s


# ---------------------------------------------------------------- pastimes

EARTH, APPLE = (92, 66, 48), (190, 54, 44)


def slab(s, outline, back, front, material, colour, frame=None):
    """A plate cut to an outline of (x, y), from one depth to another."""
    bm = bmesh.new()
    rings = [[bm.verts.new((x, y, z)) for x, y in outline] for z in (back, front)]
    for i in range(len(outline)):
        j = (i + 1) % len(outline)
        bm.faces.new((rings[0][i], rings[0][j], rings[1][j], rings[1][i]))
    bm.faces.new(rings[0][::-1])
    bm.faces.new(rings[1])
    if frame is not None:
        bm.transform(frame)
    s.add(bm, material, colour)


def books(s, low, high, z0, z1, key, tall):
    """A row of books between two ends of a shelf."""
    x, k = low, 0
    colours = [CLAY, SAGE, MUSTARD, BLUE, PLUM, CREAM, TEAL, BLUSH]
    while x < high:
        r = lambda what: C["rnd"]("row", key, k, what)
        wide = 0.018 + 0.022 * r("w")
        s.box((x, tall[0], z0), (x + wide - 0.002, tall[0] + tall[1] * (0.75 + 0.25 * r("h")), z1 - 0.02 * r("d")), "paint", colours[int(r("c") * 8)], 0.003, segments=1)
        x, k = x + wide, k + 1


def piano():
    s = Shape("piano")
    s.box((-0.72, 0.0, -0.48), (0.72, 1.10, -0.20), "wood", WALNUT, 0.012)
    s.box((-0.745, 1.10, -0.49), (0.745, 1.13, -0.155), "wood", (146, 98, 64), 0.010)
    s.box((-0.66, 0.08, -0.21), (0.66, 0.59, -0.188), "wood", (146, 98, 64), 0.006)
    s.box((-0.66, 0.88, -0.21), (0.66, 1.07, -0.188), "wood", (146, 98, 64), 0.006)
    s.box((-0.72, 0.62, -0.22), (0.72, 0.70, 0.08), "wood", WALNUT, 0.010)
    for x in (-0.70, 0.70):
        s.box((x - 0.025, 0.69, -0.21), (x + 0.025, 0.79, 0.075), "wood", WALNUT, 0.012)
        s.lathe([(0.030, 0.0), (0.034, 0.03), (0.020, 0.06), (0.030, 0.40), (0.036, 0.52), (0.024, 0.56), (0.034, 0.62)], "wood", WALNUT, (x * 0.96, 0, 0.035), 12)
    # Four octaves.
    wide = 1.32 / 28
    s.box((-0.66, 0.70, -0.17), (0.66, 0.722, 0.055), "gloss", WHITE, 0.003, segments=1)
    for k in range(1, 28):
        x = -0.66 + k * wide
        s.box((x - 0.0012, 0.7205, -0.16), (x + 0.0012, 0.7228, 0.054), "paint", INK, 0, segments=1)
        if k % 7 not in (3, 0):
            s.box((x - 0.012, 0.72, -0.165), (x + 0.012, 0.736, -0.035), "gloss", INK, 0.002, segments=1)
    s.box((-0.665, 0.72, -0.21), (0.665, 0.86, -0.170), "wood", WALNUT, 0.010)
    lean = Matrix.Translation((0, 0.862, -0.178)) @ Matrix.Rotation(-0.24, 4, "X")
    s.box((-0.30, 0.0, -0.006), (0.30, 0.03, 0.03), "wood", OAK, 0.003, lean)
    for x, colour in ((-0.22, WHITE), (0.005, CREAM)):
        s.box((x, 0.022, 0.004), (x + 0.215, 0.29, 0.010), "paint", colour, 0.0, lean)
        for row in range(5):
            s.box((x + 0.02, 0.06 + 0.045 * row, 0.010), (x + 0.195, 0.064 + 0.045 * row, 0.0112), "paint", DARK, 0.0, lean, segments=1)
    for x in (-0.07, 0.0, 0.07):
        s.box((x - 0.012, 0.045, -0.20), (x + 0.012, 0.058, -0.11), "metal", BRASS, 0.004)
    # What stands on it.
    s.lathe([(0.045, 1.13), (0.05, 1.135), (0.018, 1.15), (0.014, 1.19), (0.024, 1.20), (0.0, 1.20)], "metal", BRASS, (0.52, 0, -0.33), 14)
    s.lathe([(0.012, 1.20), (0.012, 1.31), (0.0, 1.312)], "plaster", CREAM, (0.52, 0, -0.33), 10)
    slab(s, [(-0.055, 0.0), (0.055, 0.0), (0.028, 0.20), (-0.028, 0.20)], -0.04, 0.04, "wood", OAK, Matrix.Translation((-0.50, 1.13, -0.33)))
    s.rod([(-0.50, 1.16, -0.286), (-0.475, 1.31, -0.286)], 0.004, "metal", BRASS, 6)
    # The bench.
    s.box((-0.31, 0.385, 0.075), (0.31, 0.435, 0.385), "wood", WALNUT, 0.008)
    s.cushion((0, 0.452, 0.23), (0.60, 0.05, 0.30), "cloth", CLAY, 5.0, 5)
    for x in (-0.28, 0.28):
        for z in (0.105, 0.355):
            s.rod([(x, 0.39, z), (x * 1.04, 0.0, z)], 0.019, "wood", WALNUT, 8, 0.013)
    return s


GUITAR = [(0.0, -0.245), (0.10, -0.238), (0.168, -0.195), (0.192, -0.125), (0.176, -0.055), (0.130, 0.0), (0.118, 0.045), (0.136, 0.10), (0.142, 0.155), (0.112, 0.205), (0.055, 0.225)]


def strings(s, frame):
    """A guitar about the middle of its body, its neck along +Y and its strings ahead."""
    outline = GUITAR + [(-x, y) for x, y in GUITAR[:0:-1]]
    slab(s, outline, -0.045, 0.040, "wood", (168, 96, 52), frame)
    slab(s, [(x * 0.965, y * 0.965) for x, y in outline], 0.040, 0.046, "wood", (226, 176, 108), frame)
    ahead = Matrix.Rotation(math.pi / 2, 4, "X")
    s.lathe([(0.048, 0.0), (0.048, 0.0015), (0.0, 0.0015)], "paint", INK, sides=20, frame=frame @ Matrix.Translation((0, 0.07, 0.046)) @ ahead)
    s.box((-0.055, -0.125, 0.044), (0.055, -0.100, 0.056), "wood", WALNUT, 0.003, frame)
    s.box((-0.024, 0.10, 0.044), (0.024, 0.60, 0.060), "wood", WALNUT, 0.004, frame)
    s.box((-0.020, 0.20, 0.018), (0.020, 0.60, 0.046), "wood", OAK, 0.008, frame)
    head = frame @ Matrix.Translation((0, 0.595, 0.040)) @ Matrix.Rotation(-0.22, 4, "X")
    slab(s, [(-0.026, 0.0), (0.026, 0.0), (0.036, 0.13), (0.018, 0.145), (-0.018, 0.145), (-0.036, 0.13)], -0.008, 0.010, "wood", WALNUT, head)
    for k in range(3):
        for x in (-0.043, 0.043):
            s.ball(head @ Vector((x, 0.03 + 0.038 * k, 0.0)), (0.018, 0.014, 0.014), "metal", BRASS, 1)
    for k in range(6):
        x = 0.0065 * (k - 2.5)
        s.rod([frame @ Vector((x, -0.11, 0.058)), frame @ Vector((x * 0.9, 0.595, 0.063))], 0.0009, "metal", STEEL, 4)


def guitar():
    s = Shape("guitar")
    for x in (-0.13, 0.13):
        s.rod([(x, 0.0, 0.16), (x * 0.7, 0.14, 0.04), (0.0, 0.46, -0.13)], 0.011, "metal", DARK, 8)
        s.rod([(x * 0.7, 0.14, 0.04), (x * 0.7, 0.115, 0.15), (x * 0.7, 0.145, 0.165)], 0.009, "metal", DARK, 7)
    s.rod([(0.0, 0.46, -0.13), (0.0, 0.0, -0.21)], 0.011, "metal", DARK, 8)
    s.rod([(-0.10, 0.62, -0.09), (0.0, 0.62, -0.165), (0.10, 0.62, -0.09)], 0.008, "metal", DARK, 7)
    s.rod([(0.0, 0.44, -0.13), (0.0, 0.62, -0.165)], 0.009, "metal", DARK, 7)
    return s


def guitar_idle():
    s = Shape("guitar.idle")
    strings(s, Matrix.Translation((0, 0.385, 0.045)) @ Matrix.Rotation(-0.24, 4, "X"))
    return s


def held_guitar():
    s = Shape("prop.guitar", ground=False)
    # Its neck to the player's left and a little up.
    strings(s, Matrix.Rotation(-math.pi / 2 + 0.30, 4, "Z"))
    return s


def stool_at(s, z, high=0.46, colour=OAK):
    s.lathe([(0.0, high - 0.05), (0.16, high - 0.05), (0.172, high - 0.035), (0.172, high - 0.012), (0.160, high), (0.0, high)], "wood", colour, (0, 0, z), 22)
    for sx in (-1, 1):
        for sz in (-1, 1):
            s.rod([(sx * 0.10, high - 0.04, z + sz * 0.10), (sx * 0.145, 0.0, z + sz * 0.145)], 0.016, "wood", WALNUT, 8, 0.011)
    for a, b in (((-1, -1), (1, -1)), ((1, -1), (1, 1)), ((1, 1), (-1, 1)), ((-1, 1), (-1, -1))):
        s.rod([(a[0] * 0.128, 0.16, z + a[1] * 0.128), (b[0] * 0.128, 0.16, z + b[1] * 0.128)], 0.008, "wood", WALNUT, 6)


def game_table():
    s = Shape("game-table")
    s.box((-0.34, 0.715, -0.29), (0.34, 0.75, 0.29), "wood", WALNUT, 0.012, segments=3)
    s.lathe([(0.05, 0.05), (0.034, 0.12), (0.028, 0.30), (0.044, 0.44), (0.030, 0.56), (0.10, 0.70), (0.10, 0.72)], "wood", OAK, sides=16)
    for k in range(4):
        turn = Matrix.Rotation(math.tau * (k + 0.5) / 4, 4, "Y")
        s.rod([turn @ Vector(p) for p in ((0.0, 0.14, 0.02), (0.0, 0.09, 0.14), (0.0, 0.018, 0.25))], 0.024, "wood", OAK, 8, 0.015)
    for z in (-0.52, 0.52):
        stool_at(s, z)
    # A board, and a game in the middle of it.
    s.box((-0.20, 0.75, -0.20), (0.20, 0.764, 0.20), "wood", OAK, 0.004)
    cell = 0.36 / 6
    for i in range(6):
        for k in range(6):
            x, z = -0.18 + i * cell, -0.18 + k * cell
            s.sheet((x, 0.7648, z + cell), (cell, 0, 0), (0, 0, -cell), "paint", CREAM if (i + k) % 2 else CLAY, even=True)
    man = [(0.018, 0.0), (0.019, 0.006), (0.010, 0.014), (0.008, 0.028), (0.013, 0.034), (0.009, 0.046), (0.0, 0.048)]
    for k, (i, j) in enumerate(((0, 0), (2, 0), (4, 0), (5, 1), (1, 1), (3, 2), (2, 3), (4, 4), (1, 5), (3, 5), (5, 5), (0, 4))):
        s.lathe(man, "gloss", TEAL if k > 5 else MUSTARD, (-0.18 + (i + 0.5) * cell, 0.765, -0.18 + (j + 0.5) * cell), 10)
    s.box((0.235, 0.75, -0.10), (0.315, 0.79, 0.08), "wood", BIRCH, 0.005)
    return s


def record_player():
    s = Shape("record-player")
    s.box((-0.47, 0.16, -0.22), (0.47, 0.60, 0.17), "wood", WALNUT, 0.010)
    for x0, x1 in ((-0.455, -0.10), (0.18, 0.455)):
        s.box((x0, 0.18, 0.165), (x1, 0.58, 0.178), "cloth" if x0 < 0 else "wood", (206, 180, 140) if x0 < 0 else (146, 98, 64), 0.004)
    s.ball((0.21, 0.38, 0.188), (0.022,) * 3, "metal", BRASS, 1)
    # The records stand in the open part.
    s.box((-0.085, 0.18, -0.18), (0.165, 0.58, 0.171), "paint", INK, 0.0)
    books(s, -0.075, 0.135, 0.02, 0.180, "records", (0.185, 0.33))
    for x in (-0.41, 0.41):
        for z in (-0.17, 0.12):
            s.rod([(x, 0.17, z), (x * 1.05, 0.0, z * 1.15)], 0.017, "wood", OAK, 8, 0.011)
    s.box((-0.20, 0.60, -0.19), (0.24, 0.665, 0.14), "paint", CLAY, 0.012, segments=3)
    s.lathe([(0.135, 0.665), (0.135, 0.677), (0.0, 0.677)], "metal", STEEL, (-0.03, 0, -0.02), 28)
    s.lathe([(0.128, 0.677), (0.128, 0.681), (0.045, 0.681), (0.045, 0.682), (0.0, 0.682)], "gloss", INK, (-0.03, 0, -0.02), 28)
    s.lathe([(0.042, 0.682), (0.042, 0.6835), (0.0, 0.6835)], "paint", MUSTARD, (-0.03, 0, -0.02), 18)
    s.lathe([(0.022, 0.665), (0.022, 0.695), (0.0, 0.697)], "metal", STEEL, (0.18, 0, -0.13), 12)
    s.rod([(0.18, 0.70, -0.13), (0.17, 0.705, 0.02), (0.075, 0.695, 0.075)], 0.006, "metal", STEEL, 6)
    lean = Matrix.Translation((0.02, 0.665, -0.19)) @ Matrix.Rotation(-0.30, 4, "X")
    s.box((-0.22, 0.0, -0.012), (0.22, 0.30, 0.0), "paint", CREAM, 0.008, lean)
    return s


def mat():
    s = Shape("mat")
    s.box((-0.33, 0.0, -0.80), (0.33, 0.012, 0.92), "cloth", SAGE, 0.004)
    for z in (0.78, 0.83):
        s.box((-0.331, 0.0115, z), (0.331, 0.0128, z + 0.018), "cloth", CREAM, 0.0)
    s.rod([(-0.33, 0.045, -0.82), (0.33, 0.045, -0.82)], 0.045, "cloth", (122, 144, 112), 14)
    return s


def workbench():
    s = Shape("workbench")
    s.box((-0.73, 0.83, -0.24), (0.73, 0.90, 0.24), "wood", OAK, 0.010)
    for x in (-0.64, 0.64):
        for z in (-0.18, 0.17):
            s.box((x - 0.04, 0.0, z - 0.04), (x + 0.04, 0.83, z + 0.04), "wood", BIRCH, 0.006)
        s.box((x - 0.022, 0.22, -0.16), (x + 0.022, 0.29, 0.16), "wood", BIRCH, 0.005)
    s.box((-0.66, 0.24, -0.19), (0.66, 0.265, 0.17), "wood", OAK, 0.005)
    for k, (x, w, h, colour) in enumerate(((-0.55, 0.30, 0.035, BIRCH), (-0.50, 0.34, 0.035, WALNUT), (0.10, 0.36, 0.17, SAGE))):
        s.box((x, 0.265 + (0.036 if k == 1 else 0), -0.13), (x + w, 0.265 + (0.036 if k == 1 else 0) + h, 0.10), "wood" if k < 2 else "paint", colour, 0.006)
    # The vice.
    s.box((-0.70, 0.74, 0.24), (-0.48, 0.90, 0.275), "wood", WALNUT, 0.008)
    s.rod([(-0.59, 0.80, 0.24), (-0.59, 0.80, 0.33)], 0.012, "metal", STEEL, 8)
    s.rod([(-0.67, 0.80, 0.325), (-0.51, 0.80, 0.325)], 0.007, "wood", OAK, 6)
    # Tools on a board behind it.
    s.box((-0.70, 0.90, -0.247), (0.70, 1.24, -0.226), "wood", BIRCH, 0.006)
    hung = -0.222
    slab(s, [(0.0, 0.0), (0.34, 0.055), (0.34, 0.075), (0.0, 0.115)], hung, hung + 0.004, "metal", STEEL, Matrix.Translation((-0.52, 1.02, 0)))
    slab(s, [(-0.10, -0.01), (0.0, 0.0), (0.0, 0.115), (-0.08, 0.125)], hung - 0.004, hung + 0.016, "wood", CLAY, Matrix.Translation((-0.52, 1.02, 0)))
    s.rod([(0.02, 0.96, hung + 0.012), (0.02, 1.15, hung + 0.012)], 0.011, "wood", OAK, 7)
    s.box((-0.04, 1.14, hung), (0.075, 1.18, hung + 0.028), "metal", DARK, 0.005)
    for k, long in enumerate((0.20, 0.17, 0.15, 0.13)):
        x = 0.24 + 0.075 * k
        s.rod([(x, 1.19 - long * 0.45, hung + 0.010), (x, 1.19, hung + 0.010)], 0.012, "wood", (CLAY, MUSTARD, OAK, TEAL)[k], 7, 0.009)
        s.box((x - 0.007, 1.19 - long, hung + 0.006), (x + 0.007, 1.19 - long * 0.45, hung + 0.011), "metal", STEEL, 0.001, segments=1)
    # A board being cut, and what falls from it.
    s.box((-0.30, 0.90, -0.02), (0.46, 0.926, 0.12), "wood", BIRCH, 0.004)
    for k in range(9):
        r = lambda what: C["rnd"]("chip", k, what)
        s.ball((-0.10 + 0.22 * (r("x") - 0.5), 0.904, 0.17 + 0.05 * (r("z") - 0.5)), (0.03, 0.010, 0.02), "wood", BIRCH, 1)
    return s


def desk():
    s = Shape("desk")
    s.box((-0.68, 0.725, -0.47), (0.68, 0.76, 0.08), "wood", WALNUT, 0.010, segments=3)
    s.box((0.30, 0.36, -0.44), (0.64, 0.726, 0.04), "wood", WALNUT, 0.006)
    for y in (0.375, 0.495, 0.615):
        s.box((0.315, y, 0.034), (0.625, y + 0.105, 0.048), "wood", (146, 98, 64), 0.005)
        s.ball((0.47, y + 0.052, 0.056), (0.022,) * 3, "metal", BRASS, 1)
    for x in (-0.62, 0.62):
        for z in (-0.41, 0.02):
            s.rod([(x, 0.73, z), (x * 1.03, 0.0, z)], 0.022, "wood", OAK, 9, 0.014)
    s.box((-0.60, 0.65, -0.43), (0.30, 0.726, -0.41), "wood", WALNUT, 0.004)
    # A typewriter with a page in it.
    slab(s, [(-0.17, 0.0), (0.17, 0.0), (0.155, 0.10), (-0.155, 0.10)], -0.26, -0.12, "paint", TEAL, Matrix.Translation((-0.02, 0.76, 0)))
    s.box((-0.19, 0.76, -0.13), (0.15, 0.795, 0.02), "paint", TEAL, 0.010)
    for row in range(3):
        for k in range(9):
            s.lathe([(0.010, 0.0), (0.010, 0.010), (0.0, 0.010)], "paint", CREAM, (-0.156 + 0.034 * k, 0.795 + 0.006 * (2 - row), -0.095 + 0.036 * row), 6)
    s.rod([(-0.23, 0.875, -0.20), (0.19, 0.875, -0.20)], 0.022, "paint", INK, 12)
    page = Matrix.Translation((-0.02, 0.88, -0.215)) @ Matrix.Rotation(-0.25, 4, "X")
    s.box((-0.105, 0.0, -0.002), (0.105, 0.19, 0.002), "paint", WHITE, 0.0, page)
    for k in range(4):
        s.box((-0.08, 0.05 + 0.03 * k, 0.002), (0.08 - 0.03 * (k % 2), 0.055 + 0.03 * k, 0.003), "paint", DARK, 0.0, page, segments=1)
    for k, (colour, w) in enumerate(((BLUE, 0.22), (CLAY, 0.20), (CREAM, 0.18))):
        s.box((0.36, 0.76 + 0.024 * k, -0.40), (0.36 + w, 0.783 + 0.024 * k, -0.24), "paint", colour, 0.003)
    s.lathe([(0.030, 0.76), (0.036, 0.765), (0.036, 0.84), (0.030, 0.84), (0.030, 0.78), (0.0, 0.78)], "gloss", MUSTARD, (-0.50, 0, -0.10), 14)
    s.box((-0.58, 0.76, -0.40), (-0.37, 0.785, -0.24), "paint", WHITE, 0.002)
    # Its chair.
    s.cushion((0, 0.440, 0.26), (0.40, 0.045, 0.38), "wood", BIRCH, 6.0, 5)
    for sx in (-1, 1):
        for z, foot in ((0.10, 0.08), (0.41, 0.46)):
            s.rod([(sx * 0.155, 0.43, z), (sx * 0.185, 0.0, foot)], 0.017, "wood", OAK, 8, 0.012)
        s.rod([(sx * 0.155, 0.44, 0.42), (sx * 0.175, 0.80, 0.485)], 0.013, "wood", OAK, 8, 0.011)
    s.cushion((0, 0.755, 0.478), (0.40, 0.16, 0.028), "wood", BIRCH, 5.0, 5)
    return s


def bath():
    s = Shape("bath")
    long = 2.12  # an oval tub, so many times longer than wide
    s.lathe([(0.0, 0.10), (0.26, 0.10), (0.35, 0.18), (0.40, 0.38), (0.415, 0.545), (0.440, 0.560), (0.446, 0.580), (0.436, 0.598), (0.405, 0.600), (0.385, 0.575), (0.365, 0.38), (0.31, 0.22), (0.20, 0.17), (0.0, 0.165)], "gloss", WHITE, sides=40, squash=long)
    for sx in (-1, 1):
        for sz in (-1, 1):
            s.rod([(sx * 0.21, 0.15, sz * 0.62), (sx * 0.27, 0.07, sz * 0.66), (sx * 0.26, 0.0, sz * 0.67)], 0.030, "metal", BRASS, 9, 0.022)
    for sx in (-1, 1):
        s.rod([(sx * 0.07, 0.0, 0.955), (sx * 0.07, 0.68, 0.955), (sx * 0.05, 0.715, 0.93)], 0.012, "metal", BRASS, 8)
        s.rod([(sx * 0.07 - 0.03, 0.69, 0.957), (sx * 0.07 + 0.03, 0.69, 0.957)], 0.009, "metal", BRASS, 6)
    s.rod([(-0.06, 0.70, 0.945), (0.06, 0.70, 0.945)], 0.014, "metal", BRASS, 8)
    s.rod([(0, 0.70, 0.945), (0, 0.74, 0.92), (0, 0.735, 0.86), (0, 0.69, 0.84)], 0.013, "metal", BRASS, 9)
    # A towel over the rim.
    s.cushion((0.425, 0.49, 0.30), (0.055, 0.25, 0.32), "cloth", SAGE, 6.0, 4)
    return s


def bath_used():
    """Water and foam, as long as somebody is in it: up to the chin."""
    s = Shape("bath.used", ground=False)
    s.lathe([(0.385, 0.53), (0.385, 0.545), (0.0, 0.545)], "gloss", (176, 210, 212), sides=32, squash=2.12)
    s.lathe([(0.374, 0.545), (0.372, 0.62), (0.335, 0.672), (0.20, 0.692), (0.0, 0.695)], "plaster", WHITE, (0, 0, 0.16), 28, squash=1.72)
    for k in range(64):
        r = lambda what: C["rnd"]("foam", k, what)
        turn, far = 2.4 * k, math.sqrt((k + 0.5) / 64)
        x, z = 0.345 * far * math.sin(turn), 0.16 + 0.60 * far * math.cos(turn)
        size = 0.07 + 0.13 * r("s") ** 2
        s.ball((x, 0.690 - 0.06 * far ** 4, z), (size, size * 0.62, size), "plaster", WHITE, 1)
    return s


def tiled_stove():
    s = Shape("stove.tiled")
    s.box((-0.46, 0.0, -0.48), (0.46, 0.08, 0.40), "plaster", CREAM, 0.010)
    s.box((-0.43, 0.08, -0.47), (0.43, 0.30, 0.36), "plaster", CREAM, 0.012)
    s.box((-0.46, 0.29, -0.48), (0.46, 0.34, 0.39), "gloss", TEAL, 0.014, segments=3)
    s.box((-0.37, 0.33, -0.46), (0.37, 1.28, 0.27), "plaster", LINEN, 0.010)
    s.box((-0.41, 1.27, -0.47), (0.41, 1.33, 0.31), "gloss", TEAL, 0.016, segments=3)
    s.box((-0.29, 1.32, -0.46), (0.29, 1.80, 0.17), "plaster", LINEN, 0.010)
    s.box((-0.33, 1.79, -0.47), (0.33, 1.86, 0.21), "gloss", TEAL, 0.018, segments=3)

    def tiles(x0, x1, y0, y1, z, across, rows, hole=None, side=None):
        w, h = (x1 - x0) / across, (y1 - y0) / rows
        for i in range(across):
            for k in range(rows):
                a, b = x0 + i * w, y0 + k * h
                if hole and a + w > hole[0] and a < hole[1] and b + h > hole[2] and b < hole[3]:
                    continue
                tone = 0.94 + 0.12 * C["rnd"]("stove", i, k, z, side or 0)
                colour = tuple(min(255, int(c * tone)) for c in SAGE)
                lo, hi = (a + 0.006, b + 0.006, z), (a + w - 0.006, b + h - 0.006, z + 0.014)
                turn = None if side is None else Matrix.Rotation(side * math.pi / 2, 4, "Y")
                s.box(lo, hi, "gloss", colour, 0.006, turn, segments=1)
    tiles(-0.37, 0.37, 0.34, 1.27, 0.265, 4, 5, (-0.185, 0.185, 0.34, 0.70))
    tiles(-0.29, 0.29, 1.33, 1.79, 0.165, 3, 2)
    for side in (-1, 1):
        # Its own x runs along the depth here.
        low, high = (-0.27, 0.46) if side == 1 else (-0.46, 0.27)
        tiles(low, high, 0.34, 1.27, 0.365, 4, 5, side=side)
        low, high = (-0.17, 0.46) if side == 1 else (-0.46, 0.17)
        tiles(low, high, 1.33, 1.79, 0.285, 3, 2, side=side)
    # The fire behind its door.
    s.box((-0.185, 0.36, 0.25), (0.185, 0.705, 0.290), "metal", DARK, 0.010)
    s.box((-0.140, 0.42, 0.284), (0.140, 0.655, 0.296), "glow", (255, 176, 92), 0.004, even=True)
    for x in (-0.07, 0.0, 0.07):
        s.box((x - 0.005, 0.42, 0.294), (x + 0.005, 0.655, 0.303), "metal", DARK, 0.002, segments=1)
    s.rod([(0.163, 0.50, 0.292), (0.163, 0.50, 0.318), (0.163, 0.57, 0.318)], 0.007, "metal", BRASS, 7)
    for k in range(5):
        s.rod([(-0.40 + 0.055 * (k % 3) + 0.03 * (k // 3), 0.37 + 0.05 * (k // 3), 0.29), (-0.40 + 0.055 * (k % 3) + 0.03 * (k // 3), 0.37 + 0.05 * (k // 3), 0.375)], 0.026, "wood", WALNUT if k % 2 else OAK, 8)
    return s


# ---------------------------------------------------------------- what grows

def vegetable_bed():
    s = Shape("vegetable-bed")
    for z in (-0.46, 0.44):
        s.box((-0.97, 0.0, z - 0.012), (0.97, 0.24, z + 0.014), "wood", OAK, 0.006)
    for x in (-0.96, 0.96):
        s.box((x - 0.014, 0.0, -0.45), (x + 0.014, 0.24, 0.44), "wood", OAK, 0.006)
        for z in (-0.43, 0.41):
            s.box((x * 0.965 - 0.025, 0.0, z - 0.025), (x * 0.965 + 0.025, 0.29, z + 0.025), "wood", WALNUT, 0.006)
    s.sheet((-0.95, 0.185, 0.43), (1.90, 0, 0), (0, 0, -0.87), "plaster", EARTH, cuts=5)
    # Raked into three rows.
    for z in (-0.28, 0.0, 0.27):
        s.cushion((0, 0.185, z), (1.84, 0.075, 0.19), "plaster", EARTH, 3.0, 7, shape=lambda p, z=z: (p.x, p.y * (1 + 0.35 * (C["rnd"]("clod", round(p.x, 2), round(p.z, 2), z) - 0.5)), p.z))
    return s


ROWS = (-0.28, 0.0, 0.27)


def bed_sown():
    s = Shape("vegetable-bed.sown", ground=False)
    for row, z in enumerate(ROWS):
        s.box((-0.90, 0.20, z - 0.006), (-0.888, 0.36, z + 0.006), "wood", BIRCH, 0.002, segments=1)
        s.box((-0.925, 0.32, z - 0.004), (-0.863, 0.38, z + 0.008), "paint", (CLAY, MUSTARD, SAGE)[row], 0.004)
        for k in range(12):
            s.ball((-0.76 + 0.145 * k, 0.224, z + 0.015 * (C["rnd"]("seed", row, k) - 0.5)), (0.035, 0.016, 0.035), "plaster", (64, 46, 34), 1)
    return s


def bed_young():
    s = Shape("vegetable-bed.young", ground=False)
    for row, z in enumerate(ROWS):
        for k in range(9):
            x = -0.80 + 0.20 * k
            for i in range(5):
                turn = 2.4 * i + k + row
                rise = 1.5 if row != 1 else 0.9
                s.leaf((x, 0.215, z), (math.sin(turn), rise, math.cos(turn)), (0, 1, 0.01), 0.095 + 0.03 * C["rnd"]("young", row, k, i), 0.040, LEAF if (i + row) % 2 else (124, 164, 82), droop=0.3)
    return s


def bed_ripe():
    s = Shape("vegetable-bed.ripe", ground=False)
    # Tomatoes on sticks behind, salads in the middle, carrots in front.
    for k in range(5):
        x, z = -0.76 + 0.38 * k, ROWS[0]
        s.rod([(x, 0.20, z), (x, 0.68, z)], 0.008, "wood", BIRCH, 6)
        for i in range(12):
            turn, y = 2.4 * i + k, 0.24 + 0.036 * i
            s.leaf((x, y, z), (math.sin(turn), 0.35, math.cos(turn)), (0, 1, 0), 0.13, 0.065, LEAF_DARK if i % 3 else LEAF, droop=0.5)
        for i in range(5):
            turn, y = 2.1 * i + 1.7 * k, 0.30 + 0.065 * i
            s.ball((x + 0.065 * math.sin(turn), y, z + 0.065 * math.cos(turn)), (0.050, 0.046, 0.050), "gloss", APPLE if i % 4 else (226, 146, 62), 1)
    for k in range(6):
        x, z = -0.78 + 0.31 * k, ROWS[1]
        colour = (140, 176, 92) if k % 2 else (152, 74, 84)
        for ring, (count, long, rise) in enumerate(((8, 0.13, 0.45), (6, 0.105, 1.1), (4, 0.08, 2.6))):
            for i in range(count):
                turn = math.tau * i / count + ring * 0.5 + k
                s.leaf((x, 0.215, z), (math.sin(turn), rise, math.cos(turn)), (0, 1, 0.01), long, 0.095, tuple(min(255, int(c * (0.92 + 0.08 * ring))) for c in colour), droop=0.25)
    for k in range(11):
        x, z = -0.82 + 0.164 * k, ROWS[2]
        s.lathe([(0.0, 0.19), (0.018, 0.20), (0.020, 0.228), (0.008, 0.236), (0.0, 0.236)], "plaster", (226, 124, 52), (x, 0, z), 8)
        for i in range(5):
            turn = 2.4 * i + k
            s.leaf((x, 0.232, z), (0.6 * math.sin(turn), 1.3, 0.6 * math.cos(turn)), (math.sin(turn), 0, math.cos(turn)), 0.17, 0.028, LEAF, droop=0.35)
    return s


CROWNS = [((0.0, 1.98, 0.0), 0.95), ((0.34, 1.66, 0.12), 0.74), ((-0.35, 1.70, 0.14), 0.74), ((0.05, 1.62, -0.34), 0.72), ((0.0, 1.62, 0.34), 0.66)]


def on_crowns(count, key):
    """Points on the outside of the apple tree's crown, and the way out from there."""
    for k, (at, size) in enumerate(CROWNS):
        for i in range(count):
            y = 1 - 1.7 * (i + 0.5) / count
            turn, flat = 2.4 * i + k, math.sqrt(max(0, 1 - y * y))
            out = Vector((math.sin(turn) * flat, y, math.cos(turn) * flat))
            point = Vector(at) + Vector((out.x, out.y * 0.88, out.z)) * size * 0.5
            inside = any((point - Vector(other)).length < its * 0.44 for other, its in CROWNS if other != at)
            if not inside:
                yield k, i, point, out


def apple_tree():
    s = Shape("apple-tree")
    s.rod([(0, 0, 0), (0.03, 0.45, 0.02), (-0.02, 0.95, 0.0), (0.02, 1.5, 0.02)], 0.085, "wood", WALNUT, 9, 0.045)
    for at, size in CROWNS:
        s.rod([(0.0, 0.95, 0.0), Vector(at) * 0.55 + Vector((0, 0.45, 0)), at], 0.035, "wood", WALNUT, 6, 0.014)
    for k, (at, size) in enumerate(CROWNS):
        s.ball(at, (size * 0.93, size * 0.82, size * 0.93), "leaf", LEAF_DARK, 2, 0.16, k)
    for k, i, point, out in on_crowns(46, "leaf"):
        r = lambda what: C["rnd"]("apple", k, i, what)
        s.leaf(point - out * 0.03, out + Vector((r("a") - 0.5, r("b") - 0.5, r("c") - 0.5)) * 1.2, (0, 1, 0.01), 0.17, 0.095, (LEAF, (112, 150, 84), (86, 124, 70))[int(r("t") * 3)])
    # A ring of earth round the trunk.
    s.lathe([(0.34, 0.0), (0.30, 0.020), (0.0, 0.028)], "plaster", EARTH, sides=20)
    return s


def apple_young():
    s = Shape("apple-tree.young", ground=False)
    for k, i, point, out in on_crowns(15, "blossom"):
        at = point + out * 0.045
        for j in range(3):
            turn = 2.1 * j + i
            side = Vector((math.sin(turn), 0.3 * math.cos(turn * 2), math.cos(turn))) * 0.035
            s.ball(at + side, (0.048, 0.032, 0.048), "paint", (250, 232, 228) if j else (240, 192, 190), 1)
    return s


def apple_ripe():
    s = Shape("apple-tree.ripe", ground=False)
    for k, i, point, out in on_crowns(10, "apples"):
        at = point + out * 0.03 + Vector((0, -0.045, 0))
        s.ball(at, (0.082, 0.076, 0.082), "gloss", APPLE if (i + k) % 3 else (206, 96, 58), 1)
        s.rod([at + Vector((0, 0.03, 0)), at + Vector((0.004, 0.065, 0))], 0.004, "wood", WALNUT, 4)
    for x, z in ((0.28, 0.40), (-0.36, 0.22), (0.10, -0.42)):
        s.ball((x, 0.036, z), (0.078, 0.072, 0.078), "gloss", APPLE, 1)
    return s


def garden_bench():
    s = Shape("bench.garden")
    for x in (-0.62, 0.62):
        s.rod([(x, 0.43, 0.17), (x * 1.02, 0.0, 0.20)], 0.022, "wood", OAK, 9, 0.018)
        s.rod([(x * 1.02, 0.0, -0.24), (x, 0.43, -0.20), (x, 0.84, -0.275)], 0.022, "wood", OAK, 9, 0.018)
        s.box((x - 0.022, 0.39, -0.21), (x + 0.022, 0.43, 0.20), "wood", OAK, 0.006)
        s.rod([(x, 0.62, -0.235), (x, 0.63, 0.16)], 0.019, "wood", OAK, 8)
        s.rod([(x, 0.43, 0.15), (x, 0.63, 0.15)], 0.015, "wood", OAK, 8)
    for k in range(5):
        z = -0.165 + 0.088 * k
        s.box((-0.72, 0.43, z - 0.036), (0.72, 0.452, z + 0.036), "wood", (170, 124, 82), 0.006)
    lean = Matrix.Translation((0, 0.50, -0.198)) @ Matrix.Rotation(-0.18, 4, "X")
    for k in range(3):
        s.box((-0.72, 0.115 * k, -0.011), (0.72, 0.115 * k + 0.085, 0.011), "wood", (170, 124, 82), 0.006, lean)
    return s


# ---------------------------------------------------------------- made at home

def made_stool():
    """Honest work: square, a little heavy, and it does not rock."""
    s = Shape("stool.made")
    s.box((-0.185, 0.425, -0.185), (0.185, 0.46, 0.185), "wood", BIRCH, 0.014, segments=3)
    for sx in (-1, 1):
        for sz in (-1, 1):
            s.rod([(sx * 0.125, 0.43, sz * 0.125), (sx * 0.17, 0.0, sz * 0.17)], 0.021, "wood", OAK, 8, 0.016)
            s.lathe([(0.013, 0.46), (0.013, 0.4615), (0.0, 0.4615)], "wood", WALNUT, (sx * 0.125, 0, sz * 0.125), 10)
    for sz in (-1, 1):
        s.rod([(-0.150, 0.17, sz * 0.150), (0.150, 0.17, sz * 0.150)], 0.010, "wood", OAK, 7)
    s.rod([(0.0, 0.17, -0.150), (0.0, 0.17, 0.150)], 0.010, "wood", OAK, 7)
    return s


def made_shelf():
    s = Shape("shelf.made")
    back = -0.25
    for y in (1.30, 1.56):
        s.box((-0.46, y, back), (0.46, y + 0.024, back + 0.20), "wood", BIRCH, 0.005)
    for x in (-0.40, 0.40):
        slab(s, [(0.0, 0.0), (0.0, 0.42), (0.17, 0.42), (0.17, 0.40), (0.07, 0.20), (0.03, 0.0)], -0.012, 0.012, "wood", OAK, Matrix.Translation((x, 1.18, back)) @ Matrix.Rotation(-math.pi / 2, 4, "Y"))
    books(s, -0.36, -0.06, back + 0.015, back + 0.15, "made-low", (1.324, 0.18))
    s.lathe([(0.03, 0.0), (0.052, 0.04), (0.055, 0.08), (0.026, 0.13), (0.032, 0.15), (0.022, 0.148)], "gloss", BLUE, (0.12, 1.324, back + 0.10), 14)
    s.box((0.22, 1.324, back + 0.04), (0.35, 1.42, back + 0.15), "wood", WALNUT, 0.006)
    s.lathe([(0.040, 0.0), (0.054, 0.075), (0.046, 0.075), (0.0, 0.07)], "plaster", CLAY, (-0.27, 1.584, back + 0.10), 14)
    for k in range(14):
        turn = 2.4 * k
        s.leaf((-0.27, 1.65, back + 0.10), (math.sin(turn), 0.5 + 0.5 * C["rnd"]("made", k), 0.35 + 0.65 * abs(math.cos(turn))), (0, 1, 0.1), 0.11, 0.040, LEAF if k % 3 else LEAF_DARK, droop=0.8)
    books(s, 0.10, 0.30, back + 0.015, back + 0.14, "made-high", (1.584, 0.12))
    return s


def saw():
    s = Shape("prop.saw", ground=False)
    # Its own x runs ahead.
    ahead = Matrix.Rotation(-math.pi / 2, 4, "Y")
    slab(s, [(0.03, -0.055), (0.44, -0.055), (0.44, -0.015), (0.03, 0.045)], -0.0015, 0.0015, "metal", STEEL, ahead)
    slab(s, [(-0.06, -0.05), (0.04, -0.045), (0.045, 0.045), (-0.045, 0.055), (-0.055, 0.04), (-0.02, 0.0)], -0.011, 0.011, "wood", CLAY, ahead)
    return s


def hoe():
    s = Shape("prop.hoe", ground=False)
    s.rod([(0, 0.36, -0.25), (0, -0.96, 0.66)], 0.013, "wood", OAK, 8)
    s.rod([(0, -0.94, 0.645), (0, -0.985, 0.64), (0, -0.99, 0.60)], 0.009, "metal", DARK, 7)
    s.box((-0.085, -1.005, 0.52), (0.085, -0.985, 0.61), "metal", STEEL, 0.003, segments=1)
    return s


PIECES = {
    **{name: (lambda name=name: wall(name)) for name in ("wall.side", "wall.side.low", "wall.door", "wall.door.front", "wall.door.low", "wall.window", "wall.window.tall")},
    **{name: (lambda name=name: cap(name)) for name in ("wall.cap", "wall.cap.low")},
    **{name: (lambda name=name: post(name)) for name in ("wall.post", "wall.post.low")},
    "door": door, "door.leaf": leaf, "door.front": door_front, "door.front.leaf": leaf_front,
    "window": lambda: window("window", 0.95, 2.05, (1.5,)), "window.tall": lambda: window("window.tall", 0.25, 2.15, (0.72, 1.2, 1.68)),
    "floor.boards": boards, "floor.tiles": tiles, "floor.carpet": carpet, "floor.paving": paving,
    "fridge": fridge, "stove": stove, "counter": counter, "sink": sink, "table": table, "table.small": table_small, "chair": chair,
    "sofa": sofa, "armchair": armchair, "coffee-table": coffee_table, "bookshelf": bookshelf, "television": television, "easel": easel, "plant": plant,
    "bed.single": lambda: bed("bed.single", 0.5, (0.0,), SAGE, LINEN), "bed.double": lambda: bed("bed.double", 0.75, (-0.36, 0.36), CLAY, LINEN),
    "shower": shower, "toilet": toilet, "basin": basin, "lamp.floor": lamp_floor, "lamp.wall": lamp_wall, "rug": rug, "rug.picture": rug_picture, "picture": picture,
    "piano": piano, "guitar": guitar, "guitar.idle": guitar_idle, "game-table": game_table, "record-player": record_player, "mat": mat, "workbench": workbench, "desk": desk,
    "bath": bath, "bath.used": bath_used, "stove.tiled": tiled_stove, "stool.made": made_stool, "shelf.made": made_shelf,
    "vegetable-bed": vegetable_bed, "vegetable-bed.sown": bed_sown, "vegetable-bed.young": bed_young, "vegetable-bed.ripe": bed_ripe,
    "apple-tree": apple_tree, "apple-tree.young": apple_young, "apple-tree.ripe": apple_ripe, "bench.garden": garden_bench,
    "prop.guitar": held_guitar, "prop.saw": saw, "prop.hoe": hoe,
    "prop.pot": pot, "prop.cake": cake, "prop.plate": helping, "prop.dirty": dirty, "prop.book": book, "prop.brush": brush, "prop.can": can, "prop.groceries": groceries, "prop.snack": snack,
    "garden.lawn": lawn, "garden.tuft": lambda: tufts("garden.tuft", 5, False), "garden.flower": lambda: tufts("garden.flower", 4, True), "garden.street": street, "garden.hedge": hedge, "garden.fence": fence, "garden.tree": tree, "garden.streetlamp": streetlamp,
}


# ---------------------------------------------------------------- the recipe

# What people do with their evenings, and what grows, in a run of its own: beside the rest it is too much for one report of the
# importer's validator, which notes every primitive that has no use for its texture coordinates.
PASTIMES = ("piano", "guitar", "game-table", "record-player", "mat", "workbench", "desk", "bath", "stove", "stool", "shelf", "vegetable-bed", "apple-tree", "bench")


def part_of(name):
    return "pastimes" if name.startswith(PASTIMES) and name != "stove" or name in ("prop.guitar", "prop.saw", "prop.hoe") else "house"


def validate(arguments, inputs):
    if set(arguments) != {"schemaVersion", "part"} or arguments["schemaVersion"] != 1 or arguments["part"] not in ("house", "pastimes"):
        raise ValueError("household-kit arguments must be {schemaVersion: 1, part: 'house' | 'pastimes'}")
    if set(inputs) != {"common"}:
        raise ValueError("household-kit takes exactly the input 'common' (kit_common.py)")


def generate(output_path, arguments, inputs):
    validate(arguments, inputs)
    C.update(inputs.load_source("common"))
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    collection, materials = bpy.context.scene.collection, make_materials()
    names = [name for name in PIECES if part_of(name) == arguments["part"]]
    objects = [PIECES[name]().finish(collection, materials) for name in names]
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.export_scene.gltf(
        filepath=output_path, export_format="GLB", use_selection=True, export_yup=True, export_texcoords=True, export_normals=True, export_tangents=False,
        export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_image_format="AUTO",
        export_animations=False, export_skins=False, export_morph=False, export_cameras=False, export_lights=False, export_extras=False)
    pieces = []
    for name, obj in zip(names, objects):
        obj.data.calc_loop_triangles()
        pieces.append({"name": name, "triangles": len(obj.data.loop_triangles)})
    return {"recipe": RECIPE, "unit": "meter", "axes": "right-handed-y-up", "pieces": pieces, "triangleCount": sum(p["triangles"] for p in pieces)}
