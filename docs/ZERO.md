# What is still painted

Nothing in the game is to be painted: what one sees is grains of a stuff in the bank, or is read from them, and changes with them. This is
what does not hold to that yet, a line to a row, with the team that takes it out. **It only ever grows shorter**, and the game is there
when it is empty. A row goes in the commit that ends it. Its number stays what it was in the first count, so the numbers have gaps.

`crates/matter/tests/zero.rs` holds this to the code. It fails when a picture that was baked beforehand is used and does not stand under
Pictures; when a function of a shader, or a file of the renderer, asks for more noise, dice or clock than stands under the last heading;
and when a row is new, or was done and is back. Whoever asks for less says so with `ZERO=write cargo test -p gem_matter --test zero --release`,
which only takes numbers down. What it cannot see: dice of the rules that are thrown only for a look (rows 2, 11 and 16), a colour
that goes by the name of a thing or a place (21, 22, 57 to 59), and a noise that is swapped for another inside one function.

## Rows

| Row | What one sees | Team |
|---|---|---|
| 1 | Faces of walls, floors and roofs in the five looks that are not Stone: one baked picture, eight tiles round | zero1 |
| 2 | Corners of caves and the push of earth behind a wall, by dice; load put on later moves nothing | shape18 |
| 3 | Rock of caves: its face, veins, lime, dripstone, roots, moss and glowing slag, all noise | zero3 |
| 4 | Ground of the land: meadow, bare patches, beds and cracks of rock, garden rows, shore | zero3 |
| 5 | One stuff to a tile of wall, though its face shows several | zero1 |
| 6 | The face of a wall of Stone: one page for all, whose joints are not those of its blocks | shape18 |
| 7 | Soot, rime and wet on walls and roofs climb by noise from the floor at their foot | biome6 |
| 9 | Patches of wear on the open land | biome6 |
| 11 | Knocked edges and shifted courses, each by a roll; a fallen cornice | shape18 |
| 12 | Marks between sunk stretches of roofs that are not laid stone by stone | shape18 |
| 13 | The cracks of a roof on its way down, and the scar of one that held | cavein |
| 14 | The web of cracks on a weak wall | walls7 |
| 15 | Chips and holes from blows: round, with a depth and a light that are pretended | walls7 |
| 16 | A wall that lost its first block stands up straight at once; until then its hurt blocks look whole | shape18 |
| 17 | Raw broken faces: the face itself made grey | walls7 |
| 18 | Water in basins and channels: a tinted floor with waves by the clock | water8 |
| 19 | The pattern of char, wet and frost on a floor | biome6 |
| 20 | The light and beat of flames nobody sees, of what shines without one, and the licking of a grain that burns | flame21 |
| 21 | How large and how restless a light is, by its name | flame21 |
| 22 | The tint of shadow, light and air by the name of the place | flame21 |
| 23 | The glow in the walls of Ember | zero1 |
| 24 | Grass and flowers: all blades of a tile follow one tuft | zero3 |
| 25 | Moss, creeper and fungus: their leaves, and all of it that is up a wall | biome6 |
| 26 | The torn edge of snow, and which grains of a thing it lies on | season19 |
| 32 | The stairs down: a picture hung on the wall | zero2 |
| 33 | The cracked wall of a secret: a picture, with a glint by the clock | zero2 |
| 34 | The flag over a pit where the floor is not laid stone by stone, and the pit it leaves | zero2 |
| 35 | The plates of the puzzle rooms | zero2 |
| 36 | Writing on walls | zero2 |
| 37 | Decks and piers of stone: the look of the place, whatever they are of | zero2 |
| 38 | Unfinished, toothed ends of walls | shape18 |
| 39 | Stubs of beams at a broken roof where its beams are not known, and what is behind the hole | cavein |
| 40 | Earth behind a torn wall | soil18 |
| 41 | Rain and snow in the air: sheets round the eye | season19 |
| 42 | Ripples, cracks of ice, crust, charge and the edge of what lies in pools | water8 |
| 43 | Streams and falls: froth, bed, wet rock, mist | water8 |
| 44 | The shade under trees | zero3 |
| 45 | Leaves off trees, pollen, and what flies over flowers | zero3 |
| 49 | Wet and poisoned bodies | stuffs |
| 50 | Banners and the shopkeeper move by the clock | season19 |
| 51 | Bats: six on sines for one in the rules | beings |
| 52 | A ward, a wisp and the glint of a vein | myth |
| 53 | The dust in the Sentry's fan of light | beings |
| 54 | The shadow under things: one circle a kind | speed4 |
| 55 | Paper lanterns over the village | beings |
| 56 | The far sky: its colours, stars, moon, northern lights, clouds, mountains and islands | zero3 |
| 57 | Rings and bars on the ground that warn | beings |
| 58 | The light of relics, scrolls, draughts, wards and deeds | myth |
| 59 | Flashes of light by event | flame21 |
| 60 | Rings on water | water8 |
| 61 | Rolls and motes in smoke, steam and clean air | blast21 |
| 62 | How single grains glance on wet and polished ground | flame21 |
| 63 | The edge of a footprint | biome6 |
| 64 | Sparks, splashes, chips and the ether on its way to the purse: a swarm only the picture knows; how one picture pours into the next | flame21, combat |
| 65 | Things, weapons, relics, the Crown and the delvers in the menus: pictures baked beforehand | zero2 |
| 66 | The face on the strip: five heads drawn by hand | zero2 |
| 67 | The wall and the stair behind the title | zero2 |
| 68 | Frames and boards of the menus, where they show stone, wood or metal | zero2 |
| 69 | The stones that stick out of a heap | soil18 |

