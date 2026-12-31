"""Draws the game's own models as a poster would show them, with Blender's Cycles, for still art. Blender comes as a
Python package, which wants the Python it was built for, 3.13 for 5.2, so the program itself is not needed:

    uv venv --python 3.13 /tmp/blender && uv pip install --python /tmp/blender/bin/python bpy==5.2.6
    cargo run --release --example unit_obj -- <models> t2_heavy_tank t1_medium_tank
    cargo run --release --example unit_obj -- <models>/directorate --faction directorate t3_air_superiority
    /tmp/blender/bin/python tools/blender/key_art.py <models> <picture.png> [<width>] [<samples>]

The shapes are the game's, triangle for triangle; the light, the ground and the paint are not, so a picture from
here is art and is never to be shown as a screenshot. The scene, its units and its camera are written below. At
1920 wide and 40 samples it takes about two minutes on four processor cores.
"""
import math
import pathlib
import random
import sys

import bpy
from mathutils import Vector

models, picture = pathlib.Path(sys.argv[1]), sys.argv[2]
width = int(sys.argv[3]) if len(sys.argv) > 3 else 960
samples = int(sys.argv[4]) if len(sys.argv) > 4 else 24
random.seed(7)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

# Paint: top and side colors, or one, then how metallic and how rough. In linear light, as in shaders.wgsl.
PAINTS = {
    "garrison": {"hull": ((0.34, 0.40, 0.46), (0.075, 0.095, 0.125), 0.5, 0.42), "panel": ((0.40, 0.135, 0.018), None, 0.7, 0.4)},
    "directorate": {"hull": ((0.80, 0.77, 0.70), None, 0.0, 0.22), "panel": ((0.83, 0.52, 0.10), None, 1.0, 0.25)},
}
SHARED = {"metal": ((0.10, 0.105, 0.115), None, 0.9, 0.38), "glass": ((0.01, 0.015, 0.03), None, 0.0, 0.06)}
TEAMS = {"blue": (0.01, 0.13, 0.75), "red": (0.62, 0.02, 0.01)}


def paint(name, top, side, metallic, rough, glow=None):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    if glow:
        shader.inputs["Emission Color"].default_value = (*glow, 1)
        shader.inputs["Emission Strength"].default_value = 14
        return material
    shader.inputs["Metallic"].default_value = metallic
    # Every hard edge rounded, and worn to bare metal where it is.
    rounded = nodes.new("ShaderNodeBevel")
    rounded.samples, rounded.inputs["Radius"].default_value = 4, 0.14
    shape = nodes.new("ShaderNodeNewGeometry")
    turned = nodes.new("ShaderNodeVectorMath")
    turned.operation = "DOT_PRODUCT"
    links.new(rounded.outputs[0], turned.inputs[0])
    links.new(shape.outputs["Normal"], turned.inputs[1])
    grime = nodes.new("ShaderNodeTexNoise")
    grime.inputs["Scale"].default_value, grime.inputs["Detail"].default_value = 0.55, 8
    place = nodes.new("ShaderNodeTexCoord")
    links.new(place.outputs["Object"], grime.inputs["Vector"])
    color = nodes.new("ShaderNodeMix")
    color.data_type = "RGBA"
    color.inputs["A"].default_value, color.inputs["B"].default_value = (*(side or top), 1), (*top, 1)
    up = nodes.new("ShaderNodeSeparateXYZ")
    links.new(shape.outputs["Normal"], up.inputs[0])
    links.new(up.outputs["Z"], color.inputs["Factor"])
    soiled = nodes.new("ShaderNodeMix")
    soiled.data_type, soiled.blend_type = "RGBA", "MULTIPLY"
    soiled.inputs["Factor"].default_value = 0.55
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.32, (0.35, 0.32, 0.28, 1)
    ramp.color_ramp.elements[1].position = 0.6
    links.new(grime.outputs["Fac"], ramp.inputs[0])
    links.new(color.outputs["Result"], soiled.inputs["A"])
    links.new(ramp.outputs[0], soiled.inputs["B"])
    worn = nodes.new("ShaderNodeMix")
    worn.data_type = "RGBA"
    worn.inputs["B"].default_value = (0.55, 0.55, 0.56, 1)
    edge = nodes.new("ShaderNodeMapRange")
    edge.inputs["From Min"].default_value, edge.inputs["From Max"].default_value = 0.985, 0.90
    edge.inputs["To Max"].default_value = 0.6
    links.new(turned.outputs["Value"], edge.inputs["Value"])
    links.new(edge.outputs[0], worn.inputs["Factor"])
    links.new(soiled.outputs["Result"], worn.inputs["A"])
    links.new(worn.outputs["Result"], shader.inputs["Base Color"])
    links.new(rounded.outputs[0], shader.inputs["Normal"])
    uneven = nodes.new("ShaderNodeMapRange")
    uneven.inputs["To Min"].default_value, uneven.inputs["To Max"].default_value = rough + 0.2, rough - 0.08
    links.new(grime.outputs["Fac"], uneven.inputs["Value"])
    links.new(uneven.outputs[0], shader.inputs["Roughness"])
    return material


