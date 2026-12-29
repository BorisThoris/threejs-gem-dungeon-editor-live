"""Bake the forearm, elbow and upper arm of the CC0 MakeHuman body for Ether's first-person view.

Run in background Blender with four paths after --: the pinned base.obj and default.mhskel of
MakeHuman, the pinned hand_r.gltf of Godot XR Tools, and the output.
The arm is cut into rings of equal columns, so the game can bend it without a skeleton file.
"""
import base64
import collections
import json
import math
import struct
import sys
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

body, skeleton, godot, output = map(Path, sys.argv[sys.argv.index("--") + 1:])
glove = Path(__file__).resolve().parents[1] / "crates/render/src/weapon_mesh/glove.bin"
COLUMNS = 28
TAU = math.tau


def unit(v):
    return v / np.linalg.norm(v)


def smooth(a, b, x):
    t = min(1., max(0., (x - a) / (b - a)))
    return t * t * (3. - 2. * t)


# The body and its joints.
points, faces, group = [], [], ""
for line in body.read_text().splitlines():
    words = line.split()
    if not words:
        continue
    if words[0] == "v":
        points.append([float(w) for w in words[1:4]])
    elif words[0] == "g":
        group = words[1]
    elif words[0] == "f" and group == "body":
        faces.append([int(w.split("/")[0]) - 1 for w in words[1:]])
points = np.array(points)
rig = json.loads(skeleton.read_text())


def joint(bone):
    return points[rig["joints"][rig["bones"][bone]["head"]]].mean(0)


shoulder, elbow, wrist = map(joint, ("upperarm01.R", "lowerarm01.R", "wrist.R"))
skin = BVHTree.FromPolygons([Vector(p) for p in points], faces)

# The joints of the hand the game has already say which way the back of this one looks.
gltf = json.loads(godot.read_text())
data = [base64.b64decode(b["uri"].split(",")[1]) for b in gltf["buffers"]]
rest = gltf["skins"][0]
access = gltf["accessors"][rest["inverseBindMatrices"]]
view = gltf["bufferViews"][access["bufferView"]]
bind = np.frombuffer(data[view["buffer"]], "<f4", access["count"] * 16,
                     view.get("byteOffset", 0) + access.get("byteOffset", 0)).reshape(-1, 4, 4)
hand = {gltf["nodes"][n]["name"]: np.linalg.inv(m.T)[:3, 3] for n, m in zip(rest["joints"], bind)}
pairs = [("Wrist_R", "wrist.R"), ("Index_Proximal_R", "finger2-1.R"), ("Middle_Proximal_R", "finger3-1.R"),
         ("Ring_Proximal_R", "finger4-1.R"), ("Little_Proximal_R", "finger5-1.R"), ("Thumb_Metacarpal_R", "finger1-1.R")]
theirs = np.array([hand[a] for a, _ in pairs])
ours = np.array([joint(b) for _, b in pairs])
u, _, vt = np.linalg.svd((ours - ours.mean(0)).T @ (theirs - theirs.mean(0)))
turn = vt.T @ np.diag([1., 1., np.sign(np.linalg.det(vt.T @ u.T))]) @ u.T
# In that file the fingers point to -Z, the back of the hand to +X and the thumb's side to +Y.
fingers, back, thumb = (turn.T @ np.array(v) for v in ((0., 0., -1.), (1., 0., 0.), (0., 1., 0.)))
assert float(fingers @ unit(wrist - elbow)) > .85, "the two hands do not lie the same way"

# The glove is closed by a lid behind the wrist. Its rim is where the arm goes on.
baked = glove.read_bytes()
count, corners = struct.unpack("<HH", baked[:4])
first = np.frombuffer(baked, "<i2", count * 6, 4).reshape(count, 6)[:, :3] / 100000.
index = np.frombuffer(baked, "<u2", corners, len(baked) - corners * 2)
same = {}
weld = np.array([same.setdefault(tuple(p), i) for i, p in enumerate(first)])
near = collections.defaultdict(set)
for tri in weld[index].reshape(-1, 3):
    for a, b in ((0, 1), (1, 2), (2, 0)):
        near[tri[a]].add(tri[b])
        near[tri[b]].add(tri[a])
