"""The Survey Directorate's Air Superiority Fighter, made in Blender:

    python tools/blender/air_superiority.py [<scene.blend>]

Writes assets/models/survey_air_superiority.model, and the scene if asked. One smooth skin from nose to
wingtip: a rough cage of a few dozen faces, rounded by subdivision, then cut and thinned to the budget.
"""
import math
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import bpy
from kit import apply, box, cut, export, lathe, mirrored, muzzle, paint, shape, solid, start

BOX = (24.0, 28.0, 12.0)
MODELS = pathlib.Path(__file__).parents[2] / "assets" / "models"
Z = 6.0

start()
plane = shape("SurveyAirSuperiority")

# Sections from nose to tail: `y`, and then the skin from the spine out to the edge, `[x, top, bottom]`.
sections = [
    (13.8, [(0.0, 0.12, -0.12), (0.12, 0.10, -0.10), (0.22, 0.05, -0.05), (0.30, 0.02, -0.02), (0.36, 0.0, 0.0)]),
    (10.5, [(0.0, 1.05, -0.75), (0.55, 0.90, -0.65), (1.00, 0.40, -0.35), (1.35, 0.10, -0.12), (1.60, 0.0, 0.0)]),
    (6.0, [(0.0, 1.75, -1.10), (0.95, 1.45, -1.05), (1.80, 0.60, -0.70), (2.60, 0.20, -0.25), (3.60, 0.0, 0.0)]),
    (1.5, [(0.0, 1.80, -1.20), (1.15, 1.60, -1.20), (2.40, 0.95, -0.95), (4.20, 0.35, -0.35), (6.00, 0.0, 0.0)]),
    (-3.5, [(0.0, 1.60, -1.20), (1.30, 1.45, -1.20), (2.90, 0.95, -0.90), (6.60, 0.32, -0.28), (10.40, 0.0, 0.0)]),
    (-7.5, [(0.0, 1.30, -1.05), (1.30, 1.20, -1.05), (2.90, 0.80, -0.75), (8.20, 0.24, -0.20), (13.60, 0.0, 0.0)]),
    (-10.4, [(0.0, 0.95, -0.80), (1.25, 0.90, -0.80), (2.70, 0.55, -0.50), (8.00, 0.14, -0.12), (13.60, 0.0, 0.0)]),
    (-12.2, [(0.0, 0.70, -0.55), (1.10, 0.65, -0.55), (2.30, 0.35, -0.32), (5.20, 0.06, -0.06), (8.40, 0.0, 0.0)]),
]
verts, faces = [], []
for y, profile in sections:
    ring = [(x, y, Z + top) for x, top, _ in profile] + [(x, y, Z + bottom) for x, _, bottom in profile[-2::-1]]
    ring += [(-x, y, z) for x, y, z in ring[-2:0:-1]]
    verts += ring
count = len(verts) // len(sections)
for row in range(len(sections) - 1):
    faces += [(row * count + at, row * count + (at + 1) % count, (row + 1) * count + (at + 1) % count, (row + 1) * count + at) for at in range(count)]
faces += [tuple(range(count)), tuple((len(sections) - 1) * count + at for at in range(count))]
skin = solid("skin", verts, faces)
smooth = skin.modifiers.new("smooth", "SUBSURF")
smooth.levels = 2
apply(skin)

# Thinned to what the budget allows, most where the skin is flattest, before it is cut, so that
# the cuts stay clean.
thin = skin.modifiers.new("thin", "DECIMATE")
thin.ratio, thin.use_symmetry, thin.symmetry_axis = 0.24, True, "X"
apply(skin)

# Cut into the skin: two intakes under the shoulders, the engine's mouth, and a bay for each gun.
for x in (-1.75, 1.75):
    cut(skin, lathe("intake", [(2.6, 0.7), (6.4, 0.8)], 12, at=(x, 0, Z + 0.9), material="metal"))
cut(skin, lathe("nozzle", [(-13.5, 1.0), (-10.6, 0.75)], 16, at=(0, 0, Z + 0.05), material="metal"))

# Its ring, let into its back: a round well with black glass in the floor.
cut(skin, lathe("well", [(-0.35, 2.05), (3.0, 2.05)], 24, at=(0, -4.6, Z + 1.55), axis="z", material="panel"))

lathe("eye", [(-0.5, 1.75), (-0.1, 1.6), (0.12, 0.9)], 20, at=(0, -4.6, Z + 1.45), axis="z", material="glass")
lathe("core", [(-0.2, 0.42), (0.28, 0.42), (0.4, 0.2)], 10, at=(0, -4.6, Z + 1.45), axis="z", material="glow")
lathe("fire", [(-11.3, 0.72), (-11.0, 0.3)], 12, at=(0, 0, Z + 0.05), material="glow")
# The team's band along the trailing edge, and a gold visor let into the nose: the same skin, a hair proud.
for name, material, keep in (
    ("band", "trim", [(2.2, -13.0), (12.0, -13.0), (12.0, -8.0), (7.6, -8.9), (2.2, -9.9)]),
    ("visor", "panel", [(-0.95, 6.2), (0.95, 6.2), (0.75, 9.2), (0.35, 11.0), (-0.35, 11.0), (-0.75, 9.2)]),
    ("spine", "glass", [(-0.62, -1.7), (0.62, -1.7), (0.5, 5.2), (-0.5, 5.2)]),
):
    sides = ([1, -1] if name == "band" else [1])
    for sign in sides:
        outline = [(x * sign, y) for x, y in keep]
        low = Z + (0.0 if name != "band" else -3.0)
        patch = solid(name, [(x, y, z) for z in (low, Z + 4.0) for x, y in outline],
                      [tuple(range(len(outline))), tuple(range(len(outline), 2 * len(outline)))]
                      + [(at, (at + 1) % len(outline), len(outline) + (at + 1) % len(outline), len(outline) + at) for at in range(len(outline))], material=material)
        twin = skin.copy()
        twin.data = skin.data.copy()
        bpy.context.collection.objects.link(twin)
        for vertex in twin.data.vertices:
            vertex.co += vertex.normal * 0.07
        paint(twin, material, lambda at, way: True)
        cut(patch, twin, operation="INTERSECT")

for x in (-1.2, 1.2):
    gun = lathe("gun", [(4.5, 0.22), (9.0, 0.17)], 6, at=(x, 0, Z - 0.45), material="metal", motion="recoil", pivot=(x, 4.5, Z - 0.45))
    muzzle((x, 9.0, Z - 0.45), 0.55, gun)
reach = max(at.co.x for at in skin.data.vertices)
for x in (-reach, reach):
    lathe("tip lamp", [(-9.4, 0.10), (-8.7, 0.18), (-8.1, 0.08)], 6, at=(x, 0, Z), material="glow", detail=True)

export(plane, MODELS / "survey_air_superiority.model", BOX)
print("widest:", reach)
if len(sys.argv) > 1:
    bpy.ops.wm.save_as_mainfile(filepath=str(pathlib.Path(sys.argv[1]).resolve()), compress=True)
