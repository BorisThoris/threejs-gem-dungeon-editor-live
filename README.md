# Gem Dungeon

A first-person 2.5D pixel-art gem heist, in the manner of Doom, where everything is made of pixels you can knock loose. Three floors down; the way to the next one costs three gems, then five, then seven. Every gem
you lift rouses the Warden that walks the halls, and whatever you are still carrying when you climb out is what you got
away with.

Rust and [wgpu](https://wgpu.rs), one codebase, two builds: a native executable for Steam (Direct3D 12 or Vulkan) and
WebAssembly for the browser (WebGPU, or WebGL 2 where there is none).

## Playing

| | Keyboard and mouse | Controller |
| --- | --- | --- |
| Move, dash | WASD, Shift | left stick, LB |
| Look | mouse | right stick |
| Attack, shove | left click or Space, right click or Q | RT, LT |
| Next weapon | R or the wheel | Y |
| Use, take, read, pay | E | A |
| Raise or lower the lantern | F | X |
| Bar a doorway | B | B |
| Belt | 1 to 4 | d-pad |
| Satchel, map, pause | I, Tab, Esc | Back, right stick click, Start |
| Work ether: tap to use, hold for the next power | C | RB |
| Mark a room, drop a key | G, X | LB and RB, left stick click |

Every key can be changed in Options. Touch controls appear when a finger does. F11 is fullscreen.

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
- **Light holds loose pixels still, fire ends them.** Torches and braziers can be shoved over or shot down; wood, cloth and
  bone carry the fire on. A blade through a flame stays lit a while.
- **The Warden can reach into your purse.** Drive it off and you get back what it took.
- **The floor's teeth bite anyone.** Lure or shove the Warden onto spikes twice and it runs. It learns after that.
- **The floor loses patience.** Time and alarm are heat, and heat sends for a thief, something with wings, and at last
  something that does not use doors.
- At the last stair the Keeper kneels only for a blast. Beyond it: climb out, face the Crown Warden, or go round again at
  double the danger with everything you carry.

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
