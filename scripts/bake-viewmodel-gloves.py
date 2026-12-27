"""Bake the CC0 Godot XR Tools right hand into Ether's first-person grip coordinates.

Run in background Blender with the pinned hand_r.gltf as the first argument
after --, followed by the output binary path. The renderer mirrors the mesh.
"""
import struct
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

source, output = map(Path, sys.argv[sys.argv.index("--") + 1:])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(source))
rig, = (obj for obj in bpy.context.scene.objects if obj.type == "ARMATURE")
hand, = (obj for obj in bpy.context.scene.objects
         if obj.type == "MESH" and any(mod.type == "ARMATURE" for mod in obj.modifiers))

# The source is palm-forward along +Y and has its thumb toward +Z.
# Ether puts the grip on Z and the back of the right hand toward +Y.
basis = Matrix(((0., 1.62, 0.), (1.30, 0., 0.), (0., 0., 1.60)))
unfit = basis.inverted()
rest = {bone.name: bone.head_local.copy() for bone in rig.data.bones}


def station(name):
    return rest[name + "_R"]


def pose(radius, closed, thumb_tip=None, compress=.030):
    offset = Vector((-.105, radius + .044, .011))
    targets = {name: point.copy() for name, point in rest.items()}
    ends = {}
    if closed:
        for i, digit in enumerate(("Index", "Middle", "Ring", "Little")):
            prefix = digit + "_"
            proximal = basis @ station(prefix + "Proximal") + offset
            reach = (1., 1.02, .94, .78)[i]
            z = proximal.z
            knuckles = [
                proximal,
                Vector((radius * .94 + .020 * reach, radius * .55 + .010, z + .004)),
                Vector((radius * .72 + .005, -radius * .73 - .011, z + .006)),
                Vector((-radius * (.21 + .10 * reach), -radius - .010, z + .004)),
            ]
            names = [prefix + j + "_R" for j in ("Proximal", "Intermediate", "Distal", "Tip")]
            for name, point in zip(names, knuckles):
                targets[name] = unfit @ (point - offset)
            ends.update(zip(names, names[1:]))
        names = ["Thumb_" + p + "_R" for p in ("Metacarpal", "Proximal", "Distal", "Tip")]
        tip_x, tip_y, tip_z = thumb_tip or (.010 if radius > .04 else .003, -.012, .066)
        curve = [
            basis @ rest[names[0]] + offset,
            Vector((-radius - .020, radius * .37 + .006, .073)),
            Vector((-radius * .67, -radius - .007, .084)),
            Vector((tip_x, -radius + tip_y, tip_z)),
        ]
        for name, point in zip(names, curve):
            targets[name] = unfit @ (point - offset)
        ends.update(zip(names, names[1:]))

    matrices = {}
    for bone in rig.pose.bones:
        local = bone.bone.matrix_local
        start = targets[bone.name]
        matrix = local.copy()
        if bone.name in ends:
            child = ends[bone.name]
            before = rest[child] - rest[bone.name]
            after = targets[child] - start
            matrix = (before.rotation_difference(after).to_matrix() @ local.to_3x3()).to_4x4()
        matrix.translation = start
        ancestor = bone.parent
        parents = ({
            "parent_matrix": matrices[ancestor.name],
            "parent_matrix_local": ancestor.bone.matrix_local,
        } if ancestor else {})
        bone.matrix_basis = bone.bone.convert_local_to_pose(matrix, local, invert=True, **parents)
        matrices[bone.name] = matrix

    bpy.context.view_layer.update()
    for bone in rig.pose.bones:
        assert (bone.head - targets[bone.name]).length < 0.0001, bone.name
    deps = bpy.context.evaluated_depsgraph_get()
    mesh = hand.evaluated_get(deps).data
    mesh.calc_loop_triangles()
    normal_basis = basis.inverted().transposed()
    def fitted(vertex):
        point = basis @ vertex.co + offset
        normal = normal_basis @ vertex.normal
        if closed:
            # Compression across the palm stops above the wrist and eases off at the pads.
            # The derivative keeps the normals perpendicular to the compressed leather.
            overlap = min(1., max(0., (point.x + .125) / .094))
            load = min(1., max(0., (point.y - .010) / .080))
            point.y -= compress * overlap * load
            dx = -compress * load / .094 if 0. < overlap < 1. else 0.
            dy = 1. - compress * overlap / .080 if 0. < load < 1. else 1.
            normal = Vector((normal.x - dx * normal.y / dy, normal.y / dy, normal.z))
        return point, normal.normalized()

    vertices = [fitted(v) for v in mesh.vertices]
    indices = [index for loop in mesh.loop_triangles for index in reversed(loop.vertices)]
    return vertices, indices


def pack_vertex(at, normal):
    return struct.pack("<6h", *(round(c * 100000) for c in at), *(round(c * 32767) for c in normal))


# The renderer translates the open pose to each grip's radius and takes the
# shorter grips into account on both ends of the release blend.
poses = [
    ("Open", .046, False),
    ("Maul", .046, True),
    ("Greatsword", .036, True),
    ("Sword", .034, True, (.011, -.011, .075)),
    ("Axe", .038, True, (.018, -.015, .058), .027),
    ("Knife", .032, True, (-.003, -.010, .064), .034),
    ("Spear", .033, True, (.011, -.009, .080), .029),
    ("Bill", .036, True, (.014, -.013, .064), .029),
    ("Pick", .035, True, (.020, -.014, .058), .027),
    ("Staff", .041, True, (.005, -.008, .076), .027),
    ("Flail", .037, True, (.014, -.015, .062), .030),
    ("Shield", .024, True, (.012, -.012, .054), .033),
    ("Lantern", .015, True, (.006, -.008, .053), .032),
    ("Torch", .034, True, (.015, -.013, .059), .028),
]
meshes = [pose(*settings) for _, *settings in poses]
reference, triangles = meshes[0]
assert max(triangles) < len(reference)
with output.open("wb") as file:
    file.write(struct.pack("<HH", len(reference), len(triangles)))
    for vertices, indices in meshes:
        assert indices == triangles and len(vertices) == len(reference)
        for at, normal in vertices:
            file.write(pack_vertex(at, normal))
    file.write(struct.pack(f"<{len(triangles)}H", *triangles))
print(f"{len(reference)} vertices, {len(triangles) // 3} triangles, {len(poses)} poses")
