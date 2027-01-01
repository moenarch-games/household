"""Review images of the Household kit (kits/household-kit.md), from the recipes' own GLBs (before the KTX2 pass):

    <blender> -b --factory-startup -P kits/recipes/household_kit_review.py -- <pieces dir> <out dir> [sheet ...]

<pieces dir> is what the build leaves in target/kits/household-kit/pieces, with house, woman, man and child in it. Sheets of pieces show every
piece; sheets of people show each movement at the furniture it is made for, in game colours. The furnished home is
pictured by the game itself. Nothing here is part of a release.
"""
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

# Sheet: pieces, how far apart (m).
PIECES = {
    "kitchen-living": ("fridge,stove,counter,sink,table,table.small,chair,sofa,armchair,coffee-table,bookshelf,television", 2.0),
    "bedroom-bathroom-lamps": ("bed.single,bed.double,shower,toilet,basin,lamp.floor,lamp.wall,rug,rug.picture,picture,easel,plant", 2.3),
    "house": ("wall.side,wall.side.low,wall.post,wall.door,door,door.leaf,door.front,door.front.leaf,window,window.tall,wall.window,floor.boards,floor.tiles,floor.carpet,floor.paving", 2.4),
    "garden": ("garden.tuft,garden.flower,garden.hedge,garden.fence,garden.streetlamp,garden.tree", 4.2),
    "small-things": ("prop.pot,prop.plate,prop.dirty,prop.book,prop.brush,prop.can,prop.groceries,prop.snack", 0.45),
    "pastimes": ("piano,guitar,guitar.idle,game-table,record-player,mat,workbench,desk,stove.tiled,bath,bath.used,stool.made,shelf.made", 2.2),
    "grown": ("vegetable-bed,vegetable-bed.sown,vegetable-bed.young,vegetable-bed.ripe,bench.garden,apple-tree,apple-tree.young,apple-tree.ripe", 2.6),
}


def at(clip, share=0.0, thing=None, where=(0, 0), turn=0, prop=None, up=0.0):
    return dict(clip=clip, share=share, thing=thing, where=where, turn=turn, prop=prop, up=up)


# Sheet: figure, hair, top, legs, poses. Furniture is placed relative to the person, as the descriptor's places have it.
PEOPLE = {
    "people-work": ("woman", "hair.bun", "top.jumper", "legs.jeans", [
        at("reach", 0.5, "fridge", (0, 0.55), 180), at("chop", 0.1, "counter", (0.25, 0.52), 180), at("stir", 0.2, "stove", (0, 0.52), 180, "pot"),
        at("rinse", 0.2, "sink", (0.2, 0.52), 180), at("paint", 0.3, "easel", (0, 0.6), 180, "brush"), at("water", 0.2, "plant", (0, 0.5), 180, "can")]),
    "people-rest": ("man", "hair.short", "top.tee", "legs.chinos", [
        at("sit", 0, "armchair", (0, -0.04), 0, None, -0.03), at("sit-eat", 0.25, "chair", (0, -0.02), 0, "plate", 0.01), at("sit-read", 0, "chair", (0, -0.02), 0, "book", 0.01),
        at("sit-snack", 0.3, "sofa", (0.42, -0.06), 0, "snack", -0.02), at("sleep", 0, "bed.double", (-0.36, 0), 0, None, 0.54)]),
    "people-stand": ("woman", "hair.curls", "top.shirt", "legs.chinos", [
        at("stand"), at("walk", 0.2), at("walk-carry", 0.6, prop="plate"), at("carry", prop="groceries"), at("stand-eat", 0.25, prop="plate"), at("stand-snack", 0.3, prop="snack"),
        at("stand-read", prop="book"), at("shower", 0.3, "shower")]),
    "people-together": ("man", "hair.curls", "top.shirt", "legs.jeans", [at("listen"), at("talk", 0.4), at("laugh", 0.4), at("quarrel", 0.4)]),
    "people-pastimes": ("man", "hair.short", "top.shirt", "legs.jeans", [
        at("sit-keys", 0.1, "piano", (0, 0.22), 180, None, 0.02), at("sit-keys", 0.6, "desk", (0, 0.26), 180, None, 0.01), at("sit-game", 0.7, "game-table", (0, 0.52), 180, None, 0.01),
        at("saw", 0.1, "workbench", (0, 0.52), 180, "saw"), at("dig", 0.0, "vegetable-bed", (0.5, 0.72), 180, "hoe"), at("dig", 0.3, "vegetable-bed", (0.5, 0.72), 180, "hoe")]),
    "people-music": ("woman", "hair.curls", "top.tee", "legs.chinos", [
        at("strum", 0.1, "chair", (0, -0.02), 0, "guitar", 0.01), at("strum", 0.7, "stool.made", (0, 0), 0, "guitar", 0.01), at("dance", 0.25), at("dance", 0.75),
        at("bathe", 0.0, "bath", up=0.22), at("stretch", 0.05, "mat"), at("stretch", 0.3, "mat"), at("stretch", 0.55, "mat")]),
    "child-rest": ("child", "hair.bob", "top.raglan", "legs.shorts", [
        at("sit", 0.5, "sofa", (0.42, -0.06), 0, None, -0.02),
        at("sit", 0, "armchair", (0, -0.04), 0, None, -0.03), at("sit-eat", 0.25, "chair", (0, -0.02), 0, "plate", 0.01), at("sit-read", 0, "chair", (0, -0.02), 0, "book", 0.01),
        at("sit-keys", 0.6, "desk", (0, 0.26), 180, None, 0.01), at("sit-game", 0.7, "game-table", (0, 0.52), 180, None, 0.01), at("sleep", 0, "bed.single", (0, 0), 0, None, 0.54)]),
    "child-stand": ("child", "hair.curls", "top.tee", "legs.shorts", [
        at("stand"), at("walk", 0.2), at("walk-carry", 0.6, prop="plate"), at("stand-snack", 0.3, prop="snack"), at("stand-read", prop="book"), at("talk", 0.4), at("laugh", 0.4), at("dance", 0.25), at("stretch", 0.05)]),
    "child-things": ("child", "hair.short", "top.jumper", "legs.jeans", [
        at("reach", 0.5, "fridge", (0, 0.55), 180), at("rinse", 0.2, "basin", (0, 0.45), 180), at("paint", 0.3, "easel", (0, 0.6), 180, "brush"), at("water", 0.2, "plant", (0, 0.5), 180, "can"),
        at("strum", 0.1, "chair", (0, -0.02), 0, "guitar", 0.01), at("bathe", 0.0, "bath", up=0.22)]),
    "people-wireframe": ("woman", "hair.bun", "top.tee", "legs.jeans", [at("stand"), at("walk", 0.2), at("reach", 0.5)]),
}
TINT = {"skin": (0.72, 0.44, 0.29), "hair": (0.09, 0.035, 0.02), "top": (0.55, 0.17, 0.07), "legs": (0.05, 0.085, 0.16), "feet": (0.8, 0.75, 0.65)}


