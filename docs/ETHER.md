# Ether: what everything is made of

The living design of the matter in this game. It says what is there, why it is that way, what it costs, and what comes
next. Change it in the same commit as the rules it describes. Numbers are in the code it names, not here.

The brief it answers asks for a Three.js engine. The game was rebuilt in Rust and wgpu before the brief was taken up, so its
principles are applied here and its engine advice is not. Everything runs in the browser too, down to WebGL 2.

## 1. What there was, and what was missing

Kept as it was, because it works:

- Creatures are blueprints of grains 1/24 of a tile wide (`gem_matter`), and a body is which of them are still there.
- A cut goes along the real swing, a ball bores a hole, and what loses its hold on the heart falls off (`Body::loose`).
- Loose grains are worth something, fly, lie in heaps, creep home, burn, and can be taken into the purse. Worth is conserved.
- The simulation is 60 steps a second, deterministic and without graphics, so bots can play whole runs as a test.

Missing: a grain's stuff was only a colour and a yes or no to fire. Every blow took the same number of grains whatever it
met. A missing limb was known to the rules by its zone, creature by creature. Furniture had one hit in it. Nothing ran.

## 2. The parts

| part | owns | file |
|---|---|---|
| Bank | every stuff: hardness, tinder, gloss, glow, how it runs; what two do when they meet | `matter/src/bank.rs` |
| Anatomy | what each figure can do, which places it does it with, and what runs in it | `matter/src/anatomy.rs` |
| Blueprint | where grains are, their stuff, zone, neighbours, and whether they are worn | `matter/src/grain.rs`, `foes.rs`, ... |
| Body | which grains are left, how hot, how much is still to leak out | `core/src/ether.rs` |
| Blow | `carve`: the one way anything is cut, creature or furniture | `core/src/ether.rs` |
| Pools | what lies on the floor, how it spreads, dries, burns, sets, carries a charge | `core/src/wet.rs` |
| Props | furniture that has been hit or is burning; what was in it | `core/src/props.rs` |
| Lost | a weapon out of its owner's hand, still whole | `core/src/lost.rs` |
| Building | marks on walls, what is cracked, pillars and the roof they hold; plain doors | `core/src/building.rs`, `doors.rs` |
| Heat | how warm a grain and a pool are, and what that does | `core/src/heat.rs` |
| Gear | the player's own edge, plates and lantern | `core/src/gear.rs` |
| Made rooms | rooms whose stuff is the danger and the way out | `core/src/made.rs`, `delve/dress/stock.rs` |
| Minds, Salvage | what a creature does with what is left of it and with what lies about | `core/src/minds.rs`, `salvage.rs` |
| Finding out | what the player has seen, and whose fire it was | `core/src/learn.rs`, `blame.rs`; the words in `ui/src/lessons.rs`, `handbook.rs` |
| Growth, Appetite | what spreads and lives on what; what small creatures go for | `core/src/growth.rs`, `appetite.rs` |
| Craft, Powers | what the player has salvaged, what is bound to an edge; Set, Draw and Mend | `core/src/craft.rs`, `powers.rs` |
| Beings | creatures that are only a blueprint, an anatomy and a row | `core/src/beings.rs`, `matter/src/beings.rs` |
| Secrets | what is hidden on a floor, seams of ore, and rooms where something happened | `core/src/secrets.rs`, `matter/src/ores.rs` |
| Coffers | what somebody shut up, in what, and how one gets at it | `core/src/hoard.rs`, `matter/src/cases.rs`, `tuning::hoard` |
| Wonders | what there is one of in a run | `core/src/wonders.rs`, `matter/src/wonders.rs`, `tuning::wonders` |
| Fate | why the player died, what would have helped, what is paid for trying | `core/src/fate.rs`, `ui/src/reckoning.rs`, `tuning::fate` |
| Satchel | which place on the belt a thing has, and which are empty | `core/src/satchel.rs` |
| Halls | how a floor's rooms are cut, joined and given a purpose | `core/src/delve/halls.rs`, `delve/house.rs` |
| Senses | feet, traces, smoke and what is under strain; how stuffs sound | `core/src/tread.rs`, `traces.rs`, `smoke.rs`, `groan.rs`, `audio/src/touch.rs` |
| The Crown | the last fight: plates, fire, what feeds it, and what is under it | `core/src/crown.rs`, `gap.rs` |
| Gods | whose law is what, and by what name people speak of them | `core/src/gods.rs` |
| Flow | what runs, what rests on what, gates and what is behind them | `core/src/flow.rs`, `store.rs`, `support.rs`, `events.rs`, `matter/src/holds.rs` |
| Roofs | what a roof stands on, and how much of what it can bear is asked of it | `core/src/frame.rs`, `tuning::frame` |
| Falling apart | pieces of what stood about: how they come loose, fall, break and lie | `core/src/shards.rs`, `matter/src/breaks.rs` |
| People | those who live above: where the hour has them, what they deal in, who hurt them | `core/src/folk.rs`, `matter/src/folk.rs` |
| Home | what the place above remembers, as one line of text; the house that shows the records; the hooks that show who came back | `core/src/home.rs`, `house.rs`, `hooks.rs` |
| The place above | the country, its ways down and up, what a dive takes along | `core/src/land.rs`, `core/src/ways.rs` |
| Inspector | what is under a line of sight, and the colours the lens shows | `core/src/inspect.rs` |
| Assay Room | one of everything, a workbench, and why it happened | `core/src/lab.rs`, `bench.rs`, `tries.rs`, `why.rs`, `scene.rs` |

**A stuff** is one byte on a grain and one row in the bank. What can change about a grain is kept apart from what it is:
whether it is held, its heat, its worth. Who it belongs to is a third thing, and is only ever its place in a blueprint.

**A blow** has a budget: a share of the grains it meets. A grain of the body itself costs one, because the balance of the
whole game was made in those. What is worn, and what somebody built, costs its row's `edge` or `ball`. So armour is not a
number on a creature: it is iron in the way. When it is gone it is gone, on that side.

**An ability** comes from the attached grains in the places that do it. Each leg bears its own share of the weight
(`stance.rs`). A creature leans over the one it has and comes down onto its body and arms as they lose support. A cut
that takes away its footing starts the fall from the pose and speed it had. The joints take the weight, meet the ground
and pull towards the stance the remaining parts can hold (`tumble.rs`). The material under it determines how quickly
it can turn and gain speed. A crawler pulls itself in the direction it faces. A Harrier that loses lift in a dive falls
with the motion it already had and can scrabble on its surviving legs or wings once it lands.

A creature needs the right limb, grip and footing when it starts a blow and when it releases it. Losing them can break
the windup. A sword, shaft, shot or boot aimed at a changed body looks for grains still attached in the same pose that
is drawn. The ground and cover can come between. A powder shot still has some help along the sight against an intact,
upright foe.

The room stops the parts that reach it, including a hand or weapon on its way out. A joint gives before the trunk does,
and a blocked striking part cannot finish its blow. The same contact pose serves the eye and the tools that hit it.
Creatures meeting on foot make room according to their breadth, weight and the footing they have left. A hard meeting
takes balance and begins a recoil. The room and the edge of the ground decide where that shove can go.
The [creature contact guide](CREATURE-CONTACT.md) covers the research, contact model and verification cases.

**A meeting** is one row in `MEETINGS`: two stuffs and one of quench, light, set, eat. Nobody writes one: the laws (`matter/src/laws.rs`) fill the table from what each stuff is. A new stuff needs an entry in `props::holds` before a barrel can hold it. One with a `flow` and a row
there works in barrels, wounds, pools and fire at once, and that is the test of any further rule: it goes in the bank or
it says why not.

**Heat.** Every grain has one heat. Up to 200 it is only how hot the grain is; above that it is alight, and only what has
tinder ever is. The bank says how readily a stuff takes warmth, passes it on, and what it melts or freezes into. Anything hot
enough counts as fire to whatever it touches, so hot iron needs no rules of its own: it lights oil and melts ice through the
same table as an ember. Iron that meets water is `Temper`: cold at once, and brittle for a while. A pool has a temperature,
followed only while it is frozen or chilled, and turns where it lies, as deep as it was. Cold comes from creatures.

**Damp, dry and frozen (`gem_matter::damp`, `gem_core::soaking`).** Every stuff says in its row (`Stuff::soaks`) how much it holds, how fast it drinks, passes on and dries, and how brittle it is dry, soaked, frozen, and frozen while soaked. A body keeps a `Damp` for each patch of some eight to forty grains, and only once something has wetted, dried or frozen it: untouched it keeps nothing, and when all of it is at rest again that is forgotten. From it follow, with no question asked of what the thing is called, how much a blow takes, whether it catches fire and how fast it burns, how it looks (dark and glossy, pale and crazed, rimed) and how it sounds when struck. What soaks it is a stuff like any other: what it is full of, and one thing mixed into that. Pieces that come off are as damp as what they came off. Ask with `body.damp(i)`, change with `body.dampen`; a new stuff needs a row, or it does not compile. The law also answers how much heavier a wet thing is, whether it carries charge, whether it swells, heals or is killed by what it drank, but no rule asks that yet. So far only the lab wets anything: `soak`, `dry`, `freeze`, `leaf`.

**The building.** Walls keep what is done to them, as a bounded list of marks in the World. A few on most floors are cracked,
chosen after generation and only where opening them passes no lock and no edge. A tile changes in one place, `Floor::open_up`,
and whoever has worked something out from the tiles compares the length of `Floor::opened`. A pillar is a body like furniture;
when too little is left it warns, and then what it held comes down on whoever is there. A plain door becomes a body when it is
first struck or lit. The leaf is not the lock: planks, grates and vaults are untouched by it.

**What a wall shows** is the outside of what it is made of. `matter/src/lay.rs` answers for every place in a wall, and for every depth behind its face, which grain lies there: its colour, how it leans, what light it gives off. It is one function of the place and the look and keeps nothing, so a wall that is mended is the wall it was. The ways of building are in `lay/`; so far Stone's is the only whole one, and the other looks have their insides there while their faces are still pictures. The card cannot ask a function in Rust, so `render/src/laid.rs` writes the answers down once, at the start, as pages of grains, eight tiles to a page: the face and three depths behind it. That is a copy, never a source. `broken` in `level.wgsl` takes a hole's inside from the page of its depth, and `broke.rs` gives the chips that fly off the grain that lay there. The tests in `laid.rs` hold the pages to the function, and the example `agree` holds the card to it, point by point.

**The player** carries what is made of the bank's stuffs, and it goes the way of everything else. A blade loses its edge on
whatever is as hard as itself, and bites armour less for it, bone as well as ever. Plates off the dead stand in front of the
hearts and are chipped away; fire does not care about them, and everything hears them. The lantern is glass, and leaks oil that
burns like any other. Coals and a little ether put it right, or a shopkeeper does.

**The kick (`kick.rs`).** The boot goes forward. What it meets and the kicker share the speed by their weight. A light creature flies and a heavy one sends you back. A wall, spikes, a fall or another body can hurt what you send flying. A friend can go over an edge, but the fall leaves at least one heart. A statue tips over its foot, an empty barrel rolls away and a wooden door swings open if its latch cannot bear the blow. The latch tears out with a few splinters and the leaf stays on its hinges. A hammer chips the leaf where it lands. Heavy vault, bone and furnace doors slide into their jambs, the cistern sluice lifts, and trap grates drop from above. The boot is out in about an eighth of a second. If it meets something, the two materials ring at contact and the recoil follows what comes back through the braced leg. A creature that leaves its feet loses the blow it was winding up.

**What each hand holds (`wield.rs`, `shields.rs`, `torches.rs`).** The right and left inputs each have a grip and a recovery clock.
A late tap can wait for the other arm to finish its stroke. The satchel can pass a shield, torch or lantern between hands.
Two shields keep their own holes, and a blow approaches the nearer one first. A torch brings its own light and spends its own fuel.
A two-handed weapon has a hand on each grip. Drawing it lowers the lantern, and taking up a light or shield lowers the weapon until the next blow.
A draw follows where the weapon is stored. The satchel can replace either hand’s weapon, and a separate shoulder strap carries one oversized weapon
diagonally. Quick slots remember the left, back and right weapons. Sheathing keeps the weapons, their wear and their carried weight.
The satchel shows carried weight, which equipment and movement read from the same kit.
Set down a long weapon from either hand in Arms and runes. With no keys to drop, X also sets down the active spear, staff or bill.
An intact weapon on the floor stays there with its wear, forge work and fitting. Use takes it up again once it settles.
Keep another usable weapon when setting one down. A planted staff has its own recovery action.
The same choices go through the tape and the party. A forged slash or a heavy sweep follows the motion of the held weapon.
Its length and shape come from the same pattern as the picture. The edge enters where it touches, and hard armour can throw it back.
A block jolts the shield arm that caught it and opens a short counter with the weapon in the other hand.
An intact crate can catch the edge on its way to a low target. A swing that clears the crate can still land.
At close range a thrust can line up with a body already under the sight. Cover and shields test that same line.
The held point moves onto that line through extension, holds there at impact, then withdraws with its grip.
A point through a gap spends its force on the body. A square hit on plate can skid and throw the point back.
The weapon recoils when hard material stops it. Stone pushes it back more sharply than wood.
The hands draw the weapon inward near a wall or solid obstacle. A wide swing can catch the wall on the weapon side
before it comes round. A thrust, a pick stroke or a blow aimed into the wall can still meet what is directly ahead.

**What a hand can do (`arsenal.rs`, `strokes.rs`).** The hand draws back before it strikes. A kick can check a heavy
blow early. A low roof checks it later, after the time is spent. The blade meets bodies and solid furniture in the order it crosses them.
Tap the attack button to release a light hit. Hold it until the aiming bar fills to draw the weapon further back.
An ordinary light sword or axe stops where its edge first meets a body or solid furniture. A cut above a crate leaves it whole.
Linking light blows gives a return cut and a finisher. They follow the height and direction of the held weapon. The spear sweeps with its butt and the pick finishes with the narrow side of its head. The Greatsword and maul can catch a body behind the player during their final turn.
A charged sword or axe sweeps across the body and can carry through an exposed foe. A charged spear, Greatsword or knife drives its point into the first thing in the way.
The maul's charge comes across at waist height. Its right-click special is the overhead blow that catches a low roof.
With a melee weapon, tap right-click just before a frontal weapon strike to parry, then attack while the enemy reels for a fast riposte.
On contact the weapon recoils in the catching hand. Two gold ticks below the sight mark the opening for a counter.
Hold right-click past the parry to commit to the weapon's heavy move. A ready shield takes that button and comes up instead.
The Guard key and right bumper do the same thing.
Tap the offhand key for a left-hand light hit. Hold and release it for a charged hit with that weapon.
The same key works a left-hand torch, lantern or shield immediately.

A guard stops it and a cut through flesh leaves less for the next body. When a head takes hold of a loose piece the hand
keeps its number. On the next stroke the piece must still be free and in reach. Its weight decides how far it goes.

**What leaves the hand (`shafts.rs`, `ball_line.rs`).** A shaft carries its head, its speed and any stroke paid for when
it left. The bow rises beside the sightline as the string takes its weight. Hold Attack to draw and release it to shoot. Hold Guard during the draw to focus the view on keyboard or pad. Lifting Attack still looses the shaft while Guard is down. Kick lets the string down without spending a shaft.
The string comes forward before the drawing hand and the hand returns below the bow. A full draw sends the shaft farther before it drops.
It tests each short stretch of flight against furniture and bodies as they stand. A shot can go over a crate or through a gap, and strikes the first surface it reaches. A point leaves a narrow wound in wood and can lodge there or in flesh. A hard shot can catch exposed bone, and a shaft in a creature follows the part it struck.
Hard surfaces turn a shaft away and filled bulbs spill at contact. Use recovers a whole shaft within reach once it lies still.
The flintlock rises sharply, the blunderbuss puts its weight back against both arms, and the Ram drives low.
The Bailiff returns quickly between its two shots. The Surveyor stays close to the sight when braced. The Glass Clerk gives a short snap.
The flash and the trail through the air begin at the fitted muzzle in either hand. A friend's shot can be heard without moving your view.
The Ram and Glass Clerk settle after a shot and wait for the next load.
Powder smoke starts below the sight and drifts away on the side of the hand that fired. It still hides what passes through the cloud.
A chamber holds its powder once
it closes. Loaded powder counts against what will fit in the bag. The sights and the discharge of a gun ask the same
question of the wall, the loose pieces and anybody in the way.

