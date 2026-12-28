"""Bake the CC0 Godot XR Tools right hand into Ether's first-person grip coordinates.

Run in background Blender with the pinned hand_r.gltf as the first argument
after --, followed by the output binary path. The renderer mirrors the mesh.
"""
import re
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


DIGITS = ("Index", "Middle", "Ring", "Little", "Thumb")
hands_source = (Path(__file__).resolve().parents[1] / "crates/matter/src/hands.rs").read_text()


def contact(name):
    match = re.search(rf"pub const {name}: V = v\(([^)]+)\);", hands_source)
    return tuple(map(float, match[1].split(",")))


STRING = contact("STRING_HOOK")
BOLT = contact("BOLT_PINCH")


def finger_bend(gesture, digit, knuckles):
    proximal = knuckles[0]
    z = proximal.z
    if gesture == "Fist":
        # Close into the palm. The weapon poses leave space for the handle here.
        reach = (1., 1.06, .94, .79)[digit]
        guide = [(.052 * reach, .052, z + .004), (.031 * reach, .017, z + .007),
                 (-.011 * reach, .023, z + .005)]
    elif gesture == "Bow":
        loose = (0., .008, .016, .027)[digit]
        guide = [(.068, .059, z + .004), (.064, .013 + loose, z - .004),
                 (.049 + loose + (.014 if digit == 3 else 0.), -.019 + loose, z - .014)]
    elif gesture in ("Nock", "Release", "Hook"):
        if digit == 3:
            guide = [(.051, .041, z), (.045, .016, z), (.027, .011, z + .004)]
        else:
            x, y, z = STRING
            z += (.027, -.023, -.071)[digit]
            if gesture == "Release":
                guide = [(x + .038, y + .043, z), (x + .072, y + .031, z),
                         (x + .094, y + .024 + digit * .005, z)]
            else:
                guide = [(x + .032, y + .028, z), (x + .021, y - .021, z),
                         (x - .015, y - .019, z)]
    elif gesture == "Trigger" and digit == 0:
        guide = [(.077, .061, z + .005), (.109, .022, z + .011),
                 (.136, -.009, z + .014)]
    elif gesture == "Pinch" and digit == 0:
        x, y, z = BOLT
        guide = [(x + .044, y + .047, z + .019), (x + .028, y - .003, z + .006),
                 (x + .005, y - .017, z + .001)]
    else:
        return knuckles
    return [proximal, *map(Vector, guide)]


def thumb_bend(gesture, radius, curve):
    if gesture == "Fist":
        guide = [(-.070, .045, .066), (-.025, .017, .069), (.016, .004, .052)]
    elif gesture == "Bow":
        guide = [(-.066, .046, .051), (-.056, .005, .075), (-.034, -.037, .087)]
    elif gesture in ("Nock", "Release", "Hook"):
        guide = [(-.068, radius + .027, .091), (-.056, radius + .015, .116),
                 (-.021, radius + .018, .117)]
    elif gesture == "Pinch":
        x, y, z = BOLT
        guide = [(-.088, .057, .043), (x - .052, y + .035, z - .003),
                 (x - .007, y + .015, z - .005)]
    else:
        return curve
    return [curve[0], *map(Vector, guide)]


def pose(radius, closed, thumb_tip=None, compress=.030, gesture=None):
    offset = Vector((-.105, radius + .044, .011))
    targets = {name: point.copy() for name, point in rest.items()}
    ends = {}
    if closed:
        for i, digit in enumerate(DIGITS[:4]):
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
            for name, point in zip(names, finger_bend(gesture, i, knuckles)):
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
        for name, point in zip(names, thumb_bend(gesture, radius, curve)):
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
    ("Bow", .038, True, None, .024, "Bow"),
    ("Nock", .010, True, None, .021, "Nock"),
    ("NockRelease", .010, True, None, .021, "Release"),
    ("CrossbowTrigger", .043, True, (.012, -.012, .073), .028, "Trigger"),
    ("CrossbowBrace", .038, True, (.010, -.014, .060), .030),
    ("CrossbowHook", .038, True, None, .026, "Hook"),
    ("CrossbowPinch", .038, True, None, .025, "Pinch"),
    ("Fist", .036, True, None, .025, "Fist"),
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
    # Keep the dominant finger per vertex for the grip contact checks.
    group_digits = [next((i for i, name in enumerate(DIGITS, 1)
                         if group.name.startswith(name + "_")), 0)
                    + (8 if group.name.endswith(("_Distal_R", "_Tip_R")) else 0)
                    for group in hand.vertex_groups]
    file.write(bytes(group_digits[max(vertex.groups, key=lambda group: group.weight).group]
                     if vertex.groups else 0 for vertex in hand.data.vertices))
    file.write(struct.pack(f"<{len(triangles)}H", *triangles))
print(f"{len(reference)} vertices, {len(triangles) // 3} triangles, {len(poses)} poses")