## Pictures

Every use of one of them, by the file that uses it, and the files they are baked into.

| Picture | Row |
|---|---|
| art/lib.rs atlas.bin | 1, 65 |
| art/lib.rs color.png | 1, 65 |
| art/lib.rs shape.png | 1, 65 |
| game/lib.rs Sprite::Gem | 65 |
| render/gpu.rs Sprite::ALL | 1 |
| render/gpu.rs Sprite::CeilTimber | 1 |
| render/gpu.rs Sprite::FloorTimber | 1 |
| render/gpu.rs Sprite::WallTimber | 1 |
| render/scene.rs Sprite::CrackFace | 33 |
| render/scene.rs Sprite::Flag | 34 |
| render/scene.rs Sprite::Flag, again | 34 |
| render/scene.rs Sprite::Glyph | 35 |
| render/scene.rs Sprite::Stairs | 32 |
| render/scene.rs Sprite::Writing | 36 |
| ui/art.rs Sprite::Bomb | 65 |
| ui/art.rs Sprite::Courier | 65 |
| ui/art.rs Sprite::Crown | 65 |
| ui/art.rs Sprite::FloorStone | 67 |
| ui/art.rs Sprite::Pilgrim | 65 |
| ui/art.rs Sprite::Potion | 65 |
| ui/art.rs Sprite::RCant | 65 |
| ui/art.rs Sprite::RChit | 65 |
| ui/art.rs Sprite::RCut | 65 |
| ui/art.rs Sprite::RFlint | 65 |
| ui/art.rs Sprite::RGlove | 65 |
| ui/art.rs Sprite::RHook | 65 |
| ui/art.rs Sprite::Ratcatcher | 65 |
| ui/art.rs Sprite::Rattle | 65 |
| ui/art.rs Sprite::Robber | 65 |
| ui/art.rs Sprite::Scroll | 65 |
| ui/art.rs Sprite::Snare | 65 |
| ui/art.rs Sprite::Stairs | 65, 67 |
| ui/art.rs Sprite::Torch | 67 |
| ui/art.rs Sprite::Vagrant | 65 |
| ui/art.rs Sprite::WAxe | 65 |
| ui/art.rs Sprite::WBlunderbuss | 65 |
| ui/art.rs Sprite::WPick | 65 |
| ui/art.rs Sprite::WPistol | 65 |
| ui/art.rs Sprite::WSpear | 65 |
| ui/art.rs Sprite::WSword | 65 |
| ui/art.rs Sprite::WallStone | 67 |
| ui/art.rs Sprite::Ward | 65 |

## Dice, noise and clocks

A function of a shader, or a file of the renderer, how often it asks, and the rows it asks for. Row 0 paints nothing by it: dither, bits that
are packed or told apart, the camera, the time a pose is at, and the noise itself.

