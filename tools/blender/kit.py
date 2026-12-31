"""Shared parts for making the game's models in Blender: simple solids, cuts, and the export.

A model is a scene. Its script builds it in world units, facing +Y, standing on z = 0, and calls
`export` for each shape of the game's it makes. What the game needs to know is kept in the scene, so
that a model opened and changed by hand in Blender exports the same way:

* A face's material slot is named for what it is made of (`MATERIALS`), as in `meshes::Material`.
* An object's `motion` property names how it moves (`MOTIONS`), and its origin is its pivot.
* An object's `detail` property leaves it out of all but the closest view (`motion::DETAIL`).
* An empty with a `bore` property is a muzzle. If its parent is an object that moves, the parent's
  origin is what the barrel is raised about.

The file holds flat, convex faces, not triangles: the game cuts them up, finds their hard edges,
shades their corners and makes their far models exactly as it does for models made in code.
"""
import math
import struct

import bmesh
import bpy
from mathutils import Matrix, Vector

# In the order of `Material`. The colors are only for looking at a model in Blender.
MATERIALS = {
    "trim": (0.02, 0.18, 0.80), "hull": (0.42, 0.47, 0.52), "metal": (0.09, 0.09, 0.10), "glow": (1.0, 0.65, 0.25),
    "panel": (0.40, 0.135, 0.018), "glass": (0.02, 0.04, 0.06),
}
# The bits of `meshes::motion`, less the eight the material takes.
MOTIONS = {"": 0, "spin": 1 << 0, "recoil": 1 << 2, "pulse": 1 << 4, "tread": 1 << 8}
DETAIL = 1 << 15


def start():
    """An empty scene with the game's materials in it."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for name, color in MATERIALS.items():
        material = bpy.data.materials.new(name)
        material.diffuse_color = (*color, 1.0)
        material.use_nodes = True
        shader = material.node_tree.nodes["Principled BSDF"]
        shader.inputs["Base Color"].default_value = (*color, 1.0)
        shader.inputs["Roughness"].default_value = 0.4
        shader.inputs["Metallic"].default_value = 0.6 if name == "metal" else 0.0


def shape(name):
    """A collection for one of the game's shapes, which parts made next go in."""
    collection = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(collection)
    bpy.context.view_layer.active_layer_collection = bpy.context.view_layer.layer_collection.children[name]
    return collection


def solid(name, verts, faces, material="hull", motion="", pivot=(0, 0, 0), detail=False):
    """An object from its corners and faces, with every material in its slots, wearing `material`."""
    mesh = bpy.data.meshes.new(name)
    pivot = Vector(pivot)
    mesh.from_pydata([Vector(at) - pivot for at in verts], [], faces)
    part = bpy.data.objects.new(name, mesh)
    part.location = pivot
    for slot in MATERIALS:
        mesh.materials.append(bpy.data.materials[slot])
    for face in mesh.polygons:
        face.material_index = list(MATERIALS).index(material)
    edit(part, lambda bm: bmesh.ops.recalc_face_normals(bm, faces=bm.faces))
    part["motion"], part["detail"] = motion, detail
    bpy.context.collection.objects.link(part)
    bpy.context.view_layer.update()
    return part


def edit(part, change):
    bm = bmesh.new()
    bm.from_mesh(part.data)
    bm.faces.ensure_lookup_table()
    change(bm)
    bm.to_mesh(part.data)
    bm.free()


def rings(name, loops, closed=True, **kind):
    """A solid through loops of as many corners each, its ends filled in."""
    count = len(loops[0])
    verts = [at for loop in loops for at in loop]
    faces = [
        (row * count + at, row * count + (at + 1) % count, (row + 1) * count + (at + 1) % count, (row + 1) * count + at)
        for row in range(len(loops) - 1) for at in range(count)
    ]
    if closed:
        faces += [tuple(range(count)), tuple((len(loops) - 1) * count + at for at in range(count))]
    return solid(name, verts, faces, **kind)


def box(name, low, high, **kind):
    (x0, y0, z0), (x1, y1, z1) = low, high
    return rings(name, [[(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)] for z in (z0, z1)], **kind)


def prism(name, outline, z, top=(1.0, 1.0), **kind):
    """An outline from above, `[x, y]`, from one height to another, its top drawn in by `top`."""
    middle = [sum(at[axis] for at in outline) / len(outline) for axis in (0, 1)]
    drawn = [(middle[0] + (x - middle[0]) * top[0], middle[1] + (y - middle[1]) * top[1], z[1]) for x, y in outline]
    return rings(name, [[(x, y, z[0]) for x, y in outline], drawn], **kind)


def side(name, outline, x, **kind):
    """An outline from the side, `[y, z]`, from one side to the other."""
    return rings(name, [[(at, y, z) for y, z in outline] for at in x], **kind)


def lathe(name, stations, sides, at=(0, 0, 0), axis="y", turn=0.5, **kind):
    """A round part: `[how far along, how wide]` about an axis through `at`."""
    loops = []
    for along, radius in stations:
        loop = []
        for index in range(sides):
            angle = (index + turn) / sides * math.tau
            c, s = math.cos(angle) * radius, math.sin(angle) * radius
            loop.append({"y": (at[0] + c, at[1] + along, at[2] + s), "z": (at[0] + c, at[1] + s, at[2] + along), "x": (at[0] + along, at[1] + c, at[2] + s)}[axis])
        loops.append(loop)
    return rings(name, loops, **kind)