**What pays for a spell (`runes.rs`).** The ether that buys back a life also pays for strokes. A whole gem is spent
only at the end of a bite. The price of both strokes must be in hand before the first can work. The second finds what
the first left, and a stroke that finds nothing to work on costs nothing on a direct cast. A staff in hand gathers for a
moment before the first stroke, and for another before the second. Each is paid for as it lets go. A wound, a fall or
another weapon in hand breaks it off, and what has not let go is free. An arrow takes the whole price
with it even if it misses. A rehearsal works on a copy of the room. The practice yard has its own floor, purse and book
and leaves all three behind.

**Creatures make do.** What one does next is asked of its body and never of its name. With a weapon and a hand it strikes, with
an arm it rakes, with neither it rams, and from the ground it leaps, each drawn back for before it comes. What lies about goes
into the places its own blueprint has: a dead one's sword or a table leg into the hand, iron onto a Husk's back. The bank says
what each will not step in. They go round it or wait, and after three seconds go through.

**Made rooms** are plain rooms with sleepers in them, given one stuff. Nobody is added for them, and a room that will not take
one is left as it was. What lies there keeps off the doorsteps and leaves a dry way between the doors and to everything worth
having.

**What lives without you.** Some stuffs grow. Creeper and fungus stand in cells like a pool, in a map of their own, so they can
stand over a pool and drink it. What they live on, what eats them and what burns them are rows of `MEETINGS`; how they hush,
shine, hold and burn is `Row.grows`. They spread only to a cell where there is food, and a few cells are looked at in a step.
Small life has appetites: `APPETITES` says who wants what, from how far and what they do with it, and one rule reads it. What
is eaten is not gone: a creature keeps the grains in its maw until it lets them fall or is cut open. A made room that nobody
has entered stays as it was left, so whoever walks into the rot walks into the middle of a meal.

**Working matter.** What the player breaks loose is theirs to keep: a grain off a wall or a thing goes to the store, one off a creature pays ether and goes there too
(`craft.rs`), at most 600 of each stuff. At a forge, an anvil or live coals a stored stuff is bound to the edge of the blade in
hand, and what it then does is its `Hone` row in the bank: how it bites, cuts, weighs, chips, blunts and shatters. Oil and bile
are coats, taken by dipping, and are used up. Three powers (`powers.rs`) are paid for in ether. Set stills what runs, burns or is
hot; Draw pulls what is loose; Mend regrows bonds, whoever they belong to. Each asks the bank and the anatomy what it has met,
never a name. Nothing is made from nothing: what Mend regrows is written down in `sim.owing`, and salvage pays that first.

**Creatures that are only rows.** A golem, a clockwork guard and a slime have no mind of their own: each is a blueprint, an anatomy
and a line in `core/src/beings.rs`, and hunts as a Bonehand does. The anatomy says what is odd about them, and the rules ask it,
never the name. `hard`: all of it costs what its stuff costs, so an edge is wasted on stone, unless the blow is heavy enough to
crack it (`cracks` in the bank) or fire and water have made it brittle. `mends`: it fits loose heaps of that stuff where a limb was.
`runs_on`: it goes by so many drops, is slower the fewer are left, and is too stiff in the cold. `shorts`: a charge stops it for so
long. `drinks`: it is made of what it last crossed, and carries, burns, eats iron or freezes as that does. They are put down after
everybody else with dice of their own, so a floor and a run draw the same with them or without.

**Lumps (`core/src/clump.rs`).** A slime is about a dozen lumps, each a part of its own that follows the feet as fast as its sap runs:
oil quickly, tallow slowly. Walls and posts push each lump out by itself, so it presses in round a pillar and closes behind it. Blows
and picture see the same body. At rest in the open, or with nobody near, it is the plain figure and costs nothing.

**Living humanoids.** Townsfolk and Cutpurses need more than a working heart. Losing most of the head or half of the torso ends them even with life left. One useful leg still lets them limp. When too little support remains they fall and stop work, pursuit and theft. A Cutpurse loses its grip on a stolen gem when it falls. A blunt blow can knock a townsfolk character down with a sound body. Further blows and continued bleeding can still kill them. Those who die leave their remaining grains in the usual remains, and their death is kept with the saved floor. In the courtyard the Ether Plane reforms the dead at their usual posts after 45 seconds of play. They refuse conversation and trade for 90 seconds after returning. The wait continues underground, and exact saves keep both timers.

**What sets (`changes/cinder.rs`).** A creature whose anatomy says `sets` is made of something that runs, and goes hard where water, blood, ice or cold is at it, the lowest grains first; the heart never does. How much of it still runs is counted from its grains (`Mob::molten`), and its pace, the time it draws back a blow, whether it bleeds, what a blade meets and how it breaks all follow from that count. What has set breaks off in lumps and lets go of whatever it held up. Fire, slag on the floor and its own heart make it run again. Water that sets it is used up.

**Halls.** A room is cut, not picked: `delve/halls.rs` draws the columns and rows of a floor uneven and cuts one of ten shapes to the size it gets. `delve/house.rs` makes a floor a house: a porch, a great room at its heart and up to two wings along firm links, each with a purpose that furnishes its rooms. Rooms that suit each other are joined by an open way with an arch at both ends. A hidden way between ordinary rooms has one cracked wall, so whoever reads a Crack must ask whether a Secret room lies behind it. No floor is wider or longer than 128 tiles, the size of the renderer's map.

**What is there and is not said** (`core/src/secrets.rs`, `secrets/tales.rs`). After a floor is laid out, a seed of its own hides things in
it; the floor is the same with or without them, and nothing the way on needs is among them. A hollow is one or two cells of rock
behind one wall: it answers a knock, bends flames within three tiles, drinks what is spilt beside it, and opens to whatever breaks
walls. Things are stowed in statues, pillars, crates, barrels and old ice, and are in no list of things until they are out. A seam
holds a purse of ether that each way of digging empties at its own rate, so it cannot be farmed. A scene is a room where something
happened, and it is true in the simulation: until somebody comes in, `World::untold` keeps it as it was left. Starting a floor again
puts all of it back.

**A coffer has an owner, and a way in for everyone.** Up to two on a floor, each in a room its owner would have chosen. A key or a wire opens it without harm. Whatever takes its lock off (`Zone::Held`) or its case apart opens it as well, and then glass breaks, and in fire paper and powder are lost. The first knock says what shifts inside. No gem that a floor asks for is ever counted on from one. **A wonder** is laid before secrets and coffers, by dice of its own, one to a run at most: a bell that makes every hollow and coffer answer, once; the bones of a giant; and a roof that is a map of the floor for whoever puts the lantern down. None holds anything to take.

**What the world tells of itself.** Every stuff has a ring (`Stuff::ring`: timbre, pitch, decay, grit, hardness), and a sound is two
rings, a size and a state (whole, cracked, hollow, dragged), packed into the event's one number by `audio/touch.rs`. Feet are events
(`tread.rs`): the stride goes by height, a missing foot makes a limp, and soles carry what they stood in. `traces.rs` keeps char, damp
and frost in the pools' cells; char stays as long as the floor does, and a room that burnt long ago has it from the start. `groan.rs` lists whatever is under strain; anything new that can wear out belongs in
`strains()`. The renderer only reads: traces share the blue byte of the ground picture with the charge, growth has alpha, and smoke is
the red of open tiles.

What is struck off keeps the heat it had, unless it was alight: the blow puts that out. A thief that is shaken by Set, or that
loses its grip, lets go of what it took. Mending a clockwork guard winds it up again. A door that falls in takes its ice with it, and
only what is solid holds a tile shut, so a banner that burns opens nothing.

**The Crown** is a creature like the others, only so big that a blow bites where it is looked at and goes no further. Five plates hang on
straps over a cage with a fire in it. A shoulder takes its arm along, and without arms it rams; without its breastplate the fire spills
slag; without its crown it is blind and listens. Nobody cuts a piece out of the fire or its cage: they take the blow and it is felt. Slag
from the forge and the four braziers feed it. Fed, it strikes sooner and mends; starved, it does neither. Water sets the channel hard,
and makes its hot iron brittle. A ram that meets a pillar brings the roof down on it. No order is needed, and blade and ball are enough.
See `crown.rs`. When it lies, the floor it stood on goes, as thin ground does, but never under whoever looks on, and one sees down into
the dark with grains rising out of it that have no colour yet (`gap.rs`). There is no floor below: nobody can fall, and what goes down is gone.

**The place above.** `land.rs` draws the country over the dungeon as an ordinary `Floor` at depth 0, with a sky for a ceiling and a `Soil` for
each tile. `ways.rs` owns the ways between above and below: which stair leads where, what a dive takes along (`go_under`), and which walls
of the yard have been opened (`Records.open`). A stair leads up only in a run that has a place above. The first dive keeps the run's seed;
every later one is a new dungeon with starting gear. Runs begin in the yard (`Game.hub`, set by the shell). `?dungeon` on the page and
`--dungeon` on the desktop begin on the first floor instead, as a run that plays by itself does unless `yard` is asked for.

**What stands about is solid,** and comes down by what it is made of. After a cut the sim floods from where a thing touches the floor, a wall
or the roof; what is no longer joined to that falls as one stiff piece with its own weight and spin, and so does whatever stands over a
place too thin to carry it. A piece breaks again where it lands, by its stuff: stone into blocks, wood along its length, crystal to shards,
while iron stays whole. Then it lies until something strikes it. Only what was cut is ever asked, and only so much breaks in one step
(`shards.rs`, `tuning::shards`). What a thing does follows from its grains, never from which kind of thing it is.

**Levels.** A floor may have levels. Every tile has its ground: level, a slope, or a flight of steps, and one function
says how high it is anywhere (`heights.rs`). Feet follow it up or down by at most 0.4. What is higher is a wall, and
what is lower is an edge that one goes over. Off an edge everybody falls by the same sum (`falls.rs`). What it costs
goes by the speed they land with, and what they land on takes some of it off: water, growth, a body. Sight, shots and
light meet the same ground, so a ledge hides who is under it. So far only the lab's `levels` hall has them.

**Traversal** (`traversal.rs`). Space jumps, Control crouches or slides, and F kicks. R and Q use the right and left hands. T cycles weapons and `~` tends the lantern. In a browser, N also crouches with the default layout so it can be combined with W. On a pad, A jumps, B crouches or slides, X interacts and clicking the right stick kicks. Hold that stick to mark a room. L3 plus Y opens the map. Hold L3 and press A for the lantern or B to bar a door. Touch has Jump and Low buttons. A jump carries the run into the air, sounds as the feet push off, and allows a short correction. Look down to see the torso and boots of the delver you chose. The same class model supplies the arms around the grips and the boot that comes into view for a kick. Kick in the air to drive the boot forward with your weight behind it. Crouch keeps the head clear under a low roof until there is room to stand. Start low at a run and the floor's grip decides how far the slide goes. Jump towards a lip to haul over it. Jump near an upright rope to grab it, move forward or back to climb, and jump again to let go. Water deep enough to swim carries you with its current. Look down and swim forward to dive, or press Jump to stroke up. Carry weight, plates and wounds change how far and fast you move. The same motions are visible on the other delvers and are carried in saves and tapes.

Open the practice room with `--lab-room course`. From the start, the low passage and kick target are straight ahead, the rope is on the left, the ledge is beyond it, and the basin is to the right past the passage. The capture tool also takes `--lab-room course` and understands `jump`, `low`, `jumpkick` and `stride X Y SECONDS [run] [low] [jump] [kick]`.

**Decks** (`decks.rs`). A deck is something to walk on with room under it: planks, or a slab of stone, tile by tile. It hides, stops shots and shelters from what falls, from above and from below alike. What it bears is the roof's own sum (`frame.rs`, `spans.rs`): it is bent by its own weight and by all that is on it, each by its grains (`heft.rs`), and holds by its stuff, its thickness, and what blades, fire and frost have left of its boards. Asked too much it creaks and the worst tile breaks into its pieces; what then hangs on nothing follows.

**A roof** is bays, one over each tile, joined to each other, to the walls, and by beams to the pillars (`frame.rs`). The weight goes down by
whatever is stiffest. Each bay and pillar was made for what it bore when the place was built, and for some more; take a pillar away, or half of
it, and the rest is asked for more. What is asked too much cracks, warns and comes down, one bay at a time, 1.5 seconds or more after the first warning, the furthest gone first, and then the rest may hold.
Nothing is reckoned until something is cut or struck, and only in that room.

When a roof opens, loose material in the beds above can fall through it. The fallen material can pile up to the ceiling and seal
a passage. Dirt displaced by a pick or a blast at the surface also enters the heap simulation. A shallow cut may give the delver
a route through softer ground. A deeper cut can expose a drop or leave an approach buried.
A bay that has warned is asked again when its time is up. If what fell beside it took weight off, it holds, closes its crack and keeps
the seam. A noise adds to the load for a moment, and fells only what was cut or overburdened.

**When a roof speaks.** A roof speaks only when it means it: before a bay warns, the frame is solved to where its weight comes to rest, without the shaking of the moment. And what is cut nearly through is frayed: a layer of grains with less than a sixth of it left bears nothing, whatever its stuff. What a blast undermines does not go at once: its crushed foot grinds for most of a second, and only as much of its weight tips it as the foot has let go of. What hangs spills what fed its flame, lit or not.

**Walls come apart.** Nothing is kept of a wall until something bites it; from then on that tile is blocks, half a tile each way, two deep, each joined to the next, to the ground and to the wall about it that nobody has touched. A blow or a blast wears the block it meets, and one that has had enough comes out as a piece (`shards`). What it carried goes round the hole; a joint asked for more than its stuff bears (`Stuff::asked`) groans, then cracks, the worst first, and what no whole joint holds hangs for 0.9 s, groans and comes down. So a hole one tile wide stands in stone and three do not, and in timber three do; and a roof that rested on the wall feels it go. What bears its load grows quiet after six seconds, until more is asked of it. Fire eats walls of timber, and an edge cuts wood sooner than it is broken. One can see and shoot through a hole before one can walk through it. Rock with nothing behind it is out of reach until the wall before it is open, and then it is wall like any other: a way goes on tile by tile for whoever digs on. `masonry::may_open` says which walls may ever open: never the rim of the map, never beside a door or a room that locks, hides or shuts somebody in. What refuses because of a hollow place sounds hollow. One fall costs one heart, and what one's own blow knocks out costs none. Still by hand: the size of a block, `may_open`, the 0.9 s it hangs, and one heart a fall. An opened wall is whole again after a save is loaded, until saves are exact. A block shows how worn it is before it comes out (`Wall::worn`), and what falls for want of a hold has always groaned 0.9 s before.

**Strain is heard in stages.** What bears too much says how far gone it is. Under half it only ticks and lets a little sand go. Then what catches on itself creaks, what does not grinds, and what rings sings two notes that beat against each other. In the last tenth its cracks run together, and there is no time left. A roof that warned and holds is told from it at once: it comes down on what bears it, once and low, and nothing in it rises.

**Shields.** What is held in front is a body of its own. A blow goes along a line, and either there are boards on that line or there are not: so it is chopped, burnt and holed, shoved aside, falls with the arm that held it, and goes from hand to hand with its holes in it. What it stops leaves no wound.

**What is held breaks.** A blade that is iron from the hand up snaps on something as hard as itself once it is notched from end to end; one that a bath made hard bears fewer notches, and a tough one never snaps. A haft chars through under a burning head. Whoever has it goes on with what is left, and iron from hand to point carries a charge back up.

**What digs (`picks.rs`).** A Bonehand holds a miner's pick, with a point at one end of its head and a blade at the other, and leaves it where he falls or loses the arm; one lies in every mine, and here and there in rooms of bare rock. Whether a thing digs is not asked by name: a point that is swung, as heavy as it is, goes into what breaks in blocks, an edge slides on that, wood holds the point fast, and iron throws it back. So a tile of stone takes a dozen good blows, and with a sword twice as many and all of its edge. A roof within reach bears a little less at each blow. Whoever looks down digs down: the floor goes a notch deeper, sounds hollow half way, and from there on is thin ground like any other (`ground.rs`), which cracks, falls and takes whoever stands on it to the floor below. What the way on needs, what is locked, and what lies over a locked room below is not to be dug through, and each says so; what the stairs would have asked for stays owed. By hand: how much deeper a point goes, what a blow takes off it, and how much less a bay bears.