paints = {}
for faction, own in PAINTS.items():
    for name, of in {**own, **SHARED}.items():
        paints[faction, None, name] = paint(f"{faction} {name}", *of)
    for team, color in TEAMS.items():
        paints[faction, team, "trim"] = paint(f"{faction} {team}", color, None, 0.0, 0.4)
    paints[faction, None, "glow"] = paint(f"{faction} glow", (1, 1, 1), None, 0, 0, glow=(1.0, 0.55, 0.2) if faction == "garrison" else (0.5, 0.8, 1.0))
loaded = {}


def unit(key, faction, team, at, turn=0.0, bank=0.0, climb=0.0):
    if key not in loaded:
        folder = models if faction == "garrison" else models / faction
        bpy.ops.wm.obj_import(filepath=str(folder / f"{key}.obj"), forward_axis="Y", up_axis="Z")
        first = bpy.context.selected_objects[0]
        loaded[key] = first.data
        bpy.data.objects.remove(first)
    mesh = loaded[key].copy()
    for index, slot in enumerate(mesh.materials):
        kind = slot.name.split(".")[0]
        mesh.materials[index] = paints.get((faction, team, kind)) or paints[faction, None, kind]
    one = bpy.data.objects.new(key, mesh)
    low = min(at.co.z for at in mesh.vertices)
    one.location = (at[0], at[1], at[2] - (low if at[2] == 0 else 0))
    one.rotation_euler = (climb, bank, math.radians(turn))
    scene.collection.objects.link(one)
    return one


# A column of tanks coming out of the haze, and fighters over it.
for column, row in [(0, 0), (-1, 1), (1, 1), (0, 2), (-2, 2), (2, 2), (-1, 3), (1, 3), (-3, 3), (3, 3), (0, 4), (-2, 4), (2, 4)]:
    unit("t2_heavy_tank" if row % 2 == 0 else "t1_medium_tank", "garrison", "blue", (column * 34 + random.uniform(-3, 3), row * 40 + random.uniform(-4, 4), 0), 180 + random.uniform(-7, 7) - 24)
for x, y, z in [(6, 70, 52), (52, 130, 70), (-52, 150, 78)]:
    unit("t3_air_superiority", "directorate", "blue", (x, y, z), 152, bank=0.55, climb=-0.1)

# The ground: rolling earth with stones on it.
bpy.ops.mesh.primitive_grid_add(x_subdivisions=260, y_subdivisions=260, size=2400, location=(0, 700, -0.4))
ground = bpy.context.object
from mathutils import noise
for vertex in ground.data.vertices:
    far = max(0.0, abs(vertex.co.x) - 160) / 400 + max(0.0, vertex.co.y - (-700 + 240)) / 900
    vertex.co.z += noise.fractal(vertex.co * 0.006, 1.0, 2.0, 5) * 46 * min(far, 1.3) + noise.fractal(vertex.co * 0.05, 1.0, 2.0, 3) * 0.7