def material(name, colour):
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    surface = made.node_tree.nodes["Principled BSDF"]
    surface.inputs["Base Color"].default_value = (*colour, 1)
    return made


def load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    return [o for o in bpy.data.objects if o not in before]


def tint(thing, colour):
    """Multiplies the vertex colour, as the game does."""
    made = thing.data.materials[0].copy()
    tree = made.node_tree
    surface = next(node for node in tree.nodes if node.type == "BSDF_PRINCIPLED")
    vertex, mix = tree.nodes.new("ShaderNodeVertexColor"), tree.nodes.new("ShaderNodeMix")
    vertex.layer_name = thing.data.color_attributes[0].name
    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
    mix.inputs[0].default_value = 1
    mix.inputs[7].default_value = (*colour, 1)
    tree.links.new(vertex.outputs[0], mix.inputs[6])
    tree.links.new(mix.outputs[2], surface.inputs["Base Color"])
    thing.data.materials[0] = made


def stage(middle, yaw, pitch, scale, size, out):
    scene = bpy.context.scene
    bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0, -0.03))
    bpy.context.object.data.materials.append(material("ground", (0.42, 0.38, 0.33)))
    world = scene.world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.75, 0.85, 1, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.65
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle, sun.color = 3.1, 0.05, (1, 0.92, 0.8)
    lamp = bpy.data.objects.new("sun", sun)
    lamp.rotation_euler = (0.75, 0.15, 0.7)
    scene.collection.objects.link(lamp)
    lens = bpy.data.cameras.new("camera")
    lens.type, lens.ortho_scale, lens.clip_end = "ORTHO", scale, 200
    camera = scene.camera = bpy.data.objects.new("camera", lens)
    scene.collection.objects.link(camera)
    yaw, pitch = math.radians(yaw), math.radians(pitch)
    away = Vector((math.sin(yaw) * math.cos(pitch), -math.cos(yaw) * math.cos(pitch), math.sin(pitch)))
    camera.location = Vector(middle) + away * 60
    camera.rotation_euler = (-away).to_track_quat("-Z", "Y").to_euler()
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising = 20, True
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.view_settings.view_transform = "AgX"
    scene.render.image_settings.file_format = "JPEG"
    scene.render.image_settings.quality = 85
    scene.render.filepath = out
    bpy.ops.render.render(write_still=True)


