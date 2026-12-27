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


def pose(radius, closed):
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
        curve = [
            basis @ rest[names[0]] + offset,
            Vector((-radius - .020, radius * .37 + .006, .073)),
            Vector((-radius * .67, -radius - .007, .084)),
            Vector((.010 if radius > .04 else .003, -radius - .012, .066)),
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
            compress = .030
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


# Open geometry has identical topology and is translated to each grip's radius in Rust.
open_mesh, triangles = pose(.046, False)
maul, maul_triangles = pose(.046, True)
greatsword, greatsword_triangles = pose(.036, True)
assert triangles == maul_triangles == greatsword_triangles
assert len(open_mesh) == len(maul) == len(greatsword)
assert max(triangles) < len(maul)
with output.open("wb") as file:
    file.write(struct.pack("<HH", len(maul), len(triangles)))
    for vertices in (open_mesh, maul, greatsword):
        for at, normal in vertices:
            file.write(pack_vertex(at, normal))
    file.write(struct.pack(f"<{len(triangles)}H", *triangles))
print(f"{len(maul)} vertices, {len(triangles) // 3} triangles, three poses")
for name, vertices in (("Maul", maul), ("Greatsword", greatsword)):
    point = [at for at, _ in vertices]
    print(name, [(round(min(v[i] for v in point), 5), round(max(v[i] for v in point), 5)) for i in range(3)])
