"""Draws a saved model from the game's angle, to look at while making it:

    python tools/blender/preview.py <scene.blend> <picture.png> [<pixels>] [<turn in degrees>]
"""
import math
import sys

import bpy
from mathutils import Vector

scene_file, picture = sys.argv[1:3]
pixels = int(sys.argv[3]) if len(sys.argv) > 3 else 600
turn = math.radians(float(sys.argv[4]) if len(sys.argv) > 4 else 215)
bpy.ops.wm.open_mainfile(filepath=scene_file)
scene = bpy.context.scene
points = [part.matrix_world @ Vector(at) for part in scene.objects if part.type == "MESH" for at in part.bound_box]
low, high = [Vector(pick(at[axis] for at in points) for axis in range(3)) for pick in (min, max)]
middle, reach = (low + high) / 2, (high - low).length
ground = bpy.data.objects.new("ground", bpy.data.meshes.new("ground"))
far = reach * 20
ground.data.from_pydata([(-far, -far, low.z), (far, -far, low.z), (far, far, low.z), (-far, far, low.z)], [], [(0, 1, 2, 3)])
soil = bpy.data.materials.new("ground")
soil.use_nodes = True
soil.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.16, 0.18, 0.09, 1)
ground.data.materials.append(soil)
scene.collection.objects.link(ground)
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 4.0, 0.03
sun.rotation_euler = (math.radians(48), 0, math.radians(120))
scene.collection.objects.link(sun)
scene.world = bpy.data.worlds.new("sky")
scene.world.use_nodes = True
scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.65, 0.8, 1)
scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.7
camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
pitch = math.radians(50)
camera.location = middle + Vector((math.sin(turn) * math.cos(pitch), -math.cos(turn) * math.cos(pitch), math.sin(pitch))) * reach * 2.4
camera.rotation_euler = (middle - camera.location).to_track_quat("-Z", "Y").to_euler()
camera.data.lens = 85
scene.collection.objects.link(camera)
scene.camera = camera
scene.render.engine = "CYCLES"
scene.cycles.samples, scene.cycles.use_denoising = 12, True
scene.render.resolution_x = scene.render.resolution_y = pixels
scene.render.filepath = picture
scene.view_settings.view_transform = "Standard"
bpy.ops.render.render(write_still=True)