earth = bpy.data.materials.new("earth")
earth.use_nodes = True
nodes, links = earth.node_tree.nodes, earth.node_tree.links
broad, fine, ramp, bump, place = nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeValToRGB"), nodes.new("ShaderNodeBump"), nodes.new("ShaderNodeTexCoord")
broad.inputs["Scale"].default_value, broad.inputs["Detail"].default_value = 0.03, 12
fine.inputs["Scale"].default_value, fine.inputs["Detail"].default_value = 0.6, 10
ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.40, (0.13, 0.085, 0.045, 1)
ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.60, (0.10, 0.12, 0.03, 1)
bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.9, 1.6
for texture in (broad, fine):
    links.new(place.outputs["Object"], texture.inputs["Vector"])
links.new(broad.outputs["Fac"], ramp.inputs[0])
links.new(fine.outputs["Fac"], bump.inputs["Height"])
links.new(ramp.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
links.new(bump.outputs[0], nodes["Principled BSDF"].inputs["Normal"])
nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.95
ground.data.materials.append(earth)
ground.data.shade_smooth()

# A low sun behind them to one side, a warm sky, and haze between the ranks.
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle, sun.data.color = 5.5, 0.02, (1.0, 0.72, 0.45)
sun.rotation_euler = (math.radians(62), 0, math.radians(-62))
scene.collection.objects.link(sun)
world = scene.world = bpy.data.worlds.new("sky")
world.use_nodes = True
nodes, links = world.node_tree.nodes, world.node_tree.links
place, split, ramp = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeSeparateXYZ"), nodes.new("ShaderNodeValToRGB")
ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.0, (0.95, 0.55, 0.28, 1)
ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.45, (0.10, 0.20, 0.42, 1)
ramp.color_ramp.elements.new(0.12).color = (0.62, 0.50, 0.45, 1)
links.new(place.outputs["Generated"], split.inputs[0])
links.new(split.outputs["Z"], ramp.inputs[0])
links.new(ramp.outputs[0], nodes["Background"].inputs[0])
nodes["Background"].inputs[1].default_value = 0.9

# Haze: everything fades towards the sky's color with its distance.
for material in bpy.data.materials:
    if not material.use_nodes or "Principled BSDF" not in material.node_tree.nodes:
        continue
    nodes, links = material.node_tree.nodes, material.node_tree.links
    seen, far, mix, air = nodes.new("ShaderNodeCameraData"), nodes.new("ShaderNodeMapRange"), nodes.new("ShaderNodeMixShader"), nodes.new("ShaderNodeEmission")
    far.inputs["From Min"].default_value, far.inputs["From Max"].default_value, far.inputs["To Max"].default_value = 70, 900, 0.9
    air.inputs[0].default_value, air.inputs[1].default_value = (0.80, 0.52, 0.34, 1), 0.75
    links.new(seen.outputs["View Distance"], far.inputs["Value"])
    links.new(far.outputs[0], mix.inputs[0])
    links.new(nodes["Principled BSDF"].outputs[0], mix.inputs[1])
    links.new(air.outputs[0], mix.inputs[2])
    links.new(mix.outputs[0], nodes["Material Output"].inputs["Surface"])

camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
camera.location = (-31, -78, 23)
camera.rotation_euler = (Vector((3, 40, 20)) - camera.location).to_track_quat("-Z", "Y").to_euler()
camera.data.lens, camera.data.clip_end = 30, 6000
camera.data.dof.use_dof, camera.data.dof.focus_distance, camera.data.dof.aperture_fstop = True, 80, 0.12
scene.collection.objects.link(camera)
scene.camera = camera
scene.render.engine = "CYCLES"
scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = samples, True, 5
scene.render.resolution_x, scene.render.resolution_y = width, width * 9 // 16
scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
scene.render.filepath = picture
bpy.ops.render.render(write_still=True)