def pieces(folder, names, space, out):
    names = names.split(",")
    house = {o.name: o for part in ("house", "pastimes") for o in load(os.path.join(folder, part, "household.glb"))}
    for name, thing in house.items():
        if name not in names:
            bpy.data.objects.remove(thing)
    across = math.ceil(math.sqrt(len(names) * 1.5))
    down = math.ceil(len(names) / across)
    for k, name in enumerate(names):
        house[name].location = (k % across * space, k // across * -space, 0)
    high = down * space * math.sin(math.radians(35)) + 2.0 * math.cos(math.radians(35)) * min(1, space)
    if "garden.tree" in names:
        high += 3
    stage(((across - 1) * space / 2, -(down - 1) * space / 2, 0.45 * min(1, space)), 25, 35, max(across * space, high * 1.5), (1350, 900), out)


def people(folder, figure, hair, top, legs, poses, wire, out):
    scene = bpy.context.scene
    house = {o.name: o for part in ("house", "pastimes") for o in load(os.path.join(folder, part, "household.glb"))}
    for thing in house.values():
        scene.collection.objects.unlink(thing)
    wears = {"skin", "face", hair, top, legs, "feet.shoes"} | {top + ".skin", legs + ".skin"}
    gap = 2.0 if any(pose["thing"] for pose in poses) else 1.1
    # In a row across the picture, from wherever it is taken.
    yaw = -50 if any(pose["turn"] for pose in poses) else 25
    row = Vector((math.cos(math.radians(yaw)), math.sin(math.radians(yaw)), 0)) * gap
    for k, pose in enumerate(poses):
        new = load(os.path.join(folder, figure, "household.glb"))
        rig = next(o for o in new if o.type == "ARMATURE")
        count = 0
        for thing in [o for o in new if o.type == "MESH"]:
            piece = thing.name.split(".", 2)[2] if thing.name.startswith("person.") else ""
            if piece[-4:-3] == "." and piece[-3:].isdigit():
                piece = piece[:-4]
            if piece not in wears:
                bpy.data.objects.remove(thing)
                continue
            if piece != "face":
                tint(thing, TINT["skin" if piece.endswith("skin") else piece.split(".")[0]])
            count += len(thing.data.polygons)
            if wire:
                thing.data.materials.append(material("wire", (0.02, 0.02, 0.02)))
                lines = thing.modifiers.new("wire", "WIREFRAME")
                lines.thickness, lines.use_replace, lines.material_offset = 0.0012, False, 1
        # The pose alone, without the movement it is taken from.
        for track in rig.animation_data.nla_tracks:
            track.mute = track.name.split(".")[0] != pose["clip"]
            if not track.mute:
                strip = track.strips[0]
                frame = strip.frame_start + (strip.frame_end - strip.frame_start) * pose["share"]
        rig.animation_data.action = None
        scene.frame_set(int(frame), subframe=frame % 1)
        bpy.context.view_layer.update()
        held = {bone.name: bone.matrix.copy() for bone in rig.pose.bones}
        rig.animation_data_clear()
        for bone in rig.pose.bones:
            bone.matrix = held[bone.name]
            bpy.context.view_layer.update()
        rig.location = row * k + Vector((0, 0, pose["up"]))
        bpy.context.view_layer.update()
        if pose["thing"]:
            thing = house[pose["thing"]].copy()
            scene.collection.objects.link(thing)
            x, z = pose["where"]
            thing.rotation_mode = "XYZ"
            thing.location, thing.rotation_euler = row * k + Vector((x, -z, 0)), (0, 0, math.radians(pose["turn"]))
        if pose["prop"]:
            thing = house["prop." + pose["prop"]].copy()
            scene.collection.objects.link(thing)
            thing.rotation_mode = "QUATERNION"
            thing.matrix_world = rig.matrix_world @ held["hold"] @ Matrix.Rotation(math.radians(-90), 4, "X")
        print(figure, pose["clip"], count, "triangles")
    scale = len(poses) * gap + 0.4
    middle = row * ((len(poses) - 1) / 2) + Vector((0, 0, 0.88))
    stage(middle, yaw, 22, scale, (1500, min(1000, int(1500 * 2.7 / scale))), out)


def main():
    folder, out, *only = sys.argv[sys.argv.index("--") + 1:]
    os.makedirs(out, exist_ok=True)
    for sheet in only or [*PIECES, *PEOPLE]:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        path = os.path.abspath(os.path.join(out, sheet + ".jpg"))
        if sheet in PIECES:
            pieces(folder, *PIECES[sheet], path)
        else:
            people(folder, *PEOPLE[sheet], sheet == "people-wireframe", path)


main()