**What lies there can be taken up (`takes.rs`).** Any hilt, haft, head or blade on the floor that is firm, cool and by itself goes into the hand as `Weapon::Found`, one at a time, and what was there before is laid in its place. Nothing is looked up by name: how far its grains reach, what they weigh and what they are made of give its reach, speed and harm, so a snapped blade is a dagger and a bare haft a stick. Its notches, char, temper and what is bound to it go with it (`Wear`), to the hand and back to the floor. A new thing to hold needs a figure whose grains are its own, and nothing else.

**Plates.** How a blow meets iron follows from its shape: an edge meets the plate before what is under it and pays for every grain, a point looks for the way round, and weight goes through into what is underneath; padding takes some of that. A dull edge spends more of the blow on intact plate. If there is too little force left to cut it, the plate stays on and rings where the edge met it.
The same place takes the blunt impact underneath. A roof on somebody's head and a hammer are the same thing. The crosshair says which it was.

**A blow one cannot see.** A blow drawn back outside the player's view (`fair.rs`, `World::looms`) makes a sound of its own, `Ev::Looms`, and a pale arc on its side; the red arc then follows whoever struck, and a caption has an arrow for everything that is not underfoot. On the first floor of a first lap such a blow takes `GRACE` longer, Bonehands and their like begin `TURNS` apart, and at one life left they hold off for `SPARES`. They stop at the sill of the shop; the Warden does not. Whoever is as tall as the player's eyes keeps `APART`; where it cannot give way, the player does. When the Warden pulls the ether out of the glass, that is said.

**What the player is made of.** A stuff can take one of four places in the player: the left hand, the legs, the skin, the blood (`limbs.rs`). There is no list of what each does; the bank is asked. How heavy it is says how hard a kick lands and how far one is heard, whether it holds heat says whether it can be held in the coals, what eats it eats it there as well, and what runs in the veins is what runs out when one is opened, so poison finds nothing to go round with in oil. Flesh is always beneath: a limb wears down grain by grain, the grains lie on the floor, and whoever has lost an arm of iron has an arm. Iron that goes from the coals into water is brittle for a while, and a heavy blow takes it off whole. Legs that hold heat and are at least half there walk through fire and slag until they sear by themselves (`legs_bear`): iron for a second and a half, stone for four, gemstone for ten. The arm is cast, filled up and heated at the forge's table. With a shield up it is the shield that lands. Two stuffs in one body meet by the same table as anywhere (`within.rs`), after six seconds of warning, and the slate names both. On a slab (`slab.rs`) three stuffs lie open: one is taken, looking down, ahead or up chooses its place, and the rest is dust; a handful thrown on it changes what lies there. It is all in the save and on the tape, and a save from before is flesh. Every landing has a slab (`landing_lays`).

**What was taken is asked for.** The floor after a slab has one place that wants what was taken there (`asks.rs`), and nobody has to go to it. Which place it is follows from the bank. What makes the player heavier than a pan can bear treads it down for good (`treads_down`), and holds a trap shut for as long as they stand on it; thin ground bears them for less long. What runs in them and eats or burns bars is let out over the bars for a heart, never the last (`opens_vein`). What grows on their skin takes the light off them while they keep still with the lamp down (`Limbs::hides`), and something lies before somebody who hunts by sight. Bone, wood, lightstone and water do none of this and are not asked for. What was taken is in the save (`took`).

**Nothing counts what is hidden.** The handbook, the deeds, the records and the end of a run say how many one has found, never how many there are. What has not been met has no row in the handbook, for rows can be counted too; an empty part says what will come there. A deed about somebody (`Deed::about`) has a row once that somebody has been met, or once it is done. The satchel tells of a pair of relics from the first half on, and not before.

**What comes down is heard as what it is.** Each piece that lands sends `PieceDown` with its stuff, speed and weight; the ear adds what it falls
on, and `touch::lands` makes the sound of the two. `audio/src/heap.rs` lets the hardest be heard every 55 ms and makes one rattle of the rest, so
that a falling hall is a few sounds. Groans say how near the end a thing is, by the strain the rules keep, and a warning (`Creak`, `PillarGives`)
lasts exactly as long as there is time to get out.

**What breaks is heard breaking.** One voice, a shower, strikes again and again, and the stuff says with what: fibres for wood, blocks and grit for stone, splinters that tinkle for ice and gem, a single ping for iron. Boards creak before they go, a hollow under them answers, and pieces fall for as long as the height takes. Doors, lids, blows and falling walls go the same way: by what they are of now, what they weigh and how fast they go. So a crate that has turned to ice shatters, and nobody had to say so.

**What meets is heard by both of them.** A step, a kick, a blow and a piece that comes down go one way (`audio/src/contact.rs`). The world says what met what, how hard, how big it is and where on it that was, for a foot how wide and how hard its sole is, and what lies loose between them. The sound is put together out of short recordings of two stuffs that meet: the nearest pair is taken and never the same recording twice running, big is read slowly and low, hard is bright, the rim is brighter than the middle. The piece itself answers softly with the notes its shape and stuff would have. What nobody has recorded is made as before (`touch.rs`, `knock.rs`). Who recorded what is in `audio/contacts/SOURCES.md`, and `scripts/bake-contacts.py` packs them.

**The way of sound.** The player's ears send out 64 specks of sound ten times a second (`core/src/soundway.rs`). Each is thrown back by the faces it meets and loses what their stuff swallows (`Stuff::swallows`), and gets through what is thin by `Stuff::muffles`. The best speck through each tile says how far off a sound there seems, what is left of its low, middle and high, and which way it comes. What gets from here to there gets back the same way, so one cast answers for every sound on the floor. `Ears::hear` makes loudness, side, dullness and delay of it. Where the way round is longer than straight through the rock, it is heard faintly through the rock.

**A damp roof drips, and a room answers by its walls.** Over open water a roof is damp, the more water lies near and the harder its stuff is (`roof_damp` in `core/src/drips.rs`); the dampest places let a drop go, always from the same spot and nearly on the beat, so one can walk to a sound and see it fall. The drop is a grain of water like any other: whoever stands under it is what it falls on, and it is heard on their iron, cloth or bone. On a creature it gives that creature away and wakes nobody; on the player it is heard a tile off by whoever is awake. Where a puddle lies already the rest runs off, so a floor left alone is no wetter after ten minutes, and a drip puts out no fire. Any stuff that runs and falls from high up is heard the same way (`audio/src/drop.rs`): a tick for what it hits, and in water the bubble it shuts in. What a face swallows of a sound is said by its stuff, in three bands (`Stuff::swallows`); from that, the size of a room and whether its doors are shut, `audio/src/answers.rs` works out how long the low, the middle and the high last there and what the six nearest faces give back first. What hangs on the walls and what lies and grows on the floor swallows its share. Under the open sky nothing stays.

**Every noise has walls of its own.** What sounds all along comes back from the faces round the ears, but a step, a blow, a break, a cry and whoever speaks come back from those round the place they were made in (`answers::thrown`, `Ears::echoes`). Each wall is a mirror: the way there and back says how late its echo is and how strong, its stuff how dull, and where it stands from which side. There has to be a wall where the mirror would be, and nothing before it, so a gap gives nothing back. In a passage there is one more, from side to side. Round a corner it is the opening that the noise comes out of, and the walls are those on this side of it. That is worked out for six noises in a frame and whoever speaks, and the mixer has nine lines for it (`taps::Nooks`), each only worked while something sounds in it.

**The Warden's count.** The Warden has no words, and it lets you know what it knows. A little over two seconds after the number of gems you carry changes, it knocks on its own breastplate, once for each, with a longer breath after every fifth, so that seven can be told from eight. It counts again when it has stood for twenty seconds with nothing to do. It knocks only on its rounds or while it looks for something: when it is after you it leaves off in the middle, and without an arm that can grip it cannot knock at all. The knock is iron on hollow iron and goes the way every sound goes, round corners and duller for it, but far enough to be heard in every room. Whoever plays without sound turns on Captions and reads "a knock on iron: 4", counting along. The knocks are told and change nothing: a run with them and one without are the same, step for step (`knocks.rs`, with a test that plays both). It counts for somebody: on the last floor a full count is answered, by one knock from down the stair.

**Gods are laws and never figures.** Each is a row in `gods.rs`: the old name for the handbook, the byname people use, what they are the law of, and the question by which one tells that it holds now. The page is there once that has happened to the player, and nobody in the game says the name on it. A god gets a row with the commit that puts something of theirs into the game, and not before.

**Nine and Four.** Two of the dead who stand guard together on one of the first three floors of a run, and talk. They are Bonehands that would have lain on that floor anyway (`pair.rs`), beside the shortest way through, or brought there if none lie near it: up, face to face, and after you as soon as one of them sees or hears you. What they say comes out of a table of rows with conditions (`crates/talk`), and never out of dice alone: each of them believes only what it has seen, heard, smelt or felt itself, or was told by the other, and says the most telling thing that is true for it now. So they speak of the lamp by the door, of the Warden's count, of water underfoot, of an arm that is gone, and of the other one when it falls. What is urgent cuts short what is not; a line may ask for a reply; small talk once heard rests for six runs, and stops while the Warden is near and out of sight. Nobody without a head talks. They are heard through a shut door, so whoever stands still before it hears what waits behind. The words stand over the head of whoever says them and come letter by letter with the noise, forty to a row and two rows at once, and stay for as long as they take to read; a shout is larger and jolts, a whisper is smaller, and fear trembles. Of somebody behind you, behind a wall or out of the picture they stand low in the middle, with the name and an arrow. Options, Speech has them over heads, below or off (`crates/ui/src/says.rs`). To the ear each piece of a line is a recording in that guard’s voice, with a low note per syllable for a piece still waiting for a recording. The same walls and doors that dull the rest of the world dull their voices, and the music lets them be heard. The listener only reads the World after each step: a run with it and one without are the same (test in `crates/talk/tests/runs.rs`), and what was said is kept in the records and not in the run. Adding a line is adding a row in `content.rs`.

**Whoever has lost what they saw with** goes by the rest (`blind.rs`). A noise comes first. Without one it goes to where it last knew somebody to be
and strikes at that, touches what is within reach of its body, and every 2.5 s smells the air: whoever stays within 1.2 tiles spreads a scent that
grows by a quarter tile a second, up to nine, round corners and through doorways, and none in water. Finding nothing, it goes along the walls with a
hand on them and crosses over after each round. The Crown does the same at its own pace and width.

**Poison and balm.** Poison is a stuff that runs, burns and carries a charge. It gets into whatever has blood or flesh, and more of it through a
wound; bones, iron, oil and slime take no harm. Whoever has it shows violet, stops to retch, walks slower and loses health until it wears off or
kills them. It is counted in full cells and never made: what is in a body came off a floor, a blade or a louse. It comes out again with the blood,
goes on into whoever eats there, and fouls water and blood. A blade drawn through it is good for three cuts; water washes it off, a spark burns it.
Balm closes flesh and is used up by it, and balm and poison are spent on each other; it is a little slick underfoot. A jar of balm is worth one
heart, and nothing to whoever is whole. You are warned before poison costs a heart, and it never takes the last one. The Still is a room of
sleepers, sealed jars, a leak and a flame.

**What hangs in the air** is one field by tile (`smoke.rs`), and what each kind is stands in the bank (`Row::airs`): smoke is ash, steam water, spores
fungus, fumes poison, foul air a stuff of its own, and dust is stone: what breaks small comes down again as its own crumbs.
How far each rises, spreads, hides, chokes, scalds or burns, and how long it lasts, is a number
in its row; a new gas is a row and a place at the end of `HANGS`, and no rule names one. It goes where there is less of it, down steps if it does not
rise, round corners, through open doors and out by the cracks. Whoever puts some in or takes some out does it through `air_add`, `air_take`, `air_of`,
`air_of_at` and `air_spent`. Poison is never made here either: what goes up as fumes is gone from the floor, and what is breathed in from the air. Lungs
are asked by figure, so bones breathe nothing, and a creature shut in with foul air clears it. Whoever stands in bad air with nothing else to do walks
out by the shortest way, through more of it if they must. Air that burns goes off as far as it hangs together, and steam damps it. It gives itself away
first: it bubbles where it lies low, and a lantern's flame turns blue up to five tiles off, round corners and under a shut door, but never through a
cracked wall, for that would give a hidden way away. The Sump is a room with foul air in a hollow (`Made::hollow`) and a flame on the level beside it;
the dresser follows the air in its head (`comes_to`) and leaves the room out if it would reach the flame by itself. `relief` shapes the ground after the
rooms are filled, so whoever fills one may not ask how high a tile lies.
Whoever looks for the player looks through the same air: `air_hides` in `lightway.rs` adds up what `air_takes` says on the way and loses them once two
thirds of the light are gone (`tuning::gas::VEIL`), never within three tiles. How much each gas takes is its row's `hides`; `air.wgsl` has the same numbers.

**Hands.** A place to work an edge lists its jobs (`World::bench`), and `work_bench` is the only way to do one of them by name; the table in the ui
and the tape both go through it. Use does the job itself when there is only one, and asks when there is a choice. Every row of `Hone` is plainly
better than the bare blade at something. `World::foresee` says whether the power to hand would find anything, by the same finders that do the work,
so what is shown and what happens cannot disagree. Writings on the wall are drawn from the rows of `MEETINGS` for what is in the room. On the first
floor of every run `first_settle` lays a worn suit within two doors of the start, with dice of its own, after everything else is laid and never in
the Warden's room.

**Getting up again has its price.** A husk pays 0.3 of the ether in the free pieces under it each time it rises (`HUSK_RISES_FOR`), so nothing gets
up for ever. None rises on a live trap or a hot tile. What has come apart leaves the list of creatures ten seconds after it died; its pieces stay.

**Three steps of drawing** (`render/src/quality.rs`): full; lighter, with light at half the size; coarse, with the whole scene in pixels twice as
large. The interface stays sharp at all of them. Unless the player has chosen one, the time between frames decides: a step down that buys nothing
is taken back, and a finer one is tried again ever more seldom. On the RT7 tablet a frame of the boss room takes 56 ms at full, 33 at lighter and
23 at coarse.

**The first seconds** are judged in windows of one second instead of two, so a weak card has its step within a few seconds. While programs are still being made, or helpers are making the figures, no frame is blamed, for that costs a fast machine frames too; but only for ten seconds of it, so that a slow one is not left waiting. The step that was found is kept with the settings (`step`, and how long to be content with it) and the next visit begins there. A finer one is still tried, after two minutes of good play at the latest, so a bad day is forgotten.

**What runs, and what rests on what.** Fluids go by `Floor::ground`, the heights the eye sees. Within five tiles of a step down the floor
falls towards it, and on the level a pool lies as it was poured. A cell holds two layers: the bank's `Float` and `Foul` rows say what lies
on what and what spreads through it. Only cells with somewhere to go are awake, at most 320 a turn. `Pools::owed` keeps the books: what is
there is what came, less what dried, was used, set, turned, sank, was knocked out or found no room. Behind a gate (`store`) there is more
of a stuff than belongs in a room; opened by hand, blade, blast or fire, it says so first, and it comes for as long as the gate is up. The wall stays a wall, so a
gate never opens or shuts a way. Slag and water make clinker, a crust that bears a foot, and across the Crown's channel it is a dam. Loads
(`support`) rest on one thing or one face of wall: when that is gone, whatever did it, they warn, wait and fall. What had lost its hold
before anybody came is down already. Rooms nobody has seen are kept: nothing in them runs, dries or is drunk.

**What is left standing.** Leaning counts by where the player wants to go (`Sim::wants`), not by how fast they still move: held between a piece and
a wall one does not move at all. A stump that is leant on for `GIVES` seconds comes off its root and is a piece like any other, so nothing broken shuts a way.

**What falls is seen to fall.** The rules move a piece 60 times a second, and the picture is drawn in between: `shards/rubble.rs` remembers where everything in `lost` was a step ago, and `lost_parts` gives its place between then and now, also over an edge of the floor. What breaks off a piece in the middle of a step starts from where that piece was. The shadow it casts (`cast.rs`) goes by the same places. Under each piece the floor is dark a hand beyond the extent of its surviving grains in the drawn pose (`Lost::patch`, mark 12 in `fx.wgsl`). The mark fades and widens with the gap between the piece and the ground. Snow cover uses the footprint at the end of the simulation step.

