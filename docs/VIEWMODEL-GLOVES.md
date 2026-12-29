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

## The arm on Sword and Maul

The hand in Godot XR Tools is a MakeHuman hand cut at the wrist. On Sword and Maul the forearm, elbow and upper arm of the same body grow out of it, in a cloth sleeve. The other holds keep the plain sleeve in `grip.rs`. The source is the MakeHuman base mesh and its default skeleton, both CC0 1.0. See the [source revision](https://github.com/makehumancommunity/makehuman/tree/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data), the [license of its parts](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/LICENSE.md) and the [text for the assets](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/LICENSE.ASSETS.md). The program itself is under the AGPL, and nothing of its code is used here.

With `glove_source` and Blender as above, and after the glove, whose rim the arm is fitted to:

```sh
arm_source="$(mktemp -d)"
makehuman='https://raw.githubusercontent.com/makehumancommunity/makehuman/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data'
curl -fLsS "$makehuman/3dobjs/base.obj" -o "$arm_source/base.obj"
curl -fLsS "$makehuman/rigs/default.mhskel" -o "$arm_source/default.mhskel"
blender --background --threads 2 --python-exit-code 1 --python scripts/bake-viewmodel-arm.py -- \
    "$arm_source/base.obj" "$arm_source/default.mhskel" "$glove_source/hand_r.gltf" crates/render/src/weapon_mesh/arm.bin
```

The bake cuts the body's arm into rings by casting rays outwards from its middle. The first rings are bare and have one column for each of the 20 vertices round the glove's rim. The others are cloth in 28 equal columns, with the hem, the band and the folds laid over the body's form. Lengths are left out, for the game stretches the rings between the joints of the pose. `arm.rs` rounds the wrist and the elbow, spreads the turn of the wrist along the forearm, and takes the first ring from the hand as it has just been drawn, so there is no seam to open. The cloth has the grain of the glove and is a little darker in its folds.

The file is little-endian. Five unsigned 16-bit numbers come first: the columns and rings of skin, the columns and rings of cloth, and where the elbow's point lies round the arm in 65,535ths of a turn. The glove's rim vertices follow. Each ring is its place along the arm at 20,000 units, where 1 is the wrist, 2 the elbow and 3 the shoulder, and then two signed 16-bit coordinates for each column at 10,000 units per widest radius of the forearm. One byte for each place of the cloth, for its height on a fold, is last.
