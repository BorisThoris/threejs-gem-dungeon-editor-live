# Gem Dungeon

A first-person 2.5D pixel-art gem heist, in the manner of Doom, where everything is made of pixels you can knock loose. Three floors down; the way to the next one costs three gems, then five, then seven. Every gem
you lift rouses the Warden that walks the halls, and whatever you are still carrying when you climb out is what you got
away with.

Rust and [wgpu](https://wgpu.rs), one codebase, two builds: a native executable for Steam (Direct3D 12 or Vulkan) and
WebAssembly for the browser (WebGPU, or WebGL 2 where there is none).

## Playing

| | Keyboard and mouse | Controller |
| --- | --- | --- |
| Move, run | WASD, Shift | left stick, LB |
| Look | mouse | right stick |
| Right hand, left hand | Left click or R, Q | RT, LT |
| Kick, jump, crouch or slide | F, Space, Ctrl | Tap R3, A, B |
| Guard, parry or special | right click or U | RB |
| Next weapon | T or mouse wheel | Tap Y |
| Heavy move or draw a bow | V | hold Y |
| Quick action, chosen in Arms and runes | Z | hold Back |
| Interact, hold to pick up an oversized weapon | E | X |
| Raise or lower the lantern | `~` | Hold L3 and press A |
| Bar a doorway | B | Hold L3 and press B |
| Draw or stow a weapon | 1 left, 2 back, 3 right | Satchel |
| Stow all weapons | H | Satchel |
| Ready a belt item, again to put it away | 4 to 7 | D-pad |
| Open the satchel | Tap I | Tap Back |
| Take the satchel off or put it on | Hold I | Hold L3 |
| Cycle map, pause | Tab or M, Esc | Hold L3 and press Y, Start |
| Throw held weapon | G | Hold L3 and press X |
| Throw a supply | Tap Y, hold it to throw farther, or Pause, Satchel, Throw | Pause, Satchel, Throw |
| Work ether: tap to use, hold for the next power | C | hold L3 and press RB |
| Mark a room | J | Hold R3 |
| Drop a key, or gear in use | X | Hold L3 and press LT |

Tap **I** to set the satchel down and open it. Left-click a weapon’s name to draw it into your left hand, or right-click for your right hand. Use the **L** and **R** buttons on touch or controller. The button marked **B** beside a weapon’s name, for back, secures an oversized one diagonally across your back. Choose **Close and wear** to take the bag with you or **Leave here** to set out without it. The satchel shows the weight you still carry and how it affects your run.

Press **1**, **2**, or **3** to draw or stow that slot’s weapon. **H** puts your weapons away so you can fight with your fists. A weapon still weighs the same when you sheath it. To lighten your load, leave weapons in courtyard storage or intentionally set them down. Hold **Interact** to pick up or swap an oversized weapon.

Select a belt slot, or choose **Equip** on a supply under **Satchel** in the pause menu, to ready it. Use the right-hand action to use it. Selecting the same belt slot again puts it away.

While unarmed, tap a free hand’s action to punch or hold and release for a power punch. Use **Left click** or **R** for the right fist and **Q** for the left fist. On a controller, use **RT** and **LT**. **Right click** or **RB** raises a ready shield or shoves with a free hand. On touch, use **Punch**, **L punch**, and **Guard** or **Shove**.

Touch has dedicated **Throw**, **Jump** and **Low** buttons. The attack button reads **Use item** when you have an item ready. Options includes left-handed touch controls, controller stick dead zone, keyboard remapping and hold or toggle for sprinting.
You can carry two shields or two torches, or move your lantern to either hand. A lit torch can relight the one in your other hand.

Press Tab to switch from the corner map to a see-through map, then hide it, then bring it back. Play continues.
The turquoise arrow points where you look. The white dot is your aim. For the full map and its key, choose Map in the pause menu.

Tap Guard to parry, hold it for a weapon special. With a shield ready, Guard raises it.
On touch, Guard shares a position with Heavy, which is available when you equip a bow or firearm.
Every key can be changed in Options. The two mouse buttons and the controller’s buttons cannot.
**Fewer buttons** in Options is off at first. With it on, **Interact** also bars the door you face when there is nothing else to use, and **Next weapon** puts your weapons away after the last one. The usual keys still work.
Touch controls appear when a finger does. F11 is fullscreen. F1 opens the developer tools in a run of your own: a big bomb, a dig,
god mode and more. The run is kept as it was before the first of them, and what follows is not counted.

What there is to know, and the game never says outright:

- **Sound walks the floor plan.** A dash carries eleven tiles round corners and through doorways, a step barely two. A
  barred door still lets it through; a wall does not.
- **Light cuts both ways.** A raised lantern shows the far wall and shows you to everything. Lowered, it hides you, and
  cracked walls and the gems in the rock show themselves.
- **Powder is loud.** A flintlock stops a Bonehand across a hall, and tells the Warden which hall. Charges come out of
  chests, barrels and the armed dead.
- **Follow the chain.** Below the first floor a wall bow may hold a bomb, a sac of bile or a round stone. Cut the chain,
  or pull it when a guard crosses the row. Fire cuts a bomb’s fuse short. Bile eats the iron it lands on. A pillar can
  stop a rolling stone. Use the bow up close to take the bomb, drain the sac or lower the stone.
- **Nothing is wasted.** What you cut or shoot off a creature is still there, pixel by pixel. Look at it from close by and it
  runs into your purse, where it loads an empty gun, feeds a dry lamp, and enough of it is another life. Leave it, and it
  crawls back to what it came off, or finds the others and stands up.
- **Light holds loose pixels still, fire ends them.** Torches and braziers can be kicked over or shot down; wood, cloth and
  bone carry the fire on. A blade through a flame stays lit a while.
- **The Warden can reach into your purse.** Drive it off and you get back what it took.
- **The floor's teeth bite anyone.** Lure or kick the Warden onto spikes twice and it runs. It learns after that.
- **The floor loses patience.** Time and alarm are heat, and heat sends for a thief, something with wings, and at last
  something that does not use doors.
- At the last stair the Keeper kneels only for a blast. Beyond it: climb out, face the Crown Warden, or go round again at
  double the danger with everything you carry.

### Outfits, arms and runes

Open the satchel at the entrance and choose **Outfits and runes** before taking any gems. Read the cost on the right
and press **Take outfit** to choose once. The Ferryman gives up four places in the bag for a staff and at least 30
ether. The Lamplighter gets a bow, six shafts, a water bulb and a knife, but the lamp leaks. The Bellbreaker gets a
greatsword and two fewer places. Walk on to keep the sword and pistol. You can buy other arms later at a bench or shop.
An outfit sets what you start with. You can change weapons and fit runes with any of them.

**Try before you choose.** One row above the Ferryman is the **Practice yard**. Take the crook to the spill in front
of you, shoot the hanging lamp or cut the chain above the scale to open the bars. Try the knife against the guard. Open Pause and choose
**Return to run**. Your run waits exactly where you left it. Practice supplies and discoveries stay in the yard.

**Compare finds.** The yard gives you two crooks. Open the satchel and choose **Compare finds**. Try a cast,
swap crooks and cast from the same spot. Compare reach and the width of the stroke. A negative wind or rest
time means a faster weapon. **Inspect find** shows the parts, inscription and any special condition.

In the dungeon, look for intact weapons on the ground after a fight. Take one up or open a chest, then compare
it with the same kind of weapon in your bag. **Take** fits the new parts and keeps the previous marked set as
a spare. You can carry eight spares. **Next** cycles through them. **Salvage** destroys the selected spare and
gives you grains of its material. Swapping parts leaves wear, temper, fittings and ammunition on the frame.

**At a smith or shop**, hold the kind of weapon you want. Pick **Stock** to cycle through materials. Smith’s
choice takes 80 iron grains and lets the smith choose the material. Choosing your own takes 80 grains of that
material. **Forge** also costs 12 ether. It puts the result in Finds so you can compare before fitting it.
**Hone** spends 30 matching grains and 5 ether to raise quality by five, up to 100, at most three times.
Honing never repairs a break. **Inscribe** spends 40 gem grains and 20 ether to replace a mark. You can erase
it for free. Each use still needs ether. A rune you armed yourself goes first. Turn on **Keep ether** to
save your reserve for deliberate casts.

The same button reads **Arms and runes** once you leave. Up and down browse the list. Left and right jump between
sections. On glass, slide the list and tap a row to read it. Applying a change lets the world take one
step. Pick **Set Quick** to put a marked action on Z, a long press of Back or the Quick button on glass. For example,
put **Use** on Quick and change the tool it uses in the row above. Options lets you turn off help with aim on a pad
or touchscreen, or make Heavy a switch while drawing a bow.

**Try a spell.** Take the Ferryman to a spill. Look down at the patch where you want the liquid to gather, then attack
with the crook. Draw costs 8 ether, Set costs 14 and joining them costs 4. For 26 ether the liquid comes together and
then freezes. Reverse the strokes and Set gets there first. See **Handbook → Runes** for patterns you have worked.
Choose **Rehearse here** under Patterns to check the aim before you cast. It assumes a projectile would hit the
mark now. The plain powers on C or RB still work separately.

| Fitting | What it does | Ether |
| --- | --- | --- |
| First, Then | Draw gathers, Set chills, Mend repairs with stock, Stoke carries heat, Thrust pushes, Loose strains a fastening | 8, 14, 16, 10, 10, 12 respectively, plus 4 for a second stroke |
| Point or Line | Work where you aim or along the way there | 0 or 4 extra |
| Foot | Plant the staff, step clear and wait for weight. Come back to lift it | 4 extra, paid when planted |
| Impact | Arm one stroke for a blow or projectile. A shot pays when it leaves, even on a miss | 4 extra |
| Cut | Narrow, broad or a sieve that draws one liquid | 0, 8 or 4 extra |

**Staff heads** cost 40 grains apiece the first time you make them. Wood gives the crook a longer draw. Gemstone
widens the Glazier’s line of cold. Iron makes the Bell staff more sensitive to weight or gives the Collier’s fork room
for three coals. Fill it by a flame or from a raised lamp. Stone makes the Mason’s rule. Plant it beside a failing load
and it holds the weight until you lift it.

**Eating a gem** adds 50 ether. Reaching 100 when wounded pays for a life. Check how much will be left, the stair
price and the bomb before you agree. Quick cannot confirm a risky bite. Choose **Eat it anyway** in the satchel to
go ahead. Eating takes eight tenths of a second. Press Eat again to stop before the gem is spent.

**Chain three attacks.** Click the left mouse button three times. You can tap the next two attacks during
the first swing or time each click as the weapon comes back. You have a little under half a second after
recovery to continue. Holding the button repeats the opening attack. Shoving, switching weapons or being
staggered breaks the chain. Heavy keeps its own move.

| Weapon | Second click | Third click |
|---|---|---|
| Greatsword | Back sweep | Whirlwind cuts all the way around you |
| Quarry maul (warhammer) | Haft sweep | Hammer wheel throws nearby enemies outward |
| Sword or axe | Returning cut | Cross cut or felling cut |
| Bill or flail | Return sweep | Wide reap |
| Spear | Butt sweep | Long thrust |
| Knife or pick | Reverse cut or hook | Heart stab or spike |

The camera stays on your aim. A solid object can shelter a foe on one side while the swing carries through
on the other. Each blow uses the weapon’s own balance and can discharge one impact rune, even in a crowd.

**Arms and armour.** Thrust with a greatsword in a doorway and use Heavy for a long cut in the open. When a maul
catches a loose stone, Attack lifts it and Kick sends it away. Try a bill to pull a piece close, a seam knife at a gap
in armour or a pick to open a hole. At the counter, lay down old plates before buying another suit for two gems.

Take an intact weapon and iron to a counter for a fitting. The maul takes a ringing clapper for 36 iron or a broad
shoe for 48. Pull the clapper out for a rattle. The knife takes shears for 24 to catch and cut a chain. A sliding
weight for the greatsword costs 40. When it jams, a smith can reset it for 8. Removing a fitting returns half its iron.

**Bows and powder.** Choose a head, hold Attack to draw and release to shoot. Kick cancels the draw. Cut three
shafts from 40 wood or recover a whole shaft after it lands. Water, bile and balm each need a filled bulb. The Glass
Clerk takes a bulb and powder. The Ram rolls a stone, made from 120 stone or picked back up. Load the Bailiff one
chamber at a time for one charge each. Kick to interrupt. An empty flintlock or blunderbuss can spend 8 ether per
shot. Choose **Keep ether** to save it. For a steady Surveyor shot, stand still behind a raised shield or face
a nearby table, crate, anvil or barrel. Moving spoils the rest. A tow arrow uses one oil from a raised lamp. After
the final bulb or the last usable oil, the bow switches back to a broadhead.

**Use the room.** Choosing an outfit can add hanging loads above the scales in the Counting House, a low roof
near a forge, a crate downstream of a sluice, a pot over quicklime or a bell beside a hanging lamp. A suspended
stone puts no weight on the pan until it drops. Strike the bell to draw attention or break its clapper to silence
it. A plank lets you stand your shield in a dart lane. Take the shield back when you leave.

**Tools.** Clamp a chain to stop a pull, or use the winch on a chain or loose piece. Drop a stone or a found weapon
on a plate. A door wedge or folding prop takes a plank. Return to take it back. Shutter a lit lamp to hide its light.
Aim at a deep pool to fill a bulb, then at bare ground to pour the selected liquid. The listening cup points the way
the last sound came round the corner, for four seconds.

## Working on it

```
cargo run -p gem_dungeon --release                     play it
npm test                                              five gameplay checks
npm run test:changed -- --dry                          inspect affected checks before queueing
cargo run -p gem_art --bin bake --release              bake the art again (assets/)
cargo run -p gem_dungeon --release --example capture -- shot out.png --seed 7 --at 12
npm run build                                          the web build, into dist/
npm start                                              the same, served on http://127.0.0.1:4116
cargo build -p gem_dungeon --profile ship              the desktop build players get
```

[Testing rules](docs/TESTING.md) cover named cases, quick groups and full releases.

`ARCHITECTURE.md` says where things are and why. `steam/README.md` is the way to a Steam release.