**A newcomer's first floor.** On the first floor of a first lap the Warden keeps to its own room for two minutes, unless it hears the player or
a gem is taken. When it has struck twice, or left one life, it turns away for a while. Further down, and on later laps, it does neither. What
happens in the dungeon is told only to a player near enough to notice it (`World::news`).

**Weather and green things.** `core/src/sky.rs` works out hour, cloud, rain, snow, mist, wind and warmth from one clock and the seed, so
a saved run finds the same sky. Rain stands as real water in what lies lowest, soaks the ground and takes the fuel from fires; frost
makes ice of puddles; lightning comes down on what stands high, never by the player, and is nobody's doing.
`core/src/green.rs` keeps one tuft a tile, which is grazed, mown, trodden, burnt and grows back; fire runs through it as it is high and
dry, and further with the wind. Trees are figures of Wood and Leaf in coarser grains (`matter/src/green.rs`). They have no rule of their
own for falling: they are cut like furniture and go over by `shards` when what is left cannot carry them, and what stood crooked when it
was whole stands until it is cut. All of it is under the open sky only.

**Green and wind above.** Each tile of open ground has one tuft: its sort, how high it stands, and how worn, burnt and
damp it is. Damp comes from hollows, water and shade, and makes grass higher and deeper in colour. The gust that bends
the blades also lightens them and the ground under them, so its front is seen to cross a hillside. After a cold, still
night rime lies on what is under the open sky. `World::sky_warms` names ground that is warm from below: neither snow
nor rime lies there.

**The year.** Four seasons of six days each; a run begins towards the end of spring (`core/src/season.rs`). The year is a number that
follows from the clock, and only warmth, the length of the days and how wet the weather is may read it: grass goes to straw because it was cold,
and stays green on ground that is warm from below. Snow (`snow.rs`) lies by the cell, sixteen to a tile, each with its depth, the water in it and how
packed it is: feet press it, warmth melts it from the thin places on, frost sets what is wet to a slick glaze, and a bomb or a fall throws
it up. The tops of walls and rock have cells like the ground. On a thing or a tree it lies by the same law (`World::snow_on`): one nobody touched has
what the open sky laid all over, and nothing is kept for it. Only one that a fire warms, that was struck, or that came later has a `Cap` of its own, until
it has come to the same as the rest again. `snow_shaken` is for whoever knocks a thing: what lay loose on it comes down as crumbs of ice and is snow on the
ground. It is drawn on the grains that face up, so it goes with them. On a roof (`roofs.rs`) it has sixteen cells to a tile too,
kept only while any lies there: a fire in the room thaws it from below, off a steep one it goes in one and takes along what is in its way, and
`World::roof_laden` tells the frame what the bay bears, so a rotten shed that stood till then comes down in a deep winter. Where a bay of a built roof
has come down there is sky from then on, and its snow rides down on the slab. On what lies loose (`loads.rs`) it goes with that: what is moved lets go of some,
what is turned over of all, and what breaks leaves its pieces theirs. In a room, where snow has no cells, it is poured into what lies on the floor, as ice. What melts wets the ground
first, and what that has no room for (`Snow::runs`) comes to the hollows rain fills, so they stand full in a thaw without a drop of rain. Leaves (`litter.rs`) lie in the same cells: the wind carries them while they are dry, they rot, they burn, and a foot in them is
heard. A save keeps only how much snow there was, so it is laid afresh, without the feet that went through it; leaves follow from the days there have been. Below ground there is none of it.

**Snow in the hands (`drift.rs`).** Loose and deep it slows whoever goes through it, by how far the foot goes in, so a trodden way is worth treading. A low blow digs it, and
loosens what is packed. Looked at from near by, two hands full of it are pressed into a ball: a body of ice, held, laid down and thrown like a gland (`glands.rs`), which is
snow again where it bursts. It stops who it meets for a moment, and in a tub with room it is water. A roof that lets go does so on whoever stands below: they lose their light and
are up again by themselves. None of it is made or lost by any of this.

**Ice on still water (`lake.rs`).** Each tile of a lake under the open sky has a sheet so thick. It comes from the shore, thickens the more slowly the thicker it is and the
deeper the water, and goes in the warmth and by a fire; whoever comes up finds it as the last days' weather has made it, so a save says nothing of it. What it carries is
`Stuff::Ice.slab`, asked with `World::weight_on`. Near that it sings, over it it cracks, is heard several times, and breaks in a second or two: a runner is over thin ice
before it goes. A bomb goes through it and a blade cuts a hole. Whoever falls in loses their light and no life. The middle is too deep to wade, so ice is the only way to the
island. While anybody is out there without ice under them the deep is open to them, and only to them, so a thaw holds nobody. On ice, and on snow that has set to glaze, one slides
(`World::grips`), and what has legs goes over now and then.

**Texts.** A lesson is said once and kept in the records by its id, so never rename an id. Lessons live in `ui/src/lessons.rs`; a new one
must be added to `Lesson::all()`, which is what the layout test reads. Urgent ones go first and lapse after 4 seconds; the rest wait up to
25. Every `self.say("...")` in `core/src` is read by `ui/src/tests/words.rs` and must fit the smallest window. A thing has one name everywhere.

**Grip.** How well a foot holds is one number of each stuff, `bank::grip`, 1 for dry stone. The player's feet reach the speed asked of them, and
stop, in step with it; a guard goes over on whatever is slick, and slick only means a number under 1. The first numbers are the play there was before
there were numbers: .16 for oil, tallow and ice, 1 for the rest. A new stuff needs an arm there, and the compiler asks for it.
A film is enough for the player to slide on; a guard goes over only where it is deeper than .1, and never on what runs in itself.

**Satchel.** A thing's place is not its number in `player.items`: `player.gaps` marks the emptied places among them, and
`core/src/satchel.rs` turns one into the other. Text over the room is drawn `On::Strip`; a test holds it to 4.5 to 1 over
white. In the middle of the screen one voice speaks at a time; "One voice at a time" in `ui/src/hud.rs` decides whose turn it is.

**Wares.** Relics, delvers and the shop work on matter: what a relic does to a thing is asked of the bank or of an anatomy (`core/src/wares.rs`). Only the Warden, the Keeper and the Crown are named, where the shopkeeper leaves them out of his count and where a Warden's plates come loose. Gleaner's Hook: an edge or a dip lasts twice as long and a mend takes half; of poison it only holds more, for what gets into somebody is never more than was on the floor. Drowned Man's Boot: a kick is cold, so it freezes water, puts fire out and makes hot iron brittle. A step is cold too: what runs under the foot is ice before the next one, and the wearer slides on it like anybody. Flint Pommel: a blow on what is hard throws a spark. Boot and pommel together: the spark splits what the cold has hold of. Chit and hook together: a chest also holds an edge of what you have least of. Once a floor the shopkeeper asks for 150 grains of one stuff and pays 2 gems. He asks only for what an edge can be made of and what twice as much of can be had there on foot, without a key or a bomb. What comes loose is a share by how the stuff breaks (`breaks()`): stone goes to blocks and leaves one grain in twenty-five.

**Only one in a run, and seldom that.** One run in eight holds something there is no other of, and it is likelier with every run that gave none (`HOLDS`, `DRIER`; one in about four for somebody who opens the chests). It is drawn as the run begins, from dice of its own, with the floor it waits for: the first chest anybody opens from there on has it (`Gift` in `core/src/uniques.rs`). If nobody has found it yet, one in ten of the great ones has a weapon like that on them instead. Their names are in a colour nothing else has, and the word Unique or Cursed stands where a tier would (`Grade` in `core/src/make.rs`). A seed somebody types in gives everybody the same. None of their rules names them: each asks what the thing is made of. The Leech Blade is blood. A cut takes up what the other bleeds, if that is blood too, and the blade is longer and heavier for it; it dries as a pool does, and water washes it away. How full it is, is what it is coated with, so it is saved and laid down with it. The Lightning Rod is gold, which calls a charge across the air (`calls()`): one that comes down in the same room goes to the point first, through whoever stands there and through whoever holds the rod, and runs on from there if the point is in the wet. The Root Coat is bark that still lives. Where its wearer stands in water or rain it closes its own gaps, and it drinks puddles for that. Whoever stands still for three seconds in it is rooted, and has to pull to be off. The Ice Pick is ice: it chills through whoever it cuts, melts in a warm room and sooner by a fire, and grows again where it freezes or in standing water. The Lodger is void, and cursed: it lives on what it touches. Every cut feeds it, and full it is long and heavy and does the most harm of all; it is hungry again in twenty seconds, and says so, and a while later it eats of the hand that holds it, though never the last life. In a strap it touches nobody. The Thermometer is quicksilver, which never lies still: with every swing it is another length, from half a sword to one and a half, and fire on it makes poison of it.

**Traps** are bodies. Spikes, false flags and dart plates have a figure and a stuff like any furniture (`traps.rs`), and get a body only once somebody touches them. A blade reaches one when the player looks down at it; balls, bombs, falling roofs, bile and heat do what the bank says. One that has lost enough is dead and gives its iron. Enough weight on it, from rubble, ice, set slag or a suit of plates, holds it down for as long as it lies there. A dart flies along its row, stops in the first thing in its way, and takes fire with it. An intact generated floor has a route to the stair. `World::way_on` (`passage.rs`) checks whether the delver can still reach it after play. A door asks no more than the floor still holds. Any shortfall is saved as `player.owed` and added at the next door.

**Thin ground and cages.** Here and there a floor is a slab over the one below (`ground.rs`), and what stands on it is weighed in grains of stone (`World::weight_on`). It bears 175: a rat (74) for good, the player (950) not. It cracks, warns, and is a hole; blows, bombs and falling roofs wear it too. Whoever is on it goes down, player or creature, and is found below with what lay there. A fall costs a heart but never the last one, nobody stands near where one lands, and the toll not paid above is owed below. The Warden climbs back in a new body. Nothing needed is ever behind thin ground or bars.

**Bars** (`cages.rs`) are iron, wood or ice, and what gets through that stuff gets through them: an axe or a flame through wood, bile or a quench and a blow through iron, warmth through ice, a bomb through all. Or they are lifted: 1200 on the pan does it, and the pan asks everything on it what it is made of. The player alone is too light, in plates not; a guard, dead or alive, water until it dries, or a felled pillar will do. Whoever is shut in can heave them up.

**The Reaper** comes behind the back of whoever stays long, through walls and slower than a walk. It cannot bear to be looked at: before somebody's eyes it backs away, and after four seconds of that in all, each new look counting for one more, it is gone from the floor (`mobs.rs`, `World::reaper`). It never strikes out of a wall, and a haven keeps it out for as long as it holds, which behind a leaf it does not while the Reaper is at the door. The owner's rule for whatever hunts: none is invulnerable, and against each there is something one can do. **Test players** live in `play/`: a style is a list of habits (`Piece`), each a small piece of code that proposes errands or acts by reflex, and all of them play through `Input` like anybody. `cargo run --release -p gem_core --example sweep -- --styles plain --runs 400` says how runs end, what killed, and what was used; `--with` and `--without` a habit on the same seeds is how its worth is measured.

**Where one is safe** (`haven.rs`). No room is marked as safe; every room is asked the same question. Is it shut, so that no air gets out? Is it lit by a fire the player has lit, trimmed or worked at? Is it dry? Is there no foe in it? When all four have held for five seconds, nothing that hunts comes in. The Warden listens and goes by, no Husk gets up, and nothing done in there raises the alarm, except taking a gem. If the door, the fire or the floor fails, it goes on for four seconds and says why; a foe inside ends it at once. A leaf does not count as shut while somebody who hunts is at it; planks do. A Ward Stone stands in for the door, the fire and the dry floor. The dungeon's own fires burn low and count for nothing until somebody sees to them, so no room is safe as found unless a Ward Stone lies in it.

**Worlds.** Somebody may keep several (`game/src/worlds.rs`): each has a run of its own and a place above of its own, with its village and its locker. Settings, deeds, records and what has been learnt are one for all of them. The first keeps its files where they always were (`run`, `above`), the others add their number (`run-2`), and `worlds` lists them, the last one played first. "Save and leave" in the pause menu writes the run down and goes to the title; "Abandon the run" ends it and leaves the world standing.

**Seeing what a change did.** The same program gives the same picture to the byte, so `scripts/eyes.mjs` compares a fixed set of scenes
with another commit's and lets nothing off. A run is a tape: how it began and what was done to it at each step (`gem_core::tape`), with
sums every 60 steps that say where another build parts from it. It can be played, compared and filmed. `--example floors` draws a floor
from above with all that is on it. `look <checkout> <room, biome, creature or thing>` (beside `heavy`, not in git) takes one picture in seconds: `capture --from` reads that checkout's shaders, so only a change to the Rust needs a build.

**Finding out.** Rules report a meeting with `World::came`; the interface words it from the bank, once, and the handbook shows
the same words. At the crosshair armour answers with bars and a lost limb with a broken ring.

**Light comes from matter.** How much a body gives is counted from the grains it still holds: those that glow, are hot enough to shine, or burn (`shine.rs`). Cut them out or douse them and the room is darker by as much. A Warden's light is only for the eye; by the Crown's and a sac's the player is seen, and less so as they lose it. The renderer adds up to twelve small lights for whatever else shines, which no rule goes by (`lit.rs`). Eight bodies throw shadows, as tall and as wide as what is left of them (`cast.rs`).

**What is in the way of light.** Light goes through the room tile by tile, over the ground and under every lintel
(`reach`). What is round and stands on the way hides as much of a light as it is wide, and its shadow is softer the
nearer it stands to the flame. What stands close to the lamp in the hand hides no more than about 16 degrees of the
view, or a statue at arm's length would take half the room. Along the leaf of a shut door light goes from one half to
the other, and never through. The lamp hangs ahead and to the left of the eye and is drawn back, as a hand would be,
from a wall or a shut door (`hangs`). Eight bodies throw shadows, and who lives counts more than rubble (`ALIVE` in
`cast.rs`), since a fight is read by the shadows of who fights.

**Standing water.** The colour of a basin, cave pool or lake comes from the bed's material under its measured depth. More water takes more light, red first. The surface mirrors the room or sky, most at a flat angle. Steps, splashes and drops wake the water where they touch it. The wave turns at a dry bank and fades as it spreads. The renderer keeps only a small patch of these waves, so the water and its contents save as before.

**Burnt floors.** A floor of what chars, by the bank, burns to black scales with a brown rim and a little ash. Any other only gets sooty.

**The least light.** Every grain holds a little ether, and that glimmers in the grain's own colour, too faintly for any but an eye
that has no other light. It is in the picture alone: no rule counts it, and nobody is found by it.

**The flames under the map are the alarm.** The words beside them are heat: time on the floor plus half the alarm. They give way while something is after the player, unless the floor is awake. Above ground there is neither, and `rouse` does nothing.

**An alarm is not a sound.** A moth at the lamp, a wisp and a sentry tell the Warden where the player is, up to sixty
steps off, and nobody else takes any notice: no bed wakes, no bat stirs, no bell hums. On the first floor of a first
lap the Warden does not heed it either for the first two minutes, unless something has been taken.

**What was done to a body stays on it.** Burnt, eaten, rusted and frosted are kept beside its grains and are not their colour, so one can go without taking another with it; a body nothing has happened to keeps nothing. They change only how it looks. How each looks comes from the stuff (`gem_matter::looks`), and the renderer adds the inside wherever a neighbour is gone.

**A wonder is known of before it is seen.** The bell hums when anything on its floor is loud, one of the giant's ribs has come through into the next room, and the crack the crystals grew in runs on over the rooms beside it. Whoever reads the roof is also shown which room a secret one lies behind.

**Odd places** (`odd.rs`). A run has a wonder, an odd place or neither, never two. What it has is drawn once, as the run begins, from the seed and from what the player has found before (`Known`, in the records). It goes with the run into its save (`odd=`, `knew=`) and onto its tape (`Start::Knowing`). A typed seed ignores the record. Each finished place adds one chance in eight, up to a half. Once eight stand, one not yet found counts double, and three runs without one make the fourth certain. The last three found are left out. A place is a row in `Odd::row` (weight, floors, `lay`, `step`) and a file in `odd/`; until its row is `ready`, only the lab shows it (`odd SEED name`). Its rooms are plain ones that nobody has to pass through, with two ways out or one that cannot shut. No coffer, tale or hollow is put in them.

