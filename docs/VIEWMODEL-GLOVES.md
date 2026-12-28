# First-person weapon gloves

The first-person melee weapons, shield, lantern, torch, bow and crossbow use a weighted, connected hand mesh. Each has a separate closed pose. Equipment transfers share an open pose. The bow draw hand also has its own release pose. The Knife and Flail have narrower grips along their shorter handles. The Axe and Pick tuck the thumb farther around the haft. The Spear, Bill and Staff each fit their own wrapped section. The game blends between those poses and fits their contact surfaces to the weapon’s forged width. Each hand still uses its own authored grip section, wrist, elbow and class sleeve. The renderer mirrors the mesh for left-hand poses. A small roll around the handle brings the heel toward the elbow. The wrist follows the remaining angle and the sleeve meets it along the same axis. The bend starts behind the grasp. The shield closes around its leather bar, the lantern around the bail, and the torch over its short wrap. The ranged gloves share the same wrist motion, with the hand kept in its authored contact frame. Bow support and release have separate poses. The crossbow blends its foregrip, cord and bolt poses on the same vertices. The unarmed guard and punches close each hand into a fist. The shove blends to the open hand and turns both palms forward.

## Source and regeneration

The source hand is by DigitalN8m4r3 (Miodrag Sejic), released under CC0 1.0 as part of Godot XR Tools. The code and data below use the hand mesh and joint weights. See the [source revision](https://github.com/GodotVR/godot-xr-tools/tree/6fc5361db295c12b5e51ee5b9fee09751a4458e7/addons/godot-xr-tools/hands) and [asset license](https://github.com/GodotVR/godot-xr-tools/blob/6fc5361db295c12b5e51ee5b9fee09751a4458e7/addons/godot-xr-tools/hands/License.md).

From the repository root, using Blender 4.0.2:

```sh
glove_source="$(mktemp -d)"
curl -fLsS 'https://raw.githubusercontent.com/GodotVR/godot-xr-tools/6fc5361db295c12b5e51ee5b9fee09751a4458e7/addons/godot-xr-tools/hands/model/hand_r.gltf' -o "$glove_source/hand_r.gltf"
blender --background --threads 2 --python-exit-code 1 --python scripts/bake-viewmodel-gloves.py -- \
    "$glove_source/hand_r.gltf" crates/render/src/weapon_mesh/glove.bin
```

The asset stores the open, Maul, Greatsword, Sword, Axe, Knife, Spear, Bill, Pick, Staff, Flail, Shield, Lantern, Torch, Bow, Nock, NockRelease, CrossbowTrigger, CrossbowBrace, CrossbowHook, CrossbowPinch and Fist poses in that order. Each vertex consists of three little-endian 16-bit coordinates at 100,000 units per meter and three signed 16-bit normal components at 32,767 units. Two unsigned 16-bit counts precede the vertex blocks. The dominant digit and fingertip marker occupy one byte per vertex after the pose blocks. The shared triangle indices are last.