lid = {i for i in set(weld) if first[i][0] < -.1420}
centre = np.mean([first[i] for i in lid], 0)


def angle(i):
    """From the back of the hand towards the little finger."""
    return math.atan2(-(first[i] - centre)[2], (first[i] - centre)[1])


# The rim is what one comes to first from the fingers. The rest of the lid lies behind it.
seen, ahead = set(), [weld[np.argmax(first[:, 0])]]
rim = set()
while ahead:
    for j in near[ahead.pop()]:
        if j in lid:
            rim.add(j)
        elif j not in seen:
            seen.add(j)
            ahead.append(j)
rim = sorted(rim, key=lambda i: angle(i) % TAU)
assert len(rim) == 20 and all(b in near[a] for a, b in zip(rim, rim[1:] + rim[:1])), rim

# The arm runs from the wrist to the shoulder with a round elbow. `along` is 1, 2 and 3 there.
fore, upper = unit(elbow - wrist), unit(shoulder - elbow)
bend = math.acos(float(fore @ upper))
CORNER = .34 * np.linalg.norm(shoulder - elbow)
bow = CORNER / math.tan(bend / 2.)
arc = bow * bend / 2.
inward = unit(upper - fore * float(upper @ fore))


def way(along):
    lower = along < 2.
    straight = np.linalg.norm(elbow - (wrist if lower else shoulder)) - CORNER
    s = (along - (1. if lower else 2.)) * (straight + arc)
    if lower and s <= straight:
        return wrist + fore * s, fore
    if not lower and s >= arc:
        return elbow + upper * (CORNER + s - arc), upper
    turned = (s - straight) / bow if lower else bend / 2. + s / bow
    at = elbow - fore * CORNER + (fore * math.sin(turned) + inward * (1. - math.cos(turned))) * bow
    return at, fore * math.cos(turned) + inward * math.sin(turned)


axis = unit(np.cross(fore, upper))
back = unit(back - fore * float(back @ fore))
side = np.cross(back, fore)
side *= -math.copysign(1., float(side @ thumb))


def frame(tangent):
    """The back of the hand and its little finger's side, carried along without a twist."""
    a = math.atan2(float(axis @ np.cross(fore, tangent)), float(fore @ tangent))
    return [v * math.cos(a) + np.cross(axis, v) * math.sin(a) + axis * float(axis @ v) * (1. - math.cos(a))
            for v in (back, side)]


def surface(along, turns):
    # Above this the chest and the shoulder blade begin, which a sleeve seen from within has no use for.
    at, tangent = way(min(along, 2.66))
    b, s = frame(tangent)
    hit, _, _, distance = skin.ray_cast(Vector(at), Vector(b * math.cos(turns * TAU) + s * math.sin(turns * TAU)), 1.2)
    assert hit is not None, (along, turns)
    return distance


# The wrist's joint lies nearer the back of the hand than the palm. The game knows only the middle of the glove's rim.
for _ in range(4):
    b, s = frame(fore)
    ring = [(surface(1., k / 40.), k / 40. * TAU) for k in range(40)]
    wrist = wrist + sum((b * math.cos(t) + s * math.sin(t)) * r for r, t in ring) / 40.
    fore = unit(elbow - wrist)
    bend = math.acos(float(fore @ upper))
    bow = CORNER / math.tan(bend / 2.)
    arc = bow * bend / 2.
    inward = unit(upper - fore * float(upper @ fore))
    axis = unit(np.cross(fore, upper))
    back = unit(back - fore * float(back @ fore))
    side = unit(side - fore * float(side @ fore) - back * float(side @ back))