**The land, and how high it is.** `core/src/country.rs` alone says how high the country is at a point, and where its stream, its rises, its dips and its hollows are. `land.rs` builds on it: it makes tiles of it and sets the yard, the village and the cave there. Whoever wants a place up there takes it from these two and keeps no number of its own. Open ground that nobody has levelled runs from corner to corner (`Floor::slopes`, `corners`), and `rise` splits a tile in the same two halves as the renderer, so feet are where the eye sees them. Tiles whose heights differ by no more than `SLOPE` (0.4) meet in one corner; across more than that there is an edge. Below ground a floor has no `soil`, and so no slopes.

**The yard in its hill.** `core/src/earth.rs` lays earth against the yard before `settle`, so feet, sight and grass know it as ground like any other: a bank to the south and west, the hill to the north, and in the east a low wall that holds a terrace one looks over at the lake. It comes down to the yard's level at the cracked stones, the statue and the store. The yard's wall is two stones thick, but for the cracked length; `gone` shapes the weathered wall top. The coping is laid as individual masonry blocks. A few exposed stones have seeded recesses in their faces. The removed grains leave real pockets in the masonry. The surrounding stone still stops a projectile and carries its neighbors. `rubble_top` reads their remaining heights for rendering, and the wall saves their damage with its other courses. Where earth lies deep (`rich`) the meadow stays green, with a bare patch here and there; the road on the bank is mostly grown over. Moss is sown as Creeper at walls that look north. Numbers: `tuning::earth`.

**The wall in a world column.** `lie::Whole` counts coping above the original wall height. Inside a damaged surface wall it samples the surviving masonry at each quarter-tile cell's centre. Removed stones leave air in the original plot, including when a gap is too small to walk through.

**The colours of the country above** stand in one file, `palette.txt`: a row for each thing (sky, haze, clouds, sun, shade, meadow, rock), a column for each part of the day, and between two columns they run into each other. Sky, light, haze, ground and grass all read it through `tint(name, blight)`, so a new hour or a sick place is a matter of rows, not of shaders. The sun and the moon light the land from where they stand, shade is blue from above and takes the ground's colour from below, and lamplight ends sooner under an open sky. Some nights differ, by the seed and the day: a red moon that colours clouds and mountains too, lights in the north, lanterns over the village; after rain there can be a rainbow. Whoever comes up out of the dungeon by day is dazzled for a second and a half, unless flashes are off or less motion is asked for. The whole sky is one function, `beyond(eye, way, dots, sea)`, with one caller. By hand still: every colour in the file, which nights come, the ridges, the grade over the land (`above` in `look.rs`), and the leaves, which have no row yet.

**How height is written for the card.** The floor's map has one texel to a tile. Below ground it holds heights in 8 bits, over 8 tiles. A floor that needs more also gets `highs`: two texels to a tile, each height in 16 bits, in 256ths of a tile from 64 below. The first has the ground and the ceiling, the second the top of what is over the tile and the height of its north-west corner. `high` in `common.wgsl` reads them. On such a floor the map's own texel answers most steps of a ray in one look: how high what stands there reaches, in eighths rounded up, and whether the sky is over it. Under the sky it also has the foot of a cone that holds all the land round about, so a ray to the sun can jump and need not go tile by tile (`cones` in `level.rs`, `sunlit` in `sky.wgsl`). Loops over tiles ask `tile_at` and `high`, never `cell_at`: that made the boss room's frame 0.65 ms where it is 0.36. In a slab's last byte 128 and up is wild soil and nothing else. What is to be seen of a roof stays under that: `BROKEN` (120) is a bay that has come down, 1 to `MOST` (96) is how much the lens for loads says it bears. When a fallen bay was 255, it was drawn as wild ground.

**Elder trees.** An elder is one body like any other tree, only so big that one walks in among its roots (`matter/src/elder.rs`): the foot is put together out of shapes, the crown is grown. An axe takes grains where it lands, and what is joined to the ground by nothing comes down. Lightning finds its way from the topmost grain through what is joined to the ground; it lights what lies along it, and its heat drives the water out of what is near, far out among leaves and only a little way into the trunk. Living wood is wet, so fire chars it and goes out. In the bark lives Glimmer, which shines by night and brighter when somebody is near. Fireflies are in the simulation as swarms (`core/src/flies.rs`); each single light is only in the picture. The nearest sixteen crowns throw a shade with flecks of sun in it. Still by hand: how fast fire goes in an elder, how wet living wood is, and that lightning asks whether a tree is an elder.

**Gardens.** What people planted in the land is drawn in `garden.rs`, a tile to a letter, and laid on whatever ground is there: `lay_gardens` before the land settles (walls, paths, `Soil::Bed`), `plant_gardens` before anything grows wild. Each cabbage, lavender and sunflower is a thing of its own, three or four to a tile (`stands`), and a body of wood, leaf and stone grains (`gem_matter::garden`), so blade and fire need no rule for it: one spark in the sunflowers takes the whole bed on a dry day, and in the rain it goes out. The flowers of the meadow are no things but tufts: `Floor::drift` says which kind stands on a tile and how thickly, and `grass.rs` draws their heads after the grass, in the time of the year when flowers bloom. Still by hand: where everything stands, which kind of flower a drift is, and the colour of turned earth. Nothing is picked, traded or grown over days. The well is built and tested as matter, but not dug: `WELL_DUG` in tuning.

**Mirrors in water.** Water mirrors from the height feet stand on, which is a little above its surface, so whoever wades has no wide gap to their own picture. Where water was struck, its slope is read from the standing or running water's own cells.

**Light close by.** The lamp in the hand counts as hanging at least 0.9 tiles from the face it shines on, or a wall one is pressed against would only be grazed and go black. This ends at 1.2 tiles, so that bodies keep their shades. Close by, its strength never falls below what it is three steps off (`HANGS_OFF`, `HELD_LEAST` in `light.wgsl`). What reaches less far than a torch is held back over a shorter way, so that a pool of bile lights the floor beside it.

**What is there to be taken.** Gems, keys, flasks, powder and paper are bodies of their own stuff (`lying.rs`). At rest one lies on a side it could come to rest on, and costs nothing. A foot, a blow, a kick, a ball, a blast, a pull or something heavy landing beside it makes it a loose piece like any other, until it lies still again. Glass breaks (`carried.rs`): a flask near a blast, on the floor or in an open satchel, or come down harder than from a storey up, is sherds, and what it held is a pool there. Nothing else that lies about is ever lost: it does not break or crumble and is never cleared away, it does not go where feet cannot stand, it is moved out beside whatever is set down on it, and what falls down a hole is found on the floor below. A slip still inside something that burns, burns with it. By hand: a falling block makes a gem hop.

**Halos.** What is hot bleeds into its surroundings, but a glowing body close to the eye hardly does, or its halo would lie as haze over its own face. `bleeds` in `compose.wgsl` says by the distance how much, and leaves it in the scene's alpha for `bloom.wgsl`. Flames bleed as before.

**Built is straight, dug is not.** What people built stands upright with true corners (`form.rs`): the life of a wall is in its stones and not
in its line. Knocked edges, shifted courses, lengths of cornice that are down and wall ends at bare rock stay. A built wall bends only within a few
tiles of a hole where earth broke in, about one room in ten, and never more than 0.12 of a tile into the room, so bodies meet it where they see it.
Caves and dug ways are as uneven as the ground they were cut from. There is one field of offsets and no second: walls, ceilings, caves, marks and
flying stone all ask it, so no light comes between two faces. Nothing that decides anything may ask for a `Corner`; a test reads the rules' source for
it. Built walls, open country and caves have a program each, made when first wanted. What stands at a place is asked of `pieces.rs`.

**Clouds are matter.** `core/src/clouds.rs` keeps a grid of 128 by 128 columns with 14 grains of water in each. A grain is three tiles across, the lowest hang 44 tiles up, and the whole grid drifts with the wind and joins up at its edges. Clouds gather more readily over water and hills. A thick one drinks from the unseen water in the air, grows dark, and lets go when it is full. What it loses falls on the land under it as rain, or as snow in the cold, and nowhere else. Every part of water is counted. A high cloud that pours gathers charge, and the bolt goes to the highest thing in the open under it, with iron counting as higher than it is, but never beside the player. Warm air over a great fire parts the cloud. `Sky::front` is what the weather is for, `Sky::rain` and `Sky::snow` are what falls round the player, and `World::falls_on` answers for any place. While the exact save is off, only the drift is kept and the rest gathers again from the weather; the exact save keeps the clouds whole. The card gets a tone for each grain, a few rows a frame, and `clouds.wgsl` walks through them; the same grains throw the shadows on the land. By hand: cloud shapes come from noise; iron is named in the lightning rule; cloud grains are no `Stuff` of the bank.

**Nothing hangs.** What comes out of a wall that is open on one side only comes out one piece after the other, never two into one place; where there is no room it is dust. Every few steps, each piece that lies is asked whether the ground, a deck, a thing that stands or a lower piece is still under it. If nothing is, it falls.

**Caves are ground nobody built.** `core/src/delve/caves.rs` gives a room of `Shape::Cave` its shelves, hollows and roof. The wall surface reads the exposed beds, and each breakable block takes its material from the bed at its centre. That material governs how the block takes blows and blasts, while its joints carry load through the surrounding bed. Fire and bile react with the blocks they reach, so exposed coal can burn in a slate wall and bile can eat limestone at the foot of a wall. Kept blocks save their material with their damage. A ravine that one can walk along the bottom of stands in the lab (`--lab-room ravine`).

**Surface masonry.** The yard, village and tower have blocks laid between the wall's foundation and its crown. Blasts can break a course across tile boundaries. The remaining blocks provide the breach's faces, and what comes loose falls as its own material. An opened wall reaches up to the lowest block still over it or opens to the sky. The save keeps the opening and the damaged courses. When a torn wall spills material, its source is inside the rock that backed that face.

**Light stone weighs less than nothing.** Loose grains of it lie under the roof, a piece of it rises, and in the bag it makes the step lighter. A boulder of it pulls at its two chains with what it weighs, turned round: chip it and it pulls less, lay enough on it and it comes down, heat or cut a chain and it goes. What leans over it holds it down only if it weighs enough. Whatever is made of it, crate or pillar, breaks and lies under the roof. On clear nights lights fall and go out at one empty place in the sky; on some nights, by the seed, one comes down as a hot stone that chars the ground, turns brittle in water and stays whole if left to cool. In the lab only, a gem, ice or gold draws the sun together: a bright spot first, then fire. By hand: where a star lands, and the path it takes.

**Where places meet.** A floor is built like three kinds of place, and none of them ends at a door. `delve/mingle.rs` lets each spread from its own rooms, five steps to a tile, dearer where the ground (`nature.rs`) does nothing for it and through a door that shuts; every tile then has a `Blend`, so much of each. No kind has more than about six tenths of the rooms. At the foot of a stair it is partly like the floor beyond. No kind keeps more than about 55 in a hundred of the ground (`give_way`) as far as that can be had. Floor, wall and ceiling are drawn from the two there is most of, grain by grain, and `Floor::laid_at` and `Floor::faced_at` say which one lies at a point; `look_at` and `look_of` ask them, so a foot, a sound, a pick and a picture agree. The colour of the air, the dust and the hum go by the share as well. What a place sheds comes over the border (`hems.rs`): what happens there is what the bank says of the two stuffs, never a case of its own. `World::hems_on` counts what lies under a film, so nothing is poured for ever. Ask `mix_at` for what a tile is like; ask a room's `biome` only for what somebody built there.

**Between two floors lies a landing.** The door above falls shut, and whoever was on your heels is heard knocking at it and does not come through. Until you open the door below, nothing down there moves, hears or counts time. One scuttle holds coal for one fire, and there are two cold hearths. Under the font, the fire thaws one drink. In the forge, it mends what is worn, and edges can be bound there afterwards. 400 grains of wood carried down feed the other hearth. A fire lit here is like any other: with it, the landing is a haven by the same four questions as every room. Falls, back ways, the Crown and a new round have no landing.

**Leaves and small lights.** The leaves one sees are the leaves that are counted (`World::leaves`): they turn, fall and come back with the year on every tree, on struck ones and on pieces that lie about, and the shade of a crown goes with them. How many crowns throw a shade and how many lights fireflies and elders have is in `Step` (`crowns`, `small`); whoever is next in line comes in by nothing, so nothing jumps. Near a player every firefly, bee and moth is somewhere of itself (`core/src/flies.rs`): a firefly shines in its own time or a little after one it sees, which is all that sends the light through a swarm in waves, and a bee sits on a flower that stands. They are for the eye alone: no rule asks where one is, and no save keeps it. On the coarsest step a fly is a bare point.

**Roots are bodies of matter.** A run is eight lengths laid along nine points on wall, floor and ceiling; it tapers, its twigs lean, and more of them grow where water is near. Each length has its own sap, rot and cold, and water moves from length to length. A blade cuts one as it cuts any body of bark: it bleeds sap, and what is cut off dries out. Fire takes it by the numbers of bark, and a dry one drinks what water it is given. A run at rest costs the simulation nothing. No rule asks whether a thing is a root, only what stuff it is and how damp. A save keeps them as they are.

**Running water is a spring and a course.** The spring belongs to the floor. The course is found by going downhill from it over the height of the ground; it fills each hollow to its lowest rim and goes on from there. So it costs a walk over its own tiles now and then, and no awake cells. Whatever raises the ground is a dam: a crust of slag, a crate, a shut door. At the next look the water goes another way. Where it reaches an open shaft, the course ends and water falls through as drops that collect on the floor below. Dry sand, gravel and earth can pass through an unsupported mouth into available space below. The same amount debited above is credited below. It carries what is light and leaves what is heavy, puts fires out, washes scent and spills away, conducts, and takes a lid of ice. What is poured in goes along with it: oil keeps, can burn as it drifts, and can fall through an open shaft with the water. What mixes is soon thinned to nothing. Behind a high fall nobody sees you. A save holds the water as it runs.

Where a stream is close to the delver, its current carries waves and foam. Water rises before a stone or a floe and breaks against it. Waves reflect from the banks and stop at steps in the water. The renderer reads the same surface heights and foam, and faraway reaches are drawn from their depth and speed.

**A waterfall freezes from its rock and its foot.** The cold grows ice from one cell into the next. The thickest ice in each column decides how much water can still fall there. A strike chips the cells near the blow, and ice that loses its support can fall in pieces. The same saved cells give the ice its shape, block movement, and leave gaps for water.

**No card before a run.** A run shows its first picture as soon as it can be drawn. Whoever presses before the title has made the yard's two long programs waits for them on the choosing screen. The card between floors stays.

**Low places draw.** A crack in a wall that still has room is as low as a step: what is spilt near it runs there, unless a real step is nearer. Old ice lies in any standing water that is cold and undisturbed, whatever the room is for. No wonder is set down beside a wall that is cracked through. What rises, or hangs in chains, is not asked whether anything lies under it.

**Teeth in the floor.** Spikes that come up under somebody who cannot be hurt just then have not gone in: they bite when that time is over, once, and then let go. The Warden, bitten while it was after nobody, walks on; the floor's teeth do not tell it where you are.

**What a step costs.** What lies about is looked at every step, but how high the ground is under it is worked out only where the player is near enough for it to matter.

**Where foul air lies.** A Sump lies where there is ore and wet, never where it is hot. When a floor is done, its air is followed over the real ground, and a floor with an open flame it would catch at is drawn again.

**Grass is laid by the tile.** Each tile keeps a place among the blades and what it was laid from; when that changes, and the tile is within reach of the eye, its blades alone are laid anew and sent. All of them are laid when the eye has gone a tile and a half, when the ground is new, or when a tile outgrows its place.

**Cloth under iron.** Padding under iron gets little air and burns slowly; without iron over it cloth burns as cloth does. What a worn place is soaked in is no armour. A line of the lab says from where to where a broken wall reaches, and nothing of what hangs in doorways.

**Rooted.** What stands on roots stays where it stands: no kick, shield, rolling piece or running water moves it. If the floor under it goes, it falls.

**The Keeper and the bomb.** It kneels for a bomb anywhere in its room, and for any blast that reaches it from outside, such as from the doorway.

**Ore and mines.** What ore a floor has lies first where people dug for it: up to half of its seams are in its mine, and a mine adds one only where the ground has none.

**Bare rock.** Where nobody built, the ground is rock, and everything else follows from that: how it lies, how it is drawn, that nothing hangs on it. A room may break into it on one side; a passage dug by hand goes round what is hard.

