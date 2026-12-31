"""The Garrison Corps' Heavy Tank, its hull and its turret, made in Blender:

    python tools/blender/heavy_tank.py [<scene.blend>]

Writes assets/models/heavy_tank_hull.model and heavy_tank_turret.model, and the scene if asked.
"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import bpy
from kit import bevel, box, cut, export, inset, lathe, mirrored, muzzle, paint, prism, rings, shape, side, solid, start

# As wide, long and tall as the game draws its box (`unit_look`, twice its radius).
BOX = (22.0, 26.0, 22.0)
MODELS = pathlib.Path(__file__).parents[2] / "assets" / "models"

start()

# ---- The hull ----
hull = shape("HeavyTankHull")

# Tracks run up to an idler in front and a sprocket behind, so that the tank has a nose to climb with.
track = side("track", [(-9.6, 0.0), (5.6, 0.0), (8.3, 2.5), (8.0, 4.6), (6.6, 5.3), (-11.0, 5.3), (-12.0, 4.2), (-11.7, 2.3)], (6.9, 10.2), material="metal", motion="tread")
mirrored(track)

# The skirt: one heavy slab, arched over the wheels, cut into plates, its top edge cut back.
skirt = side("skirt", [(-12.2, 3.4), (-11.4, 2.5), (6.0, 2.5), (8.6, 4.4), (7.6, 6.9), (-11.4, 6.9), (-12.4, 6.0)], (6.5, 10.65))
cut(skirt, side("skirt well", [(-13.0, 0.0), (9.0, 0.0), (9.0, 4.0), (7.2, 5.4), (-11.6, 5.4), (-13.0, 4.4)], (6.4, 10.3), material="metal"))
cut(skirt, *[lathe("arch", [(8.0, 1.75), (12.0, 1.75)], 8, at=(0, y, 2.1), axis="x") for y in (-8.6, -4.7, -0.8, 3.1)])
cut(skirt, *[box("split", (10.35, y - 0.12, 0.0), (11.0, y + 0.12, 6.3), material="metal") for y in (-6.65, -2.75, 1.15)])
# Its outer corners cut off, so that the tank is a wedge from above and not a box.
cut(skirt, *[prism("corner", outline, (0.0, 9.0)) for outline in (
    [(11.5, 3.6), (11.5, 9.5), (8.2, 9.5)], [(11.5, -9.2), (11.5, -13.5), (8.6, -13.5)])])
# The team's color lies in a tray along the top of each skirt.
inset(skirt, lambda at, way: way.z > 0.9 and at.z > 6.0, 0.42, 0.22, "trim")
mirrored(skirt)

for y in (-8.6, -4.7, -0.8, 3.1):
    wheel = lathe("wheel", [(9.6, 1.55), (10.35, 1.55), (10.35, 0.8), (10.6, 0.65)], 10, at=(0, y, 1.75), axis="x", material="metal", detail=True)
    paint(wheel, "hull", lambda at, way: at.x > 10.5 or (way.x > 0.4 and way.x < 0.98))
    mirrored(wheel)

# The body: a keel and one faceted casting over it, with a long glacis.
keel = side("keel", [(-10.8, 1.3), (6.4, 1.3), (9.0, 4.4), (-11.4, 4.4)], (-6.6, 6.6))
deck = rings("deck", [
    [(-6.9, -11.4, 4.4), (6.9, -11.4, 4.4), (6.9, 5.4, 4.4), (4.6, 9.4, 4.4), (-4.6, 9.4, 4.4), (-6.9, 5.4, 4.4)],
    [(-6.2, -11.0, 7.6), (6.2, -11.0, 7.6), (6.2, 3.6, 7.6), (4.0, 6.2, 7.6), (-4.0, 6.2, 7.6), (-6.2, 3.6, 7.6)],
    [(-5.6, -10.4, 8.6), (5.6, -10.4, 8.6), (5.6, 2.6, 8.6), (3.6, 4.6, 8.6), (-3.6, 4.6, 8.6), (-5.6, 2.6, 8.6)],
])
# Cut into it: the well the turret turns in, the engine's bay, lamps in the glacis and the driver's slit.
cut(deck, lathe("ring", [(7.9, 5.35), (9.5, 5.35)], 16, at=(0, -0.8, 0), axis="z", material="metal"))
cut(deck, box("engine bay", (-4.4, -10.0, 7.9), (4.4, -6.9, 9.5), material="metal"))
cut(deck, *[box("lamp", (x - 0.75, 7.0, 5.3), (x + 0.75, 10.0, 6.5), material="metal") for x in (-3.3, 3.3)])
cut(deck, box("slit", (-1.5, 5.4, 7.55), (1.5, 8.0, 8.05), material="glass"))
for index in range(5):
    y = -9.7 + index * 0.62
    solid("louvre", [(x, y + a, z) for x in (-4.4, 4.4) for a, z in ((0.0, 7.95), (0.42, 8.35), (0.42, 8.55), (0.0, 8.15))],
          [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], material="panel")
for x in (-3.3, 3.3):
    box("lamp", (x - 0.5, 7.0, 5.5), (x + 0.5, 7.6, 6.3), material="glow", detail=True)
for x in (-5.1, 5.1):
    pipe = lathe("exhaust", [(-12.3, 0.62), (-9.6, 0.62)], 8, at=(x, 0, 8.2), material="metal", detail=True)
    cut(pipe, lathe("bore", [(-13.0, 0.42), (-11.6, 0.42)], 8, at=(x, 0, 8.2), material="metal"))
    lathe("tow eye", [(8.0, 0.5), (9.6, 0.5)], 6, at=(x * 0.55, 0, 3.2), material="metal", detail=True)

# ---- The turret ----
turret = shape("HeavyTank")

# One casting: a wedge in front, its cheeks undercut, and a long bustle behind.
foot = [(-3.9, -9.2), (3.9, -9.2), (5.6, -5.2), (6.1, -0.6), (3.0, 3.3), (-3.0, 3.3), (-6.1, -0.6), (-5.6, -5.2)]
belt = [(-4.6, -10.4), (4.6, -10.4), (6.5, -5.4), (7.1, -0.4), (3.3, 4.6), (-3.3, 4.6), (-7.1, -0.4), (-6.5, -5.4)]
roof = [(-3.7, -9.4), (3.7, -9.4), (5.0, -5.0), (5.3, -1.0), (2.5, 2.3), (-2.5, 2.3), (-5.3, -1.0), (-5.0, -5.0)]
house = rings("house", [[(x, y, z) for x, y in outline] for outline, z in ((foot, 9.4), (belt, 10.8), (roof, 14.0))])
# A slot down the front for the gun to rise in, and a hatch, a bin and a sight sunk in the roof.
cut(house, box("slot", (-1.75, 1.6, 9.9), (1.75, 6.0, 15.0), material="metal"))
cut(house, box("sight", (-4.0, -0.6, 13.3), (-2.6, 1.2, 15.0), material="metal"))
cut(house, *[box("seam", (-8.0, y - 0.11, 13.75), (8.0, y + 0.11, 15.0), material="metal") for y in (-2.9, -6.7)])
# The team's color: the middle plate of the roof, edge to edge, in a tray.
inset(house, lambda at, way: way.z > 0.95 and -6.6 < at.y < -3.0 and at.z > 13.9, 0.3, 0.12, "trim")
paint(house, "trim", lambda at, way: abs(way.x) > 0.6 and way.z > 0.1 and at.y < -5.2 and at.z > 11.0)
box("glass", (-3.8, 0.55, 13.3), (-2.8, 0.75, 13.95), material="glass", detail=True)

# The mantlet: a drum on its side, in the slot, with the gun through it.
drum = lathe("mantlet", [(-1.65, 1.75), (1.65, 1.75)], 12, at=(0, 2.9, 11.95), axis="x", material="hull", motion="recoil", pivot=(0, 2.9, 11.95))
# One gun, in three steps, with a slotted brake bored right through.
gun = lathe("gun", [(1.2, 1.12), (4.4, 1.12), (4.8, 0.86), (9.9, 0.78), (9.9, 1.2), (12.95, 1.2)], 8, at=(0, 0, 11.95), material="metal", motion="recoil", pivot=(0, 2.9, 11.95))
cut(gun, lathe("bore", [(11.4, 0.72), (13.5, 0.72)], 8, at=(0, 0, 11.95), material="metal"))
cut(gun, *[box("port", (-2.0, y, 11.5), (2.0, y + 0.55, 12.4), material="metal") for y in (10.45, 11.7)])
muzzle((0, 12.95, 11.95), 1.6, gun)

cupola = lathe("cupola", [(13.6, 1.7), (14.9, 1.55), (15.2, 1.2)], 10, at=(2.4, -4.9, 0), axis="z")
cut(cupola, *[box("block", (2.4 - 2.0, -5.15, 14.25), (2.4 + 2.0, -4.65, 14.7), material="glass"), box("block", (2.15, -7.0, 14.25), (2.65, -2.8, 14.7), material="glass")])
hatch = lathe("hatch", [(15.2, 0.95), (15.4, 0.8)], 10, at=(2.4, -4.9, 0), axis="z", material="panel", detail=True)

# A stowage basket: a frame with the sky through it, and a roll lashed in.
basket = box("basket", (-4.2, -12.95, 10.9), (4.2, -10.2, 13.0), material="metal")
cut(basket, box("inside", (-3.95, -12.7, 11.2), (3.95, -10.0, 14.0), material="metal"),
    *[box("gap", (x, -13.4, 11.45), (x + 1.75, -12.0, 12.7), material="metal") for x in (-3.9, -1.85, 0.2, 2.2)])
lathe("roll", [(-3.5, 0.78), (3.5, 0.78)], 8, at=(0, -11.6, 12.1), axis="x", material="panel")

for step in range(3):
    tube = lathe("smoke tube", [(0.0, 0.36), (1.5, 0.36)], 6, at=(5.9, -3.4 - step * 0.85, 12.9), material="metal", detail=True)
    tube.rotation_euler = (0.5, 0, 0)
    # Turned about its own foot.
    tube.data.transform(__import__("mathutils").Matrix.Translation((-5.9, 3.4 + step * 0.85, -12.9)))
    tube.location = (5.9, -3.4 - step * 0.85, 12.9)
    bpy.context.view_layer.update()
    mirrored(tube)
lathe("coaxial gun", [(3.0, 0.26), (7.4, 0.26)], 6, at=(-1.35, 0, 12.6), material="metal", motion="recoil", pivot=(0, 2.9, 11.95), detail=True)
lathe("aerial", [(13.5, 0.09), (19.5, 0.05)], 4, at=(-3.2, -8.6, 0), axis="z", material="metal", detail=True)

MODELS.mkdir(parents=True, exist_ok=True)
export(hull, MODELS / "heavy_tank_hull.model", BOX)
export(turret, MODELS / "heavy_tank_turret.model", BOX)
if len(sys.argv) > 1:
    bpy.ops.wm.save_as_mainfile(filepath=str(pathlib.Path(sys.argv[1]).resolve()), compress=True)