# Girth is told in the forearm's own widest radius, for the game to fit to each delver.
full = max(np.mean([surface(a, k / 24.) for k in range(24)]) for a in np.linspace(1.2, 1.7, 11))
b, s = frame(fore)
outer = -inward
point = math.atan2(float(outer @ s), float(outer @ b)) / TAU % 1.

HEM, BAND = 1.065, 1.140


def wave(x):
    """A fold: a round back and a narrow valley."""
    return 2. * (1. - abs(math.cos(math.pi * x)) ** 1.7) - 1.


def cloth(along, turns):
    """How far the sleeve lies off the skin, and how high on a fold that is."""
    loose = smooth(BAND, BAND + .07, along)
    inner = .5 + .5 * math.cos((turns - point - .5) * TAU)
    under = .5 - .5 * math.cos(turns * TAU)
    # Gathered over the band, twisted along the forearm, pressed together inside the elbow.
    gather = math.exp(-((along - BAND - .05) / .08) ** 2)
    fold = gather * wave(turns * 7. + along * 3.1 + .13 * math.sin(turns * TAU * 2.)) * .055
    run = smooth(1.18, 1.32, along) * (1. - smooth(1.74, 1.9, along))
    fold += run * wave(turns * 3. + along * 2.3 + .20 * math.sin(along * 9. + turns * TAU)) * (.026 + .022 * under)
    crook = math.exp(-((along - 2.) / .17) ** 2)
    fold += crook * wave(along * 11. + .25 * math.sin(turns * TAU + .6)) * (.022 + .050 * inner ** 2)
    fold += smooth(2.12, 2.3, along) * wave(turns * 2. + along * 3.7 + .2) * .040
    return .085 + loose * (.05 + .055 * under) + gather * .075 + crook * .035 + fold, .62 + fold / .12


def ring(along, angles, lift):
    row = []
    for t in angles:
        r = surface(along, t) / full + lift(t)
        row.append((r * math.cos(t * TAU), r * math.sin(t * TAU)))
    return along, row


even = [k / COLUMNS for k in range(COLUMNS)]
skins = [ring(a, [angle(i) / TAU % 1. for i in rim], lambda t: 0.) for a in (1., 1.015, 1.035, 1.06, 1.09, 1.125)]
# The sleeve begins inside its own hem, comes round it, and is tied down with a band.
rows = [(HEM + .040, .012, .0), (HEM + .004, .020, .0), (HEM - .004, .070, .20), (HEM, .125, .70),
        (HEM + .012, .140, .45), (BAND - .030, .140, .45), (BAND - .014, .140, .45), (BAND - .004, .120, .0), (BAND + .003, .070, .0)]
sleeve = [ring(a, even, lambda t: lift) for a, lift, _ in rows]
shades = [[shade] * COLUMNS for *_, shade in rows]
for a in [BAND + .022, *np.arange(BAND + .045, 2.30, .030), 2.40, 2.55, 2.75, 3.]:
    sleeve.append(ring(a, even, lambda t: cloth(a, t)[0]))
    shades.append([cloth(a, t)[1] for t in even])

with output.open("wb") as file:
    file.write(struct.pack("<5H", len(rim), len(skins), COLUMNS, len(sleeve), round(point * 65535)))
    file.write(struct.pack(f"<{len(rim)}H", *rim))
    for along, row in skins + sleeve:
        file.write(struct.pack("<H", round(along * 20000)))
        for x, y in row:
            file.write(struct.pack("<2h", round(x * 10000), round(y * 10000)))
    file.write(bytes(round(255 * min(1., max(0., s))) for row in shades for s in row))
print(f"{len(skins)} rings of skin, {len(sleeve)} of cloth, elbow point at {point:.3f}, bend {math.degrees(bend):.0f}, "
      f"full girth {full:.3f}, {output.stat().st_size} bytes")
print("wrist", [round(math.hypot(*p), 2) for p in skins[0][1]][::2])