**Where air ends.** Air ends at the edge of the land, as sound does: what gets there does not come in on the other side.

**What lies at the foot of a wall.** What is missing from a wall lies at its foot. How big the hole, the knocked edge or the lean is says how much, and how the stuff rests says how wide it lies. Outdoors, rain brings earth down to old walls, and feet wear roads hollow. Earth that comes through a torn wall is earth like any other: it is poured as a floor begins and lies as steep as it rests, and water at its foot makes it slump. Whatever is heaped is ground: feet go up it, and a shot stops in it.

**What pours and heaps.** Sand, gravel and earth lie in the cells that pools lie in, and stay where they are until their side is steeper than they rest (`rests`); then only what is too much slides to the next cell. Water creeps in from the foot and changes how steeply it rests (`slumps`): earth runs out wide, sand holds. A heap on a fire keeps the air from it (`Meet::Smother`).

**What lies in one cell on top of another.** Heaps of several stuffs lie in one cell, one on the other (`piles.rs`), and it is their whole height that is drawn, climbed and leant on. Sand with water welling up through it is quick: whoever stands in it sinks and is slow. What came off the walls lies untouched only where nothing else lies; where a room's pool runs it has moved aside before anybody comes.

**What the ground is made of.** The seed bends and tilts twelve kinds of bed under the country (`layers.rs`). Flint, limestone, sandstone, slate, coal and granite each have their own material properties. A roof survey reads the beds above the ceiling up to the first cavern, built floor or the sky. Sandstone can break into sand and granite into gravel. Coal from a cave-in stays coal and can fuel a fire after it lands.

**A new survey above a damaged roof.** `beds.rs` reads each newly exposed column at its original world position. It takes the geometry from the current, awake and sleeping floors, including surface excavation retained in a save. An offscreen collapse borrows geometry from the player’s floor and the other awake floors during its step. The survey generates terrain where it has no floor data. Later surface excavation trims already surveyed columns that reach the sky. The soil goes to the dig’s spoil heaps and the load below is recalculated from the remaining beds.

**Digging through a cave-in.** Fallen ground can use up the headroom in a passage. A pick aimed at the heap moves its material and trapped water into adjoining space. If the spoil has somewhere to go, the delver can clear enough headroom to walk through again. A heap that supports the remaining roof can let more material down as it is cleared. Creatures update their routes when the new headroom opens or closes a step.

**Striking floors and roofs.** Melee blows and blasts ask the generated paving for the board or flag at the point of impact. Blunt heads crush brittle material, edges cut timber, and points penetrate. The weight of the head and how squarely it lands affect the strike. Loose matter or stair lining can take the blow first. Overhead, a hit can cut a beam and reduce what it carries. An impact on an exposed board or flag chips a pocket of grain columns around the point of contact. Stone spoil is thrown clear of the pocket when there is room. Timber leaves loose splinters that can burn or be picked up. The saved cut determines the visible face, local height and space a ray can cross. At a roof opening, the surviving slabs and boards supply the exposed ends where they meet it. A deeper failure still uses the slab's structural damage or the roof frame. When a floor opens into a shaft, the falling body samples the paving that is still there and takes its material and weight from the original positions.

A harder digging strike reaches more grain columns around contact and cuts deeper near its center. A blast visits the tiles its pressure reaches, including diagonal tiles. Each exposed grain receives the pressure at its position, which falls with distance and loses strength around corners. The grain’s own material decides when it chips. Protected lining and barriers can keep the blast out.

**Striking a cracked dungeon wall.** A suitable melee hit takes grains out of the masonry where it lands. A blunt head drives brittle blocks apart in proportion to its heft and how square it struck. A pick bites brittle masonry, and an edge cuts timber. The chipped blocks survive a reload and can fall if their support goes. Pressure falls away from the contact and turns a stone to loose grains where it exceeds the stone's strength. Much of the rest breaks into moving pieces. A stone that loses its support can fall intact. Where there is already a crowded pile, crumbled stone adds spoil from its remaining grains. Chips removed by earlier blows are counted where they already lie. A glancing impact can take a shallow chip from brittle cave rock or laid masonry. A powder ball makes the same saved cut in either. The cut starts at the first occupied grain, so an iron face keeps the stone it covers. The removed grains leave the same recess for a ray, a later strike, and a saved run.

Sight through a chipped wall follows the line between the grains left standing. A narrow slit can admit sight from either side while the wall still stops feet. Powder balls and arrows also cross an opening when their path clears the stone. A shot beside the slit meets the first solid grain in its path.

A weapon held close to a wall draws in on that side. A two-handed weapon draws in when either hand is crowded. The hands can extend into a recess that clears the remaining stone. A wide swing can catch and rebound from a corner along its windup. A short thrust or pick stroke can still work into the material ahead.

Smoke can seep around bends in a cut wall. Only holes that connect two exposed faces transfer gas between rooms. The size of the connected mouths limits the transfer, and a blind recess stops it.

A pool against a cut wall can seep toward a lower floor or liquid surface on the far side. The connected route must fit below the source surface, and the mouths limit how much goes through. The pool gives up the same amount that reaches the other side, where it can mix, cool, or react with what is already there.

A cut in level paving wakes the pools beside it. Within each pool cell, the volume fills the lowest grain columns first. Water moving between pools of the same liquid crosses a cell edge only when its surface rises over a shared lip. Feet and digging blows read the water depth at the grain they touch, so a shallow pocket can be wet while its rim is dry. The renderer uses the same wet-grain footprint on these cells, including when the paving page is drawn at reduced resolution.

Bile eats the limestone it wets at a wall's face. A resistant grain shields whatever lies behind it. The pool spends bile on the grains it removes, and the remaining stone carries its load through the contact that is still there.

Fire burns exposed timber and coal a grain at a time. Dampness and char slow the burn. The burned material adds smoke to the air beside the wall, and losing a burnt joint can bring down the material it held up. When a cut clears enough room to walk through, the remaining grains set the headroom.

**Chipping intact masonry.** A suitable tool or blast takes individual grains out of breakable laid stone. The saved cut determines the visible surface and which part of the stone a ray can still hit. The materials that come out enter the room as flying chips or spoil. Freely moving rubble gives with the blow and wears the point of a pick less. A hard blow also loads the stone and its joints, so repeated damage can loosen what the cut leaves behind.

**Excavating the deepest dungeon floor.** A cut over a clear landing in the Crown chamber can open a shaft into that chamber. The fall uses the same world coordinates on both sides, and the opening and arena survive a save. A collapse or a falling object can damage the Crown before a delver arrives. If it dies in the empty chamber, the first delver to reach it receives the reward. Where no shaft can open and a cave exposes rock, picks and blasts cut the bed itself and move its spoil into nearby space. The bed stays lower after a save.

**Excavating cave ceilings.** A pick or blast can remove rock from the lowest exposed bed above a cave. The cut increases the headroom at that tile. The excavated rock falls into the room as rubble, and the remaining beds carry the new load. The cut and the debris persist across saves.

**Breaking through from below.** When excavation in a cave reaches the underside of an open dungeon floor above, the remaining paving falls and both rooms share one shaft. The opening uses surveyed world coordinates and can wake the upper room while the player stays in the cave. Locked room boundaries and lined stairs still bear the floor.

**Surface wall materials.** The layout that places each wall also chooses how it is built. The timber on a generated doorway stays timber on both sides and after a blow. A wall's saved masonry plot supplies the material for its blocks, collision, and exposed faces. The garden gate has a seed-chosen stone roof borne by its two stone jambs. Removing both jambs makes the lintel fall as stone and opens the gate to the sky.

**The cave under the eastern crag.** The survey looks for a dry apron where the crag meets the lake approach. The road and the cave use the same mouth. Chambers are cut to the local rock crown with enough headroom to reach the stair and rock left over the roof. Where the survey finds no dry apron wide enough, it uses the usual approach and cuts the entrance there.

**Digging down from the surface.** A blow can chip an exposed courtyard flag. Repeated cuts spread across the flags loosen the remaining stone and release it as spoil. The exposed backing uses the same fixed height for the Earth-to-rock boundary after every cut and reload. With floor breaches enabled, a cut in exposed soil makes a pit until the cut reaches the roof of a room at the same world coordinates. The excavated soil goes into spoil, the roof bay falls, and the opening uses the same shaft as a break between underground floors. A cut through exposed rock puts each bed's spoil at the brink as it reaches that bed. Exposed rock on the ground takes its material and color from the generated beds that continue into the cliff and underfoot. The pit stops deepening wherever the spoil has nowhere to go. A blast excavates the exposed ground its pressure reaches, including diagonal ground. The crater gets shallower as pressure drops. The blast moves spoil to ground outside its cut. Point and volume queries follow the same two triangles as the ground in the picture. A projectile that crosses an exposed slope stops where it first meets it. A wall, blocked tile or protected room below leaves a pit. A bomb on an awake surface can reach that roof during an offscreen step, and the shaft opens when the floors are reunited at the end of the step.

**What a moment on the land costs.** What lies on open ground is looked through once a second, and only the squares of the card that
changed are sent. The light on the clouds is worked out again only where grains have changed, and for all of them when the sun has gone
three degrees. The ear keeps what it has worked out for a sound while neither it, the sound, the tiles nor the doors have changed.

**Who sings out of doors.** A bird sits in about one living tree in three. The tree gives it its hour, its song and its pitch, and a felled
tree has none. Most sing in the morning, few at noon, more again towards evening; a few trees have an owl by night. They are silent in cold and
hard wind, after thunder, while rain or snow falls on their own tree, near a loud noise, and for 9 to 22 seconds after anybody has moved under
them. So a wood that is quiet on one side says that somebody is there. The wind you hear is the gust at your own place, less behind a wall, and
leaves are heard from the trees and grass that the gust is in. Crickets chirp by the warmth of the air and stop round whatever moves.

**Temper.** A blade in hand takes heat in live coals and loses it slowly (`core/src/temper.rs`). What it is dipped in decides by one figure, how fast that stuff takes heat away (`bank::quenches`): fast makes iron hard, slow makes it tough (`matter/src/temper.rs`). It stays so until it glows again. Glowing iron lights what burns, oil too, so whoever wants it tough waits until it is dark. Heat and temper are in the save.

**A light in a wall** is cut crystal over a vein. It shines as long as there is ether behind it, and what breaks it gets that ether. What burns down stays a body: charred, hot, cooling by the same rule as anything hot. The lantern holds a stuff, and how far, how long, how dirty and in what colour it burns follows from that stuff.

**Clay, brick and lime are stuffs.** Clay soaks slowly, lets nothing through and is slippery when wet. Brick is clay that has been fired; tiles and glaze are brick with a skin. Lime is mortar, plaster and chalky rock: frost bursts it, and water takes it away in centuries. Cistern and Ember are built of brick.

**What is built** asks for snow and wet only while there may be some on the land: from the first flake until the last of the melt is gone, and as long as rain falls or the ground is wet from it.

**The picture of the streams** is built anew only when they themselves change, what drifts on them, what stands on them, or the rock beside a fall. What the rain does elsewhere does not touch it.

**What a line of sight cannot touch is not asked grain by grain:** round all the grains of a part there is a box, worked out once for each blueprint, and only the parts whose box the line can hit are gone through. The answer is the same as if every grain had been asked.

**What flies off.** Whatever is struck, trodden on, dropped or broken says so in one event, `Ev::Off` (`core/src/flakes.rs`): which stuff, how many grains, which way and how fast. How many is what was lost there: the grains a blow takes out of a body less those that stay as real loose grains, or the bowl a blow leaves in a wall, of the stuff that lies in the wall at that spot. How it flies follows from the stuff's row alone (`render/src/flies.rs`): stone crumbles and gives dust, wood tears into splinters as long as its pull is good against its press, bone into short ones, crystal and ice into bright slivers, what runs flies in drops, what is light sinks slowly. Iron strikes fire on stone and iron, and on nothing softer. A foot stirs up what lies under it: dust, water, or whatever was spilt. Nothing in the rules follows from these grains; the ones that count are free grains as before. What is no matter (a shake, a flash, a ring that warns) stays with `fx.rs`.

**A dart is a body** (`darts.rs`). It flies 26 tiles a second along its plate's row, stops in the first thing that is there when it gets there, takes along the fire it went through, and then lies as a piece that can be kept for its iron and wood. There are six behind a wall.

**Fire is what burns there.** A flame has no look of its own. `burning::fuel` says what stuff burns, how much and how wide; `light::flame` says how hot that gets in the air there is. The renderer lets gas rise from the ember grains, and its height, colour and flicker follow. A light's colour is that of the same heat. On a blade the fuel is a film in twelve places (`blaze`): it catches where it was touched, creeps both ways, and each place burns until its film is gone.

**Quicklime** is limestone that slag has burnt. It lies in heaps and is harmless while dry. Each cell of it that water or blood reaches takes the wet in, steams, grows hot enough to burn feet and light what is near, and is lime when it is done, lower than before. The heat is the ordinary heat of the cell, so everything that asks how hot a place is knows of it.

Whatever carries something in a building goes by one sum (`core/src/sum.rs`): the bays of a roof, the boards of a deck and the blocks of a wall. Each is a piece with a weight, up to six neighbours and how stiffly it is joined to them. In every step the pieces pass on what they cannot keep, a few rounds at a time, until nobody moves. Weights are whole numbers, sixteen to a grain of stone, so what nobody touches does not move at all. What lies on a roof is told to it by kind, and the bay bears all of them.

A place stays as it was left for as long as the run lasts: its bodies, holes, doors and keys, and what its door asks. Nothing in it moves while nobody is there. A new run finds everything as its seed makes it. A save holds all of these places. (Switched off until exact saves are on.)

The four belt loops take the same items by keyboard, mouse or pad. Drag between pockets and loops, or point at an item in the satchel and press a belt key to swap it into that loop. An emptied loop stays where it is. Select a loop or choose **Equip** on a carried item to show it in the right hand. A new press of the right-hand action begins use. Select the same slot again to put it away. The belt shows the ready item and the progress of a use. A potion comes up to the mouth, a scroll opens, a device is set and a bomb is lit. The item leaves its loop or pocket when its effect begins. A blow or a deliberate combat input before that moment interrupts the use and leaves the item. You can walk during use, and the hands recover briefly after it.

Whatever is on the belt or in the satchel can be thrown or laid down (`tossing.rs`). Within arm's reach of the eyes it is laid there, past that it flies in an arc as far as an arm sends that weight. It then lies as any loose thing does (`lying.rs`), can be taken up again, and counts in `weight_lying`. A trap is held by any one thing of 1150 grains of stone or by all that lies there together from 950, what the player weighs. It travels as an input on the tape. Tap **Y** to throw the item in hand or the last selected belt slot. Hold **Y** to increase force. The arc begins at hand height and shows the landing point or the opening where the item leaves the floor. Throwing a bomb with **Y** lights its three-second fuse. It carries the same fuse in
flight, through a linked opening and across a save. Handle it as an unlit item from the satchel to move it without lighting it.

Press **G**, hold **L3** and press **X**, or tap **Throw** to send the held weapon into the world. **Arms and runes** also offers **Throw** for the active weapon. The physical weapon keeps its fitting and condition. Pick it up again after it lands. You can attack with a weapon already in the other hand, or draw one from an accessible strap.