| Who asks | How often | Row |
|---|---|---|
| above.wgsl daylight | 2 | 56 |
| above.wgsl open_air | 1 | 56 |
| above.wgsl weathered | 1 | 41 |
| air.wgsl air_at | 7 | 61 |
| air.wgsl veil | 1 | 61 |
| air.wgsl lamp | 1 | 61 |
| air.wgsl vs_speck | 6 | 61 |
| air.wgsl speck | 2 | 61 |
| clouds.wgsl showers | 2 | 41, 56 |
| clouds.wgsl clouded | 3 | 56 |
| clouds.wgsl cloud_shade | 2 | 56 |
| common.wgsl pack_shape | 1 | 0 |
| common.wgsl hash | 2 | 0 |
| common.wgsl noise | 3 | 0 |
| common.wgsl sound | 1 | 0 |
| common.wgsl band | 1 | 0 |
| common.wgsl roof_snow | 1 | 26 |
| common.wgsl free_of | 2 | 0 |
| common.wgsl drift | 3 | 42 |
| common.wgsl meadow | 1 | 4 |
| common.wgsl stepped | 1 | 0 |
| compose.wgsl shown | 1 | 42 |
| compose.wgsl swell | 5 | 42 |
| compose.wgsl fs | 4 | 42 |
| ether_mote.wgsl vs | 5 | 64 |
| ether_mote.wgsl dust | 14 | 64 |
| ether_pour.wgsl rnd | 1 | 64 |
| ether_pour.wgsl flow | 4 | 64 |
| ether_pour.wgsl source | 2 | 64 |
| ether_pour.wgsl hole | 5 | 64 |
| ether_pour.wgsl bleed | 6 | 64 |
| ether_pour.wgsl rise | 5 | 64 |
| ether_pour.wgsl boot | 9 | 64 |
| ether_pour.wgsl bend | 4 | 64 |
| ether_pour.wgsl vs | 12 | 64 |
| ether_pour.wgsl dark | 3 | 64 |
| fx.wgsl vs | 1 | 0 |
| fx.wgsl gap | 1 | 0 |
| fx.wgsl fs | 14 | 52, 57, 61 |
| grain.wgsl square | 4 | 20 |
| grain.wgsl vs | 3 | 0 |
| grain.wgsl vs_body | 17 | 20, 26, 49, 52 |
| grass.wgsl vs | 3 | 24 |
| land.wgsl earth | 18 | 4 |
| land.wgsl lies_to | 6 | 4 |
| land.wgsl shore | 6 | 4 |
| land.wgsl worn | 1 | 9 |
| land.wgsl fs_land | 9 | 4 |
| level.wgsl vs | 2 | 2 |
| level.wgsl ragged | 3 | 40 |
| level.wgsl ripple | 2 | 42 |
| level.wgsl sooted | 3 | 7 |
| level.wgsl waves | 8 | 18 |
| level.wgsl foam | 2 | 18 |
| level.wgsl fs | 32 | 1, 3, 13, 14, 18, 23 |
| level.wgsl fs_box | 1 | 1, 3 |
| level.wgsl covered | 11 | 25 |
| level.wgsl grown | 9 | 25 |
| level.wgsl broken | 7 | 14, 15 |
| level.wgsl solid | 2 | 42 |
| level.wgsl lying | 28 | 19, 26, 42 |
| light.wgsl fs | 9 | 62 |
| rock.wgsl hash3 | 1 | 3 |
| rock.wgsl lumps | 1 | 3 |
| rock.wgsl block | 3 | 3 |
| rock.wgsl thrown | 3 | 3 |
| rock.wgsl rock | 19 | 3 |
| rock.wgsl notch | 3 | 3 |
| rock.wgsl fs_cave | 16 | 3 |
| sky.wgsl crowns | 2 | 44 |
| sky.wgsl sunlit | 1 | 44 |
| sky.wgsl curtains | 1 | 56 |
| sky.wgsl lanterns | 7 | 55 |
| sky.wgsl stars | 7 | 56 |
| sky.wgsl heavens | 9 | 56 |
| sky.wgsl beyond | 6 | 56 |
| stream.wgsl fs | 26 | 43 |
| stream.wgsl falling | 17 | 43 |
| stream.wgsl soak | 2 | 43 |
| swarm_draw.wgsl draw | 1 | 64 |
| swarm_step.wgsl curl | 5 | 64 |
| swarm_step.wgsl advance | 1 | 64 |
| weather.wgsl weather | 17 | 41 |
| weather.wgsl heaped | 2 | 26 |
| weather.wgsl lies_built | 1 | 26 |
| weather.wgsl lies | 8 | 26 |
| broke.rs | 1 | 0 |
| camera.rs | 9 | 0 |
| ether.rs | 52 | 64 |
| flame.rs | 2 | 20 |
| flies.rs | 9 | 45 |
| flung.rs | 1 | 64 |
| fx.rs | 26 | 61, 64 |
| fx/ground.rs | 11 | 52, 61 |
| fx/open.rs | 11 | 45 |
| grains.rs | 2 | 0 |
| grass.rs | 8 | 24 |
| hands.rs | 10 | 0 |
| heaps.rs | 3 | 69 |
| joists.rs | 7 | 39 |
| level.rs | 17 | 13, 38, 39 |
| lib.rs | 19 | 0 |
| pages.rs | 1 | 0 |
| pools.rs | 2 | 42 |
| scene.rs | 33 | 21, 33, 50, 51, 52, 57, 59 |
| streams.rs | 10 | 0 |
| swarm.rs | 7 | 0 |