def cut(part, *cutters, operation="DIFFERENCE"):
    """Cuts parts out of another. The faces a cut leaves are made of what the cutter is."""
    for cutter in cutters:
        change = part.modifiers.new("cut", "BOOLEAN")
        change.operation, change.object, change.solver, change.material_mode = operation, cutter, "EXACT", "INDEX"
        apply(part)
        bpy.data.objects.remove(cutter)
    return part


def apply(part):
    """Makes a part's modifiers part of its mesh."""
    bpy.context.view_layer.update()
    done = bpy.data.meshes.new_from_object(part.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    part.modifiers.clear()
    part.data = done
    return part


def bevel(part, width, segments=1, angle=40.0):
    change = part.modifiers.new("bevel", "BEVEL")
    change.width, change.segments, change.limit_method, change.angle_limit = width, segments, "ANGLE", math.radians(angle)
    return apply(part)


def paint(part, material, where):
    """Makes the faces `where` says yes to, by their middle and which way they face, of `material`."""
    for face in part.data.polygons:
        if where(part.matrix_world @ face.center, face.normal):
            face.material_index = list(MATERIALS).index(material)
    return part


def inset(part, where, by, depth=0.0, material=None):
    """Draws in the faces `where` says yes to, sinks them by `depth`, and paints them."""
    def change(bm):
        faces = [face for face in bm.faces if where(part.matrix_world @ face.calc_center_median(), face.normal)]
        bmesh.ops.inset_region(bm, faces=faces, thickness=by, use_even_offset=True)
        if depth:
            bmesh.ops.inset_region(bm, faces=faces, thickness=0.0001, depth=-depth, use_even_offset=True)
        for face in faces:
            if material:
                face.material_index = list(MATERIALS).index(material)
    edit(part, change)
    return part


def mirrored(part):
    """A part's twin across the middle, a separate object with its own pivot."""
    twin = part.copy()
    twin.data = part.data.copy()
    twin.location.x = -part.location.x
    twin.data.transform(Matrix.Scale(-1, 4, (1, 0, 0)))
    twin.data.flip_normals()
    bpy.context.collection.objects.link(twin)
    bpy.context.view_layer.update()
    return twin


def muzzle(at, bore, parent=None, weapon=0):
    mark = bpy.data.objects.new("muzzle", None)
    mark.location, mark["bore"], mark["weapon"] = at, bore, weapon
    bpy.context.collection.objects.link(mark)
    if parent:
        mark.parent = parent
        mark.matrix_parent_inverse = parent.matrix_world.inverted()
    bpy.context.view_layer.update()


def flat_faces(part):
    """A part's faces as the game wants them: coplanar ones joined, then cut until each is flat and
    convex. `(material, corners)` each, wound to face outwards."""
    evaluated = part.evaluated_get(bpy.context.evaluated_depsgraph_get())
    bm = bmesh.new()
    bm.from_mesh(evaluated.to_mesh())
    bm.transform(part.matrix_world)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.002)
    bmesh.ops.dissolve_degenerate(bm, dist=0.002, edges=bm.edges)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(1.0), verts=bm.verts, edges=bm.edges, delimit={"MATERIAL"})
    bmesh.ops.connect_verts_nonplanar(bm, angle_limit=math.radians(1.5), faces=bm.faces)
    bmesh.ops.connect_verts_concave(bm, faces=bm.faces)
    faces = [(face.material_index, [corner.co.copy() for corner in face.verts]) for face in bm.faces if face.calc_area() > 1e-5]
    bm.free()
    return faces


def export(collection, path, box_size):
    """Writes a shape to `path`: `box_size` is how wide, long and tall the game draws it. The layout is
    in `src/render/meshes/modeled.rs`, which reads it."""
    scale = Vector((32_000 / (box_size[0] / 2), 32_000 / (box_size[1] / 2), 32_000 / (box_size[2] / 2)))
    lift = Vector((0, 0, box_size[2] / 2))
    corners, table = [], {}

    def stored(at):
        key = tuple(round(value * by) for value, by in zip(at - lift, scale))
        if max(map(abs, key)) > 32_010:
            raise SystemExit(f"{collection.name} leaves its box at {tuple(at)}")
        if key not in table:
            table[key] = len(corners)
            corners.append(key)
        return table[key]

    parts, muzzles, faces_made = [], [], 0
    for part in collection.objects:
        if part.type == "EMPTY":
            hinge = part.parent if part.parent and part.parent.get("motion") == "recoil" else part
            muzzles.append((stored(part.matrix_world.translation), stored(hinge.matrix_world.translation), part["bore"] / box_size[0], part.get("weapon", 0)))
            continue
        faces = flat_faces(part)
        faces_made += len(faces)
        flags = MOTIONS[part.get("motion", "")] | (DETAIL if part.get("detail") else 0)
        parts.append((flags, stored(part.matrix_world.translation if part.get("motion") else Vector((0, 0, lift.z))), faces))
    body = bytearray()
    for flags, pivot, faces in parts:
        body += struct.pack("<HHH", flags, pivot, len(faces))
        for material, points in faces:
            body += struct.pack("<BB", material, len(points)) + b"".join(struct.pack("<H", stored(at)) for at in points)
    head = struct.pack("<HHH", len(corners), len(parts), len(muzzles)) + b"".join(struct.pack("<hhh", *corner) for corner in corners)
    tail = b"".join(struct.pack("<HHfB", *one) for one in muzzles)
    with open(path, "wb") as out:
        out.write(head + body + tail)
    print(f"{collection.name}: {len(parts)} parts, {faces_made} faces, {len(corners)} corners, {len(head + body + tail)} bytes")