**Control references.** Dark Messiah places kick on F and interaction on E. Minecraft gives belt selection and the action that uses the selected item separate inputs. Barony gives equipped items fixed locations in its inventory and offers multiple controller layouts. Gloomwood exposes inspect, equip and drop in a menu attached to the item. Ether puts item selection and use on separate inputs and lists the two hands and straps in Arms and runes. The Xbox input guidelines also call for remappable actions, digital menu navigation and alternatives to sustained button holds. The keyboard can be remapped in Options. Controller stick dead zone and left-handed touch layout are also adjustable. [Dark Messiah controls](https://strategywiki.org/wiki/Dark_Messiah%3A_Might_and_Magic/Controls) · [Minecraft controls](https://www.minecraft.net/en-us/article/minecraft-controls) · [Barony interface update](https://www.baronygame.com/blog/qod-update-launched/) · [Gloomwood inventory](https://gloomwood.wiki.gg/wiki/Inventory) · [Xbox input guidelines](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-107-input)

An oversized weapon takes a deliberate hold of Interact to pick up. The prompt names what will be put away and what a swap will leave on the ground. The hip loop and the strap on the satchel each have one place. A weapon attached to the satchel stays with it when the satchel is set down. The independent shoulder strap remains on the delver. **H** puts away what the hand slots and shoulder can hold and reports when a mount is blocked. Tap either free hand’s action for a punch, or hold and release for a power punch. Guard brings up a ready shield or shoves with a free hand. Shoves move bodies and loose props according to their weight. **Finds** keeps compatible duplicate compact weapons for comparison and salvage. Worn armour, carried weapons and supplies count toward light, medium and heavy carry loads.

In co-op, look at a friend's open satchel to request a pocket item, or hold a belt shortcut facing them and release to offer it. Each handoff needs the other player's consent. The keeper's courtyard locker stores extracted gear by party seat. Open it with **Use**, then select gear to leave or take. Marek works in a covered stall on the west side of the courtyard. Speak to him with **Use** while a starting outfit is available. The fitting window shows each kit's equipment before you accept. When you accept, Marek draws the weapon and armour out of Ether on his counter, then the equipment comes into your hands. A delver can take one outfit.

**The courtyard crossing.** A socket on the eastern paving takes a house crystal. With the crystal seated, the keeper can make the existing yard visible to Steam friends, invite named guests, or take public knocks. A knock needs the keeper's word before a delver receives the world. Use the socket to see your delver break into Ether and step through into a place of stone causeways and floating signs. You can visit the plane offline. Look up or down as you move to change height. Follow the galleries for Steam friends and open calls. Face a golden sign and use it to visit, knock, or watch for a party to come back from below. At the keeper’s stone you can set access, invite friends, answer knocks and send guests home. Read the directory from either gallery or open it with the map control. The Tally Board has its own station. Use the home arch or Back to return to the courtyard. A seated guest takes shape in mint grains at the first free marked stone, with a gold thread from the socket. Close the crystal to turn away new crossings. A separate action sends guests home. The permanent ward on this paving keeps ordinary blows, fire, spills and fumes from carrying harm through it.

**The tally stone.** Two delvers within reach of the warded stone can propose one exact handful of a material for another. The recipient reads the fixed offer and accepts or declines it. Both stores change in the same step, and an offer falls away if either person leaves. It spends the holdings of the present company. The visitor's home keeps its own purse.

**The warded inn.** The hearth and benches stand beneath a roof next to the crossing stones. Use the hearth to see who is under the roof with you. When the Tally Board is available, open it from the tally stone to post an offer, take its exact terms, or collect a parcel. These orders use a Steam-linked market pouch. The tally stone still handles barter from the courtyard's own supplies.

**Voices in the courtyard.** Marek calls from his stall when a delver arrives. Orra, Bram and Ilse greet a delver who comes near, wherever their day's work has taken them. Each greets once in a visit and has different words for a delver who has already been below. **Use** gets an answer even after the greeting. None of it is in words that can be heard: each babbles it in a voice of their own, and the words stand over their head. They may give a name, make an offer, remember a past dive, or say the work is done. A notice still gives the exact price or tally. Marek talks through the fitting window and speaks again when the outfit is ready. An answer takes the place of a greeting already in progress.

A blow on a wall is felt by so much of it and not by so many stones. What a stone takes goes by its size and by how much its joints still hold, so a hole costs the same in rubble and in ashlar. Its weight finds its way by the one sum that roofs and decks use, however many stones it touches.

When a cut reaches a joint, only the places with material on both sides still carry load. A gap through both stones counts once. Once a joint is severed, the weight has to find another path or the unsupported stone falls.

How a floor lies is dealt by the run (`delve/mission/routes.rs`): eight ways, a ring, an eight, a gate, a wheel, a ladder, the long way round, three ways and a chain, and never the same on two floors of one run. A torn wall opens outwards only.

How much a tile takes from a sound goes by how high its roof is. When a block falls out of the wall over a gap, the gap is higher, and the next sound through it goes by the new height.

**A machine** is parts that each keep one law. A plate goes down under feet or under weight that lies on it. A chain hands on a pull while every link of it is whole. A bow is drawn by a weight that sinks, four times, and then has to be wound; its latch catches when nothing pulls and lets go when something does. It holds four darts, which can be taken out and laid in. So a plate that is held down jams it after one shot, and whoever or whatever pulls sets it off. (`core/src/machines.rs`, `matter/src/machines.rs`, `tuning::machines`)

**A gate's wheel and its lever** (`store.rs`, `machines.rs`). The wheel winds the gate up for as long as somebody stands there, and a catch
holds it where it was left: a little way up lets out little, and let go it falls shut with the rest still behind it. A lever by a wall of
the same room does it from a few steps off, by a chain over the floor, for as long as it is down and every link is whole. Cut the chain or
strike off the arm and the gate falls. Where two chains to one thing meet they become one tile with three arms, so no two lie on one
another and a cut there stops both. A gate that was broken, blown up or burnt is open for good, as ever.

**What lifts bars** (`cages.rs`) is a chain of the same kind, from the pan over the floor and up over a wheel. Weight on the pan pulls at it,
and so do hands: somebody who hauls has them up in some three seconds, and once he lets go they run back slowly enough to get in, but not to
stay. Cut the chain and they fall at once, whatever lies on the pan.

**Spikes are a frame that a weight throws up.** Those that lie by one another are chained to one weight on a wall, which has four throws in
it and is wound up by hand. A throw is over as soon as the frame is up: it sinks again by what it weighs itself, and whoever comes later has
its warning over again. Cut its chain, or let the weight run out, and it is something to walk over. Where no wall can bear a weight there is a spring under
the frame, as there is under one that is set down by itself.

**Three things that a hand lets go of.** A grate (`grates.rs`) hangs over a doorway on a rope, like a lamp; let go or cut it comes down on
whoever is there, waits until nobody is under it, and is wound up again after a while, so it holds up a hunter and shuts nobody in. A hatch
(`hatches.rs`) is a lid over thin ground: it bears whoever walks on it until its lever is pulled, and then that ground goes at once. A cart
(`carts.rs`) stands wedged at the top of a slope steep enough to carry it. Nothing but the ground says how fast it goes and where it stops,
and beside a doorway it goes to planks.

**A lamp hangs by a rope** (`ropes.rs`) that goes from its hook along under the roof to a wall and down to a cleat, tile by tile, and is
drawn where it is. Whoever looks up can cut it wherever he stands, fire and a blast part it, and a hand lets it go at the cleat: down comes
the lamp on whatever is under it. A plate under a lamp is chained to that cleat, and does the same for whoever treads on it.

**A bell on a wall** rings once for each time that something pulls its chain: a foot on a plate, a lever, or a hand. Everybody in earshot
hears where, so it wakes a room, and calls one away from a door as well. Without its clapper it only knocks, and with its chain cut it is
silent. A plate has one where neither a bow nor a lamp can be had.

**A blade on a beam** (`blades.rs`) is drawn up under the roof and held by such a rope and cleat. Let go it swings as anything of its length
does, faster at the bottom, less and less, and hangs still at the end. It cuts whoever its edge meets, and what is solid stops it.

**A pipe with a valve** (`pipes.rs`) has oil or water behind it, so much and no more. A chain lifts its flap for as long as something pulls,
and a hand on the valve shuts it for good or leaves it open. Torn off its wall it gives up all that is left at once.

**A trap can be carried off** (`hangs.rs`). A weight that is wound up and a bow that is slack come off the wall into the hand as the bodies
they are, notches and all, and hang again on any wall that bears them, the weight beside the bow. Darts are laid in out of what is in the
pouch. A wire snare that is laid in the row of a bow without a chain is chained to its latch: it holds nobody then, but every time somebody goes through it,
whoever that is, the bow lets go.

**Beams bear.** A joist, beam or rib that is burnt, hewn or laden through breaks, and only the slabs it bore come down, after the usual warning. A pick aimed up meets the joist before the slab. (`core/src/beams.rs`)
The ground that falls into a player-caused cave-in can fill the space below the roof and block an approach. It stays as material in the
fallen bed and surrounding heaps. The route audit applies to the intact generated floor. A blast takes material out of floors and weakens nearby beams or roof bays
according to pressure and material strength. A pick deepens cuts in the ground, and the dirt moved out of a surface cut collects in heaps.

**Floors and roofs are laid, not painted.** In rooms and passages of stone every flag, slab, rib, joist and boss is a stone or a beam of its own (`core/paving.rs`, `beams.rs`): its size, how deep it was sunk, how much of it
feet have worn and whether it is cracked or gone follow from the floor's seed, the ways between the doors and the bed of the rock it was split from. Nothing of that is kept, any tile can be asked by itself. `render/pages.rs` looks at
these stones grain by grain and lays what it sees on a page, a few tiles in every picture and the nearest first; `level.wgsl` reads height, stuff and tone there, goes down into the joints and lights their edges. So what one
sees is what a pick takes out. What crumbled off a wall lies at its foot as grains of that wall (`crumbs.rs`), the same before the first kick as after it. What is laid in the floor later, such as the chain of a trap, makes
the untouched ones lie beside it (`crumbs_part`), and what is real by then stays. Looks other than Stone still have their pictures.

**From afar** a figure is drawn with fewer and wider grains. Which ones is worked out once from where its grains lie (`matter/src/thin.rs`): first those that cover its surface evenly, part by part, then the rest. A plate never stands for what is under it, and a part of under 60 grains gets no more than its share. Rust starts in patches and leaves bare iron between them; it is darker than anything that glows. Still by hand: the distances and widths in `thin.rs` and the three rust colours.

**Light in the air.** What the air of a tile takes from light is what one sees there; no halo, beam or shaft has a rule of its own. `passes` in `reach.wgsl` is the one walk from a point to a lamp: it says how much light gets by and how much the air took on the way. `light.wgsl`, `fx.wgsl` and `air.wgsl` all ask it. `air.wgsl` draws the air at half size, lamp by lamp, and lays it over the scene; smoke, mist and the lantern's beam are there and no longer in compose. `World::air_takes` holds the same number for the rules, but no guard asks it yet: they see through smoke. Whoever wires that in keeps to the picture: nothing is hidden within three tiles. The walk is made twice, with and without great heights (`high_floor.wgsl`, `level_floor.wgsl`): see "Programs made late". What draws the air is made right after the first picture, one program a frame, and then the air fades in over 0.6 s (`air::Pipes`). Whoever presses sooner than that is in the yard, for about a second, without its smoke and beams in the picture; the rules count the smoke all the while. In open country lamps count up to 60 tiles off. By day a lamp's light in the air is lost in the sky's (`air::glimmers`), and what is lost is not drawn; nor is the veil where nothing hides.

**Programs made late.** The programs that not every floor is drawn with stand in one list (`gpu::Late`) and are made by one function (`Renderer::ahead`): behind the dark card that names a floor, and, for those that say `on_title`, at the title, once nobody has touched anything for half a second and the yard comes next. The title stands still for each, about a second on the RT7 tablet, so there is half a second between two for a press to be heard. It is judged as usual meanwhile: calling it loading moved the first coarser step from 3 s to 6-9 s, for early players into the yard. What walks to a lamp with great heights can draw every floor, so that is made for the first picture, and nobody waits for the shorter one: until all three of it are there (`Gpu::low`), each floor's heights are written wide (`Level::tall`). They are made when a card is up anyway. A player who puts every card away at once never has them, and sees the same.

**What the title waits for.** The title is drawn without the room behind it, which no menu lets through (`Renderer::plain`), and waits for no figures. The room comes once the title has been seen, its figures are made and, where the yard comes next, nobody touches anything: by it the title finds out how finely to draw. What puts the yard's picture together is made before the title; the stream's three programs at any menu after it has been seen; the land's when nobody touches anything. A page without helpers builds the room at once. In a browser the floor's first picture may take seconds, so what was pressed says so for two pictures, and only then is the run begun.

**Wounds.** Lost hearts leave cuts, scrapes and bruises on both arms, each in a place of its own (`battered.rs`), and they go as the hearts come back; the same places show it on a friend. The hands tell the rest of it too, whatever they hold (`docs/VIEWMODEL-GLOVES.md`): poison is violet on them, a wet arm is dark and shines until it is dry, and the glove is of the suit that is worn and wears with it. A hard glove hides the bruises and shows the blood. All of it is read off the player and decides nothing. A blow leaves more than the life it took, and what it leaves follows from what it was: an edge opens you, a weight shakes the arm or the leg it lands on, fire burns, ice chills. Plates stop the blood and not all of the jar. Blood you lose is blood on the floor, rats come to it, and poison gets in quicker where it gets out. Each wound costs a little, passes by itself, and is helped by what lies about: cloth binds, a brazier sears at a price, fire warms, water cools, rest steadies. Light never costs a life; full may, but never the last; off is the game without any of it. The setting is on the tape.

**The smith’s mark.** A weapon keeps its family and a set of replaceable parts. The mark records a seed,
family, floor band, inscription, choice of stock and number of honing passes. Reading a mark rebuilds the
piece. Chest, creature, outfit, shop and forge rolls use independent named streams. Looking at a price,
changing stock or opening the satchel never rolls again. Only a paid forging advances the smith’s count.

The five tiers overlap in quality. From the first through the third depth band, the chance of the fifth
tier rises from 3 to 15 to 55 in a thousand. The Warden, Keeper and Crown each leave the best of five rolls,
ordered by tier then quality. Other eligible kills have a 6.5% chance, rising to 22% in armour. A weapon on
the floor is a body. Taking it whole requires a cool, intact skin. Once damaged it can still supply loose
matter. A full bag leaves an intact find in place.

Iron, wood, stone, bone, brick, gem and lightstone draw on the bank. Pack mass uses weight. Starting the
stroke uses inertia, so lightstone can lighten the pack without making a heavy head effortless to lift.
The cut and grip change timing, sweep, spread, noise and strain. The balance point trades a faster start
against a slower return. A Pauper’s piece quiets as ether runs low. A Lamplighter’s reaches farther with
the lamp raised and makes more noise. A Sentry’s rewards standing still. A Widow’s wears faster for speed
on the last life. Inscriptions use the same impact workings as hand-set runes, including their costs,
fuel checks and effects on the room. See `core/src/make.rs`, `loot.rs`, `enchant.rs` and `make_costs.rs`.

### On the player's eyes

What gets into the player's eyes is made of grains like everything else (`crates/render/src/pane.rs`). The pane is a sheet of the game's own large pixels, about 180 of them high. Each drop, speck and flake on it is a body with a stuff, a size, a speed and a warmth, and its rows say what it does. What has a `flow` hangs until it is heavy enough, runs, leaves a trail, joins what it meets with the momentum of both, and dries. What has none lies where it fell. A head that is thrown round leaves it all behind; `melts` and `freezes` turn one stuff into another as the face warms it; a lid pushes it down and off. Mist gathers into drops, rime grows in from the edge, in needles because a tip that reaches further takes the vapour from those beside it, and thaws into water, and tears swing along the lower lid. No dice are thrown for any of it: where a grain ends follows from how it came, and how well a lid takes it from where it lies. A helmet is seen from the inside as the grains it has left, so where one has been knocked out there is a hole (`Gear::brow`).

`crates/render/src/gaze.rs` says what gets there: what `Ev::Off` throws near the face, what runs in whoever is cut close by, what hangs in the air there, rain and snow. Nothing of this is in the world, in a save or in a tape, and no rule asks for it. Nobody blinks of themselves while a blow is coming or a bow is drawn. "Calm" stops all that moves, no flashes means no lids, high contrast halves what lands, and "Eyes" turns it off.

## 3. What comes of it

None of these were written as such:

- Cut a guard and its tallow lies about its feet. Knock a torch into it and the guard burns from the ground up.
- Bile from a Harrier eats the plate off a guard who follows you through it.
- A holed barrel of water puts out the fire you started with the one beside it. If you have ether for powder, the same
  water strikes everyone who stands in it, you among them.
- A guard who has lost its falchion goes back for it. Stand on the oil between them.

**Every try answers.** When the player's own hand brings two stuffs together and nothing comes of it, `World::tries` (`core/src/answers.rs`) says so: two dull knocks, first the one stuff and then the other, each time; a line once a run ("Bone and blood leave each other alone."); and a sentence on both pages of the handbook, kept with the records. If the bank has a row for the two and it was only too cold or too little, there is a wisp or a drop instead, and the line says what was wanting; that is not news for the handbook. Whether two stuffs leave each other alone is asked of the bank (`answers::alone`), so a new row takes the pair out of the list, and out of old records as well. It hears of a blade swung low onto what lies there, of bile on a body without iron, and of what runs out of something the player has holed. New ways to bring stuffs together call `tries` where nothing came of it.

**The handbook is a codex.** The world marks what stuffs and creatures do in front of the player (`World.codex`), `Learnt` keeps it with the records, and a page says only what has been seen, in words read off the bank, the blueprints, the anatomy and the appetites. No rule asks what is known: it pays in what is shown. `World::codex_here` says what would work on what is under the crosshair, and the interface says it to whoever has found it out.

Bats go through walls, but not off the map: at the rim they turn back.

## 4. What protects the run

- Doors, stairs, chests, keys and everything a floor needs are not made of anything a blow can take (`flammable`,
  `is_breakable`, `props::stance`). A chest is wood and does not burn.
- Grains of furniture and drops of fluid are worth nothing, so nothing can be farmed.
- The floors themselves are drawn exactly as before; armour is put on after (`World::enter`).
- `tests/playthrough.rs` finishes whole runs by bot after every change.

**Playing at random.** `examples/fuzz.rs` plays the rules with random input, odd habits, lab deeds, and saves that
somebody has been at, until something breaks. After every step `play/check.rs` asks what must always hold: every
number is a number, everybody is on the map, nobody has more lives than there is room for, and no list grows past its
bound. The same seed must play the same way twice. A failure is shrunk to a short list of deeds that anybody can play
again. A save that says what cannot be is refused.

## 5. What it may cost

A step of the rules has 16.7 ms, and on the web shares it with the picture on one thread. `cargo run -p gem_core --release
--example cost` fills the Assay Room until nothing more fits and prints this; `--slow` names the worst steps.

Every blow that takes a life is written down with what mattered about it: iron, from behind, past the plates, what the player stood in. At the last one the world is looked at as it stands, and at most two things are named that were within reach and would have helped. That is asked of the bank, the anatomy and the rules, so whatever comes to kill people later is judged like the rest, and where nothing can be said nothing is. The first time in a run that two stuffs meet by the player's doing pays ether: 100 divided over the whole table, so a longer table does not pay more in all; what comes of something let loose is still the doing of whoever let it for 8 seconds.

The world goes in steps of a sixtieth of a second, whatever the machine draws. A blow holds it for a number of those steps, not of frames, so a fight lasts as long at fifteen frames a second as at sixty. What is left of a long frame after a hold is played, to the nearest step. After a stall at most a tenth of a second is made up, and nothing is owed after that. A press that falls between two steps, or into a hold, is done at the next step, once.

| scene (23 December 2026, Ryzen 9 9950X3D, native, commit 858c5c3d) | median ms | 99th | worst |
|---|---|---|---|
| eight guards in armour, being cut | 0.10 | 0.38 | 1.0 |
| a flood on its way down | 0.004 | 0.30 | 0.7 |
| a floor of burning oil, 40 fires | 0.04 | 0.24 | 0.4 |
| 14,000 loose grains | 0.07 | 0.55 | 0.8 |
| four pillars and their roof | 0.08 | 1.4 | 4.1 |
| all of it at once | 0.31 | 0.97 | 1.6 |

The numbers of 22 December were taken on another processor and cannot be set beside these. Of 60 runs the bot now gets out of 42, and
58 get past the first floor.

What keeps it there, and must go on doing so:

- Nothing has a body until something touches it. A room of whole furniture and guards costs nothing.
- Nothing moves that lies. Pools are looked at a sixteenth at a time, loose grains an eighth.
- There are ends: 16,000 grains, 4,096 wet cells, 420 cells looked at by one pour. Past them the oldest dust makes room.
- The card is told only which blocks of a body changed.
- Of where things stand it is told only what is new: `changed` in `render/src/grains.rs` compares with what the card has, so nobody has to say that something moved. A row that changed by itself goes from its first new texel to its last, and several beside each other go whole, since asking costs more than the bytes. A figure at rest is posed once and kept with the address of its plan, for the lab's draft gets a new one whenever its sheet is changed.
- `cost` says at the end which scenes are over 0.7 ms at the 99th step. That is meant for the web's program on this PC, where a weak machine needs about six times as long; a native run says it too, but the measure is not made for it. A part of a scene's name runs that scene alone.

Budget: all of it at once stays under 2 ms in the middle and 8 ms at the 99th, native. A phase that breaks this is not done.

In the web build the rules are compiled at speed level 2, everything else but the sound for size. Measured in WebAssembly on 23 December 2026 (seed 9, five minutes of the bot, best of four rounds): the average step 90 µs against 119, the 99th in a hundred 509 against 757, for 36 KB more to download. Level 3 gained nothing. Grains are asked the cheap question first: who can take grains is worked out once a step, distances are compared by their squares and measured only when close, and hot tiles are a map. A grain's place in the list is part of the rules (its whim, its turn to think), so the list must never be sorted or compacted for speed. Measure in WebAssembly, not only natively: what is dear is different there.

On the web the game has two ways to the graphics card (`card.rs`). Android is asked for WebGL 2 first, because the one tablet measured (RT7, Mali-G57) runs at 30 frames a second on it and 18 on WebGPU; everywhere else WebGPU goes first. `?webgl` and `?webgpu` force one. When the browser takes a WebGL context away the game stands still, and when it gives it back the renderer is made anew. A lost WebGPU device is not handled.

**Two programs put the picture together.** `compose.wgsl` is one text for both. `above.wgsl` with `sky.wgsl` and `weather.wgsl` answers its questions on the land, `roof.wgsl` below ground, so the dungeon's program carries no sky. Direct3D writes every call out where it stands, so copies make a browser slow to start; but length is not all of it. On 23 December 2026 (Windows, WebGL 2, RTX 3090, a busy PC, medians of 5) the shorter land program took 2.4 s to prepare where the longer took 6.1, and `reach` with its wide heights cost 0.14 s in the lamps' light and 0.2 s in `fx` without adding much text. So a change to these programs is timed there. `no_shader_takes_direct3d_long` counts it: 10,000 for a program, the dungeon's too (8,063); 25,000 for the land's (23,862); 40,000 for `level` (38,384); 24,000 for the pouring of ether (22,646). These limits only go down. Two things keep them low: `noise` asks for its four corners at once, and a pixel and what it mirrors are lit from one place in the text, in a loop of two. With the first split, before the hills, all WebGL 2 programs together took 7.2 s there instead of 24.5 s.

## 6. What comes next

Each is playable by itself. The first is this branch.

Done: the slice, the building, heat, the player as matter, rooms made of something, creatures that rebuild, finding out,
living things, the playground, working matter, beings of stone, clockwork and slime, secrets, senses, the Crown, flow.

Being built, each on its own branch from there:

1. **Circuits.** Charge through whatever conducts, crystal that keeps it, machinery that wants it.

## 7. How the old was moved

By extending it, one crate at a time, and never two of anything. `cleave` became `carve` and serves both creatures and
furniture; `tinder()` and `gloss()` went, and the bank answers; `Zone::Legs` became a left and a right. Bare Bonehands take
the same harm as before, to the grain, and the older tests were not changed to pass. Saves hold no bodies, so old ones load.

## 8. Adding to it

- *A stuff:* a name in `Stuff`, a row each in `bank.rs`, `kin.rs`, `goes.rs`, `breaks.rs` and `damp.rs`. What it does with the others follows from those by the laws. The tests there check it.
- *A creature:* a figure, and a line in `anatomy.rs`. It can then be disarmed, lamed, blinded, burnt and bled.
- *Armour:* `Model::wear(|m| ..)` round the parts that are put on.
- *Looking at it:* start the game with `--lab`. The Assay Room has a workbench (`core/src/bench.rs`): paint any stuff, set anything
  down, strike or heat or charge a part of it, hold time, step it and go back. The Why page says which rule did what (`why.rs`); it
  is written only in the lab. The Bank page changes a row for the lab alone (`matter/src/trial.rs`) and prints it to paste. A set-up
  is one line of text (`scene.rs`): keep it on a shelf, or start with `--lab-scene "lab1 .."`. A new stuff is on every page by itself;
  a new creature needs a place in `tries::MOBS`, and the compiler asks for it. `capture lab` draws all of it.
- *Getting about in a run:* F1 in a run of one's own opens the same workbench on its tools page, in hand (`core/src/bench/might.rs`,
  rules in `core/src/might.rs`): a big bomb, a dig through walls and floors, god mode, and a few errands. A click uses the tool, the
  wheel changes it, a kick goes to the next row. Looking and choosing change nothing. The first thing done keeps the run as it stood,
  and from there on it is the lab: nothing is counted, and over again or Continue goes back to the run. In a party there are no tools.

**Creatures and rooms from sheets.** A creature can be a text file in `crates/matter/sheets`: which body it is like,
then strokes in order (`paint`, `wear`, `bare`, `belong`, `cut`, `bear`), what its parts can do, what it bleeds and
runs on, and its numbers. A room can be a text file in `crates/core/rooms`: `put`, `lie` and `clad` lines with where
and near what. `sheet.rs`, `kept.rs` and `plans.rs` read them, and a wrong line is refused by its number. The first of
each, the draft, belongs to the lab: its pages write that text, so what is tried and what is kept are one thing, and
scenes carry it. `KEPT` lists who comes into runs. A sheet's room brings its own die, so a new one changes only the
floors that get it. `examples/make` puts a new name everywhere the compiler and the tests ask for it.

## 9. What lasts, what resets, what is saved

Three things are kept, each a line of text of its own (`game/src/store.rs`). Nothing else outlives a step.

| kept | what is in it | begins | ends |
|---|---|---|---|
| the run (`run`) | the start of the floor you are on: the delver, what they carry, the seed | when a floor is entered | death, escape, or giving up |
| the records (`records`) | runs, escapes, deeds, the handbook, which ways out of the yard are open | the first run | only when the player clears them |
| the place above (`above`) | which of the people there have met you, what they think of you, how the last dive went, how the last nine ended, and what a hidden place was changed to | the first change made to it | with the records, and not before |

**What survives a death:** the records and the place above, whole. **What does not:** everything the delver had on them, and the floors
below, which are drawn anew. On a new run the delver starts with their usual satchel. On another descent in the same funded solo run,
the delver carries their current satchel even when the dungeon is redrawn. Anything spent on an earlier trip stays spent.

**The place above**
- It is the same country for everybody: `land.rs` draws it, and only what differs from that is written down.
- *Ways stay open.* A wall that was broken out of the yard is open for good.
- *What has a row stays as it was left.* What was opened, drained, healed or felled at a hidden place is a fact: a name and a number
  from 0 to 255, where 0 is how the land is drawn and is not written down. Each fact has a row in the table of those places, and
  what has no row there is not kept. A death takes none of them back. Dug ground and trees felled anywhere would be a list of
  their own, with a limit; there is none yet.
- *Everything else is put back.* What is broken, burnt or spilt stays so until the next time somebody goes below. When they come up
  it is mended, or a new one stands there. So nothing without a row can be lost, and nothing can be farmed. A row must not give
  something each time it is changed and changed back.
- *People are not lost either.* Whoever is hurt goes down, not dead, and is on their feet after the next dive. They do remember who
  did it. The dislike wears off, one dive at a time, and what was done for them does not. Nothing a run needs is theirs to refuse: the way
  down is open whatever they think.
- The road is lit by somebody: Bram walks from lantern to lantern at dusk and puts them out by day, and lights his own fire when
  he comes home, which is the light in his window. Hurt, he lights nothing, and the road stays dark (`folk_lamp`, `folk_hearth`).
- In a solo visit, **Use** at either roadside lamp spends 20 loose wood once for both signs (`tuning::road::WOOD`).
  The map and compass point to the cave and cellar of the current country. The ground between stays unknown. The village
  remembers the work (`Home::road`). The front stair asks for none of it. See [the roads out of the yard](OVERWORLD.md).
- *The house is not kept, it follows.* It stands as high as there are meetings of two stuffs somebody has seen (`STANDS` in `house.rs`), and has one
  thing on its wall for each deed. Both are in the records already, so there is nothing about it to save, to lose or to have twice. What it still
  wants is a thing in it that is empty: a fire basket without coals, then a shelf with one thing for each meeting (`World::house_wants`).
- The cellar hoist stands at both ends of the old cellar stair after the map signs go up. Spend 12 loose iron at the upper
  handle to fit new pins. At the lower handle, spend four wood to send a parcel of 12 loose iron or wood. The bell rings where
  you pull it and follows the ordinary paths for sound. One parcel waits above, even if its sender is lost, and taking it clears
  the basket. Both ends take one keeper at a time.
- **Village work** shows the specialists’ orders. At their stations, Orra takes eight iron for a Snare, Bram takes six wood
  for a Rattle, and Ilse takes six stone for a Scroll of Mapping. Each takes one order at a time and works on it during a
  shift at the station. The order tells you when work is waiting and when to make room in your satchel. Collect it from the
  same specialist to free their bench for another. The work stops when the yard sleeps, and an exact save keeps the time
  already worked. A short save keeps the payment and the earlier time recorded at the floor checkpoint.
- Once Bram’s signs are up and Ilse has ground a new lantern glass, she marks a survey post by the lake and a pass in the foothills. Use either post
  with sound glass to read the routes between the shore and the cave mouth. A shorter way over the lake is reported only
  while every sheet along it bears the player, their armour and the weight already there. The dry trail uses the marked pass.
- Once the signs are up, Orra works on the fitted coat you wear. The Quiet Watch coat takes 15 lamp oil to toughen its iron.
  The Quilted jack takes eight wood for toggles that slow chill, the Reed mantle takes six bone for quieter bindings, and
  the Kiln apron takes ten stone to bed the tiles so burns build more slowly. Hardening the Mirror harness takes six light
  stone. Its face turns harder blows and chips faster. A patch brings the work of the grains it gives. Orra signs a fully
  treated coat for four gems and works its later replacements for two fewer measures or grains. Her mark follows the same
  coat through the locker. Exact saves keep its damage and the work that remains.
- *What has been read on a wall is not read again before all of it has been* (`Home::read`, `scrawl.rs`). A wall speaks of its room as long as
  there is a row of `MEETINGS` true of it that was read nowhere yet, and after that says the next of the old lines, those of its floor first.
- *There is a hook for everybody who went down* (`hooks.rs`), up to nine of them on the wall by the gate, and then the oldest comes down. Whoever
  came back has hung their lamp up again. Whoever did not has a bare hook, and its board has turned to the stuff that ended them. For that every
  loss of a life names a stuff (`World::lose`). It is written as `gone=lost:2:0:bone`: how it ended, how deep, who, and by what.
- *The last one lost lies below* (`Tale::Followed`, `secrets/tales.rs`), on the floor they got to, for the next run only. The floor is drawn
  anew as always, and they are laid on it by dice of their own, so nothing else on it moves. What a fire ended is black, what bile ended has
  holes where there was iron, what ran is still about them. There is nothing to be had from them.
- *What was found stays found.* A discovery is a name in a list, in the records. It is never taken back, and never counts as a number that grows.
- Places nobody is near are not worked out step by step. People are put where the hour says they would be.

**How it is written**
- Only differences, by name: `folk=smith:3:1` and never "the fourth one". A name is never used again for something else.
- A line begins with its version (`above1`). A key nobody knows is passed over, one that is missing is as it was at the beginning, and
  a number out of bounds is brought back inside them. A save from before there was an above is a save where nothing happened yet.
- There is an end to it: every list is a list of things that exist, each at most once, so the line cannot grow without limit.
- What moves from the delver to the house, or back, is written on both sides in the same step, so that nothing can be had twice by
  closing the window.

**Choices that would change how one gets on.** None is made here. Until it is, the game does what the second column says.

| choice | today | recommended | where it is decided |
|---|---|---|---|
| taking something down from above | nothing: the starting gear. The lantern and the blades are the same ones, so glass, oil and edges that were seen to stay so; what is worse than new is made good | one thing from the house for each dive, gone if you die | `World::carried` in `ways.rs` |
| coming up in the middle of a dive | the dive is over, and what was carried is gone at the next one | the same, but one thing may be left in the house | `World::go_up` in `ways.rs` |
| gems brought up | they are not money above | the same: people trade in stuffs, and gems stay the game below | `Person::has` and `pay` in `folk.rs` |
| after an escape | the summary, then the title | the summary, then the yard, with something of it in the house | the buttons of `ending` in `ui/src/cards.rs` |
