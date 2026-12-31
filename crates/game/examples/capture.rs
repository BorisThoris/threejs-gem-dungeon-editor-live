//! Films the real game without a window, on the graphics card.
//!
//!     capture shot  <out.png> [--seed N] [--at SECONDS] [--size WxH] [--delver N] [--depth N] [--screen title|pause|satchel|map|handbook|options|play|resume] [--no-hud]
//!                       [--data <folder>]   (what is saved is kept there, and `title` and `resume` find it; without it nothing is)
//!                       [--press "pause down down down accept beasts"]   (keys, once it has got there; any other word takes a picture called that on the way)
//!     capture film  <out.mp4> [--seed N] [--from S] [--seconds S] [--size WxH] [--fps N]      (needs ffmpeg; h264_nvenc)
//!     capture bench [--seconds S] [--size WxH]
//!     capture lab   <folder> --do "at 9.5 8; to 9.5 4.5; hold; hit; shot armour"      (or --script FILE; every word it knows: `lab` below)
//!                       [--lab-room cistern|oilstore|smithy|nest|kitchen|overgrown|rot|sluice|slagvault|vault|boss|..]   (one of the dungeon's own rooms, see `scene::Place`; says where everything in it is)
//!
//!                       [--two | --shaft | --breaks]      (a real first floor in front of its thin ground, which opens onto the second; two rooms with a hole between them, or the yard with one down to the first floor: `gem_core::links`)
//!
//!     capture list            (every room, biome, creature and thing there is a name for)
//!     capture check --from CHECKOUT      (are its shaders right? no graphics card)
//!     ... --from CHECKOUT     (its shaders instead of the ones built in: needs `--features look`)
//!     capture scenes <folder> --script FILE [--only WORD]     (many scenes on one device, each as if it were alone: `capture/scenes.rs`; `scripts/eyes.mjs` runs it)
//!     capture names                                           (every creature, stuff and room there is, for scripts)
//!     capture film  <out.mp4> --tape FILE [--from S] [--seconds S]      (a run that was recorded: see `gem_core::tape`)
//!     capture film  <out.mp4> --party FILE [--seat N] [--from S] [--seconds S] [--sums FILE]      (a run of several: see `gem_link::world::Again`)
//!
//!     ... --arms              (the arms before the eye are worked out from their joints, for the weapons that can be held so, and whoever is struck answers as it happens; the second not with --no-struck)
//!     ... --with N            (N others go down as well, each a bot that keeps to the party)
//!
//! The bot plays, so a seed and a time always give the same picture.

use gem_core::bot::Bot;
use gem_core::mate::Mate;
use gem_core::{Delver, Input, Phase, World};
use gem_dungeon::game::{Game, Hands};
use gem_dungeon::{keys, store::Store};
use gem_render::Renderer;
use gem_ui::{Device, Press, Ui};
use std::io::Write;

#[path = "look/mod.rs"]
mod look;
#[path = "capture/scenes.rs"]
mod scenes;
#[path = "capture/room.rs"]
mod room;

struct Args(Vec<String>);
impl Args {
    fn get(&self, k: &str) -> Option<&str> { self.0.iter().position(|a| a == k).and_then(|i| self.0.get(i + 1)).map(|s| s.as_str()) }
    fn num(&self, k: &str, or: f32) -> f32 { self.get(k).and_then(|s| s.parse().ok()).unwrap_or(or) }
    /// Whose shaders. A film's `--from` is a time, and that is a number.
    fn checkout(&self) -> Option<&str> { self.get("--from").filter(|f| f.parse::<f32>().is_err()) }
    fn has(&self, k: &str) -> bool { self.0.iter().any(|a| a == k) }
    fn size(&self) -> (u32, u32) { self.get("--size").unwrap_or("1920x1080").split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap() }
}

/// Where everything is in the room the player stands in, for writing scripts by.
fn told(w: &World) {
    let r = w.floor.room_of(w.player.x, w.player.y);
    println!("seed {} depth {} at {} {} looking {:.2}", w.floor.seed, w.floor.depth, w.player.x, w.player.y, w.player.face);
    for t in w.floor.things.iter().filter(|t| t.room as i32 == r) { println!("{:?} {} {}{}", t.kind, t.x, t.y, if t.on { " on" } else { "" }); }
    for d in w.floor.doors.iter().filter(|d| d.kind == gem_core::map::DoorKind::Crack) { let c = d.center(); println!("hidden door {} {}{}", c.0, c.1, if d.across { " across" } else { "" }); }
    for m in &w.mobs { println!("{:?} {} {}{}", m.kind, m.x, m.y, if m.clad { " clad" } else { "" }); }
}

/// The game as these words ask for it, before anything has been drawn.
fn opened(a: &Args) -> Game {
    let mut game = Game::new(&gem_art::Atlas::load(), a.get("--data").map_or(Store::Nowhere, |d| { std::fs::create_dir_all(d).unwrap(); Store::Folder(d.into()) }));
    game.settings.shake = !a.has("--steady");
    if a.has("--no-music") { game.settings.music = 0.; }
    game.settings.quality = a.num("--quality", 0.) as u32;
    game.settings.sharp = a.num("--sharp", 0.) as u32;
    if a.0.first().is_some_and(|c| c == "lab") {
        let seed = a.num("--seed", 5.) as u32;
        match a.get("--lab-room") {
            // All of a floor as a run would have it, to stand anywhere in.
            Some("floor") => { game.lab(seed); game.world = Some(gem_core::World::lab_on(gem_core::map::Floor::generate(seed, a.num("--depth", 1.) as u32, Default::default()))); told(game.world.as_ref().unwrap()); }
            Some(name) => { game.lab_place(seed, gem_core::scene::Place::named(name).unwrap_or_else(|| panic!("no room called {name}"))); told(game.world.as_ref().unwrap()); }
            None => game.lab(seed),
        }
        // One place over another, with a hole between them.
        if a.has("--two") { game.lab_with(World::lab_two(seed)); }
        if a.has("--breaks") { game.lab_with(World::lab_breaks(seed)); }
        if a.has("--shaft") { game.lab_with(World::lab_shaft(seed)); told(game.world.as_ref().unwrap()); }
        // As if the place lay as deep as that floor: another bed of the hill.
        if let Some(d) = a.get("--depth") { game.world.as_mut().unwrap().floor.depth = d.parse().unwrap(); }
        if let Some(class) = a.get("--delver").and_then(|n| n.parse::<usize>().ok()) {
            game.world.as_mut().unwrap().delver = Delver::ALL[class % Delver::ALL.len()];
        }
    }
    else if !matches!(a.get("--screen"), Some("title" | "resume")) {
        game.hub = a.get("--depth") == Some("0");
        if !game.hub { game.bot = Some(Bot::new(!a.has("--direct"))); }
        game.start(Delver::ALL[a.num("--delver", 0.) as usize % Delver::ALL.len()], Some(a.num("--seed", 7.) as u32));
        let depth = a.num("--depth", 1.) as u32;
        let w = game.world.as_mut().unwrap();
        while w.depth < depth && depth <= 3 { let text = w.checkpoint().replace(&format!("depth={}", w.depth), &format!("depth={}", w.depth + 1)); *w = World::resume(&text).unwrap(); }
        if depth == 4 { w.phase = Phase::Crossroads; w.face_crown(); }
    }
    game
}

struct Studio { gfx: Renderer, game: Game, hud: bool, device: Device, /// The longest picture so far, in milliseconds.
    longest: f32, /// Whether what the world was like goes beside every picture.
    sums: bool, /// Who else goes down, from the second seat on.
    with: Vec<Mate> }
impl Studio {
    fn new(a: &Args) -> Studio {
        let size = a.size();
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
        // Dozen, the only way to the card from inside WSL, does not claim to be all of Vulkan.
        if cfg!(target_os = "linux") { d.flags |= wgpu::InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER; }
        let (w, h, px) = Ui::sheet();
        let mut gfx = pollster::block_on(Renderer::with_atlas(&wgpu::Instance::new(d.with_env()), None, size.0, size.1, (w, h, &px), gem_art::Atlas::load())).expect("a renderer");
        // Never film on a software renderer.
        assert!(gfx.info().contains("NVIDIA") || a.has("--any-gpu"), "not the graphics card: {}", gfx.info());
        gfx.simulate_arms(a.has("--arms"));
        let mut game = opened(a);
        if a.has("--arms") && !a.has("--no-struck") { game.shock = Some(Default::default()); }
        let with: Vec<Mate> = (0..a.num("--with", 0.) as usize).map(|k| Mate::new(k % 2 == 0)).collect();
        if let Some(w) = &mut game.world { for k in 1..=with.len() { w.joins(Delver::ALL[k % Delver::ALL.len()]).expect("a seat that is free"); } }
        Studio { gfx, game, hud: !a.has("--no-hud"), device: Device::Keyboard, longest: 0., sums: false, with }
    }
    /// Plays up to where the picture is wanted.
    fn wait(&mut self, a: &Args) {
        self.gfx.stares = true;
        // The title is up for a moment, and the first thing on it is to go on.
        if a.get("--screen") == Some("resume") { for i in 0..60 { self.frame(1. / 60., Press { accept: i == 40, ..Default::default() }); } }
        for _ in 0..(a.num("--at", 6.) * 60.) as u32 { self.frame(1. / 60., Press::default()); }
        // By the keys anybody would press: the last two are rows of the pause menu.
        let pause = Press { pause: true, ..Default::default() };
        let (open, down) = match a.get("--screen") {
            Some("pause") => (pause, None), Some("handbook") => (pause, Some(3)), Some("options") => (pause, Some(4)),
            Some("satchel") => (Press { inventory: true, ..Default::default() }, None), Some("map") => (pause, Some(2)),
            _ => return,
        };
        let mut press = |p: Press| { self.frame(1. / 60., p); for _ in 0..40 { self.frame(1. / 60., Press::default()); } };
        press(open);
        if let Some(n) = down {
            for _ in 0..n { press(Press { down: true, ..Default::default() }); }
            press(Press { accept: true, ..Default::default() });
        }
    }
    fn save(&mut self, path: &str) {
        let (w, h, px) = self.gfx.read_pixels();
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&px).unwrap();
        if let Some(w) = self.game.world.as_ref().filter(|_| self.sums) { std::fs::write(std::path::Path::new(path).with_extension("txt"), scenes::sums(w)).unwrap(); }
    }
    /// Returns how long it took, and how much of that was the game's: the rest is the renderer's. Milliseconds.
    fn frame(&mut self, dt: f32, press: Press) -> (f32, f32) {
        if let Some(w) = self.game.world.as_mut().filter(|_| !self.with.is_empty()) {
            self.game.others = self.with.iter_mut().enumerate().map(|(k, b)| w.by(k + 1, |w| if w.player.stands() { b.play(w) } else { Input::default() })).collect();
        }
        self.play(dt, press, Input::default())
    }
    fn play(&mut self, dt: f32, press: Press, input: Input) -> (f32, f32) {
        self.play_from(dt, press, input, (0., 0.))
    }
    fn play_from(&mut self, dt: f32, press: Press, input: Input, look: (f32, f32)) -> (f32, f32) {
        let start = std::time::Instant::now();
        let ui = self.gfx.ui_size(self.game.settings.ui_scale);
        self.game.ui.drawn = self.gfx.drawn();
        let g = &self.gfx;
        let was = self.game.world.as_ref().map(|w| w.floor.place);
        self.game.frame(dt, &Hands { input, look, press, device: self.device, ui, to_ui: &|x, y, h| g.to_ui(x, y, h), key_name: &keys::name });
        if !self.hud { self.game.out.quads.clear(); }
        let game = start.elapsed().as_secs_f32() * 1000.;
        (self.gfx.lens, self.gfx.shown) = (self.game.lens(), self.game.shown());
        self.game.draws(&mut self.gfx, dt).expect("a frame");
        let all = start.elapsed().as_secs_f32() * 1000.;
        self.longest = self.longest.max(all);
        // The first picture of another place is the longest there is.
        if let Some(w) = self.game.world.as_ref().filter(|w| was.is_some_and(|p| p != w.floor.place)) { println!("floor {} in {all:.1} ms, {game:.1} of them the game's", w.depth); }
        (all, game)
    }
}

/// A film in the making: the picture goes to ffmpeg, and the sound of the same frames is put under it at the end. Nothing is
/// played.
struct Reel { out: std::path::PathBuf, ff: std::process::Child, mic: gem_audio::Recorder, heard: Vec<f32>, fps: f32 }
impl Reel {
    fn new(s: &mut Studio, out: &str, fps: f32) -> Reel {
        let (w, h, _) = s.gfx.read_pixels();
        let out = std::path::PathBuf::from(out);
        if let Some(d) = out.parent() { std::fs::create_dir_all(d).unwrap(); }
        let ff = std::process::Command::new("ffmpeg").args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-", "-c:v", "h264_nvenc", "-preset", "p6", "-cq", "19", "-pix_fmt", "yuv420p"])
            .arg(out.with_extension("silent.mp4")).stdin(std::process::Stdio::piped()).spawn().expect("ffmpeg");
        Reel { out, ff, mic: gem_audio::Recorder::new(48000, 1), heard: vec![], fps }
    }
    fn take(&mut self, s: &mut Studio) {
        if let Some((k, t)) = s.gfx.pour() { self.mic.pour(k, t); }
        let g = &s.game;
        self.mic.speech(g.speech());
        self.mic.frame(g.world.as_ref(), g.shown_view(), &g.events, g.paused, 0.8, g.settings.music, 1. / self.fps, &mut self.heard);
        self.ff.stdin.as_mut().unwrap().write_all(&s.gfx.read_pixels().2).unwrap();
    }
    fn cut(mut self) {
        let (silent, sound) = (self.out.with_extension("silent.mp4"), self.out.with_extension("f32"));
        drop(self.ff.stdin.take());
        assert!(self.ff.wait().unwrap().success());
        std::fs::write(&sound, self.heard.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        let mut ff = std::process::Command::new("ffmpeg").args(["-y", "-v", "error", "-i"]).arg(&silent).args(["-f", "f32le", "-ar", "48000", "-ac", "2", "-i"]).arg(&sound)
            .args(["-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest", "-movflags", "+faststart"]).arg(&self.out).spawn().expect("ffmpeg");
        assert!(ff.wait().unwrap().success());
        for f in [silent, sound] { let _ = std::fs::remove_file(f); }
    }
}

/// The first real floor from a seed on with an alcove behind bars of a stuff, nobody in it, seen from where both the bars and
/// their pan are in view.
fn caged(seed: u32, of: gem_matter::Stuff) -> World {
    use gem_core::map::{Floor, Options, SOLID, ThingKind};
    for (s, depth) in (seed..seed + 200).flat_map(|s| (1..=3).map(move |d| (s, d))) {
        let mut w = World::lab_on(Floor::generate(s, depth, Options::default()));
        let (f, find) = (&w.floor, |k| w.floor.things.iter().find(|t| t.kind == k));
        let (Some(b), Some(p)) = (find(ThingKind::Bars).filter(|b| gem_core::cages::stuff(b) == of), find(ThingKind::Scale)) else { continue };
        let (o, mut best) = (b.out(), None::<(f32, f32, f32)>);
        for i in (0..f.tiles.len()).filter(|i| f.tiles[*i].open() && f.flags[*i] & SOLID == 0 && f.room_at[*i] as usize == b.room) {
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let (far, near) = ((b.x - x).hypot(b.y - y), (p.x - x).hypot(p.y - y));
            let apart = ((p.y - y).atan2(p.x - x) - (b.y - y).atan2(b.x - x)).cos();
            if !(2.5..5.).contains(&far) || near < 1.5 || apart < 0.85 || !gem_core::nav::clear(f, x, y, b.x + o.0 * 0.6, b.y + o.1 * 0.6, false) || !gem_core::nav::clear(f, x, y, p.x, p.y, false) { continue; }
            // As straight in front of them as may be.
            let score = ((x - b.x) * o.0 + (y - b.y) * o.1) / far;
            if best.is_none_or(|q| score > q.2) { best = Some((x, y, score)); }
        }
        let Some((x, y, _)) = best else { continue };
        let face = (b.y - y).atan2(b.x - x);
        w.mobs.clear();
        let q = &mut w.player;
        (q.x, q.y, q.px, q.py, q.face) = (x, y, x, y, face);
        return w;
    }
    panic!("no bars of {of:?} from {seed} on")
}

/// The first real room from a seed on with long joists and nobody in it, one of them hewn or burnt there, seen from a little way off.
fn joisted(seed: u32, left: f32, burnt: f32) -> World {
    use gem_core::beams::Beams;
    use gem_core::map::{Floor, Options, SOLID};
    let tile = gem_core::paving::TILE as f32;
    for s in seed..seed + 60 { for depth in 1..=2 {
        let mut w = World::lab_on(Floor::generate(s, depth, Options::default()));
        w.mobs.clear();
        for r in 0..w.floor.rooms.len() { let all = Beams::of(&w.floor, r); for (k, q) in all.spars.iter().enumerate() {
            if q.of != gem_matter::Stuff::Wood || q.bears.len() < 5 || q.to - q.from < 4 * gem_core::paving::TILE { continue; }
            // In the middle of the room, and with nothing under it that hides it.
            let (m, mid, line) = (&w.floor.rooms[r], (q.from + q.to) / 2, q.at as f32 / tile);
            let (from, to) = if q.along == 0 { (m.y, m.y + m.h) } else { (m.x, m.x + m.w) };
            if line < from as f32 + 3.5 || line > to as f32 - 3.5 || all.over(if q.along == 0 { mid } else { q.at }, if q.along == 0 { q.at } else { mid }).is_none_or(|o| o.0 != k) { continue; }
            let along = |by: f32| { let mut p = [0.; 2]; (p[q.along], p[1 - q.along]) = ((q.from + q.to) as f32 / 2. / tile, q.at as f32 / tile + by); (p[0], p[1]) };
            let (x, y) = along(0.);
            let Some((a, b)) = [3.2, -3.2, 2.6, -2.6].map(along).into_iter().find(|p| w.floor.room_of(p.0, p.1) == r as i32 && w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0 && gem_core::nav::clear(&w.floor, p.0, p.1, x, y, false)) else { continue };
            if w.beam_over(x, y).is_none() { continue; }
            if burnt > 0. { for b in &mut w.building.beams { for o in b.spars.iter_mut().filter(|o| (o.along, o.at, o.from) == (q.along, q.at, q.from)) { (o.left, o.burnt) = (left + 1e-4, burnt); } } w.beam_worn(x, y, 1e-3); }
            else { w.beam_worn(x, y, 1. / left - 1.); }
            let p = &mut w.player;
            (p.x, p.y, p.px, p.py, p.face) = (a, b, a, b, (y - b).atan2(x - a));
            return w;
        } }
    } }
    panic!("no long joist from {seed} on")
}

/// The first run from a seed on that has the two who talk on its first floor, seen from beside them, where neither looks.
fn talkers(seed: u32) -> World {
    for s in seed..seed + 60 {
        let mut w = World::new(s, Delver::ALL[0]);
        let at: Vec<(f32, f32)> = w.mobs.iter().filter(|m| w.paired(m)).map(|m| (m.x, m.y)).collect();
        let [a, b] = at[..] else { continue };
        let (mid, along) = (((a.0 + b.0) / 2., (a.1 + b.1) / 2.), (b.1 - a.1).atan2(b.0 - a.0));
        let free = |x: f32, y: f32| { let f = &w.floor; f.flags[f.idx(x, y)] & gem_core::map::SOLID == 0 && [a, b].iter().all(|m| gem_core::nav::clear(f, x, y, m.0, m.1, false)) };
        let turns = [1., -1.].map(|k| along + k * std::f32::consts::FRAC_PI_2);
        let Some((x, y)) = [4.2, 3.6, 3.].iter().flat_map(|r| turns.map(|t| (mid.0 + t.cos() * r, mid.1 + t.sin() * r))).find(|p| free(p.0, p.1)) else { continue };
        w.phase = Phase::Play;
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py, p.face) = (x, y, x, y, (mid.1 - y).atan2(mid.0 - x));
        return w;
    }
    panic!("nobody talks on a first floor from {seed} on")
}

fn ready_shield(world: &mut gem_core::World, left: bool) {
    use gem_core::wield::Hand;
    let hand = if left { Hand::Left } else { Hand::Right };
    if world.player.gear.shield_in(hand).is_none() { world.lab_shield(None); }
    let said = world.ready_shield_in(hand);
    assert!(said.is_empty(), "{said}");
}

/// Does what a line of words says in the lab, and takes pictures of it.
///
///     at X Y | to X Y (look there) | pitch P | bridge west|below | wait S | hit | strike (and no longer than the blow itself) | charge S | guard-for S | draw (the pistol) | shoot | jump | low | jumpkick | kick | offhand | offhand-draw S | use | hold [awake] (the guards stand still from here on; awake, with what they hold up) | free
///     gear DULL [plates] [crack] (0 to 1 of every edge gone, a suit on, the glass gone) | wield Sword|Spear|Axe|Bow|Staff|.. | roll SEED DEPTH (reforge the weapon in hand) | heavy S | bench N (one armory action) | counterweight
///     shield [guards] (up, in the player's left hand and the lantern down; or in every guard's) | snap (the blade in hand is notched from end to end, and goes at the next knock on iron)
///     found WSword FROM TO X Y (a weapon on the floor there, or that much of its length, 0 to 1; `use` takes it up; Wallbow and Sinker too) | uses N (what hangs in that place of the belt) | lay (what is held, or worn, is laid down) | lay WEAPON (set the named weapon down) | strap WEAPON (bring it to its mount) | stow WEAPON (put the held weapon on its mount)
///     fells DX DY [PITCH] (the same on whoever is nearest, from so far beside them, wherever they have got to)
///     strikes X Y to-X to-Y [PITCH] | kicks .. (the player's own blow, as from there, while they look on from where they stand)
///     wound Bleed|Chill|Burn|Arm|Leg HOW (0 to 1)
///     asks SEED Hands|Legs|Skin|Blood STUFF (what the floor after a rest asks of whoever took that)
///     slab [STUFF STUFF STUFF]
///     limb Hands|Legs|Skin|Blood STUFF HOW (0 to 1) [HEAT (to 200) [SECONDS BRITTLE]]
///     edge Bone|Stone|Gem|Oil|Bile|.. (bound to the blade in hand, or what it is wet with) | store Bone N (to bind) | power Set|Draw|Mend (worked; wait a moment after)
///     walk X Y S (on foot, that way over the floor, for S seconds) | run X Y S (the same at a run) | crumbs X Y (what lies at the foot of the wall there, untouched, is real)
///     unique Leech|Rod|Pick|Lodger|Glass FULL (in the right hand, so full from 0 to 1)
///     quality N (0: it chooses for itself; 1 the finest .. 3 the coarsest step)
///     sharp N (0: it chooses for itself; 1 every pixel of the picture, 2 half as many each way, 3 a third, 4 as coarse as the art)
///     gas Damp X Y MUCH [EACH] (tilefuls let out into the air, so much to a tile)
///     guard X Y [clad] [strike-at X Y] | beast Warden X Y (any kind) | till Kneel (until one of them does that, for 20 s at most) | asleep (all of them) | rubble X Y | clear (nobody) | strip LegL,ArmR,.. | pour Water X Y [MUCH] | spring X Y MUCH (water wells up there from now on, so many full cells a second) | sink X Y W H DEEP (that much of the floor lies so much lower) | jar Venom X Y (Balm, Void) | made SEED still (on a real floor from here on, in the first such room) | coat (poison on the blade) | ill N [me] (so much poison in everybody who can have it, 0 to 1, or in you) | light X Y | wisp X Y (cold: what is wet under it freezes) | blade (fire on it) | pond X Y (standing water, three tiles across) | ether (no powder, a full purse)
///     known (every room is on the map) | door SEED Timber (on a real floor from here on, before a door of that biome) | bomb X Y | pillar X Y | give X Y (that pillar goes) | gives N (so many ahead, the nearest first) | cap X Y (full of spores) | weak SEED (on a real floor from here on, with nobody in it, before its first cracked wall) | hall SEED Library|Court|.. (a real floor from here on, just inside its first room of that purpose or shape)
///     walls Stone 1 (the lab's room from here on, with a wall of that biome so many tiles thick across it, at x 7) | blocks X Y FROM TO (out of that tile of it, between two heights)
///     cage SEED Iron|Wood|Ice (on a real floor from here on, before an alcove behind bars of that; says where they and the pan are)
///     joist SEED LEFT BURNT (on a real floor from here on, under a joist of which so much is left where it is thinnest, 0 to 1, and so much went up in flames; what is too little breaks)
///     thin SEED (on a real floor from here on, before its first thin ground)
///     stain Brittle|Frost|Char|Rust|Eaten 0.8 (everybody, and furniture nearer than three tiles, as if that had been done to them)
///     thing KIND X Y [FACE] (Crate, Barrel, Table, Brazier, Statue, Urn, Dart, Ward, Font, Sac, Bomb, Spikes or Banner. FACE is in radians, 0 east and π/2 south.)
///     soak Water|Oil|Blood|Bile X Y [H] (what stands there, up to that height) | dry X Y [H] | freeze X Y [H] | leaf X Y (a door that stands by itself)
///     secret SEED hollow|flame|Slip|ice|iron|crystal|gold|Statue|Pillar|Crate|Barrel|Charred|Bled|Disarmed|Eaten|Dug (on a real floor from here on, before the first of those) | odd SEED evening|mousehole|bakery|snore|cupboard|lake|kitchen|supper|queue|brittle|cloud|exchange|tabletop (the same with one of those, finished or not) | stand F S (F forward and S to the right of where one stands)
///     writing SEED DEPTH (before the first writing on that floor) | speak STUFF (before the smith, after that ended somebody); `use` for the words
///     house N (the place above from here on, and the house there with N stuffs known)
///     crown SEED (the Crown Chamber from here on) | last (one more blow is the end of anybody) | unhang Heart,ArmL,.. (what the Crown wears over that is shot off)
///     open (the nearest gate, in a room that has one) | hollow X Y R (the floor goes down there) | lamp X Y WX WY (and the cleat on a wall that holds it) | post X Y | boards X Y | plate X Y [bell|blade|pipe] (with a bow, or a lamp over it, or a bell, or a blade on a beam)
///     loads Bomb|Bile|Stone (what every wall bow has in it)
///     works SEED Grate|Hatch|Cart (on a real floor from here on, a few steps from the first of those) | lets (the nearest of them goes, as by hand)
///     roll NAME (films from here on) | rest (stops filming, for setting up; `roll` goes on with the same film)
///     hem SEED DEPTH Moss Bone (on a real floor from here on, before the broadest border of those two that it has)
///     move X Y to X Y P S (walks and turns there in S seconds, P the pitch) | panel [off] | lens Stuff|Zone|Heat|Bonds|Worn|Hangs|Carries|Wet|Owner|Load|Off | shot NAME | plan NAME (the live room as SVG)
///     cost N [1] (what a picture from here costs the card and the processor, over N readings; with 1, all of them one by one)
///     page Paint|SetDown|Harm|Why|Bank|Scene|Cost [ROW TO] (the workbench, and one row of it turned to this; an underscore is a space) | do (what the page does, where you look) | back | stop | go (the lab's clock) | bring (the scene last kept, out of its line of text)
///     slow (the clock runs 4 times slower, then 16, then as in life)
///     first SEED (the first floor of a first descent, before the plates that lie there)
///     device Keyboard|Pad (what the prompts speak of) | use | press up|down|left|right|accept|back|bag|pause (in a menu)
///     ground Moss N (from here on in the Nth plain room of that biome, off real floors) | chunk SEED DEPTH ROOM, or X0 Y0 X1 Y1 (that much of a real floor and nothing else; tiles, the last one in) | landing SEED DEPTH (the landing over that floor)
///     show Warden|Table|.. (alone in the Assay Room, before you; an underscore is a space) | bank Iron edge 9 (that number of the bank, in this lab only)
///     gems N (that many in the purse: a Warden on its rounds knocks once for each, 2.2 s later)
///     glade|grove|above SEED [DIVES] [breaks] (a clearing, the same with trees, the whole land; after so many times below, when the light blinds for a moment) | wood SEED N (the clearing with N trees in rows, every look of every kind) | trees N (how many grains all trees in sight may come to; 0 as always) | sky HOUR CLOUD RAIN SNOW MIST WIND WARM (from here on) | night Quiet|Falling|Red|Lights|Lanterns | lies SOAKED SNOW | thaw SOAKED SNOW ONCE (so deep now, and so deep it was) | year Y (0 the middle of spring, 1 summer, 2 autumn, 3 winter) | warms X Y R (ground that is warm from below) | bolt X Y | chip X Y (a blow on the thing nearest to there) | fell X Y A (the tree nearest to there, that way)
///     dark (every light there is goes out, the lantern too)
///     pair SEED (on a real first floor from here on, beside the two who talk) | line N (until somebody is in the middle of the Nth line from now, for 90 s at most)
///     goods gem|key|charges|NUMBER X Y H (a loose thing let go that high over the floor; a number is that item)
///     belt ITEM... (put these items in the belt) | slot N (use the numbered belt slot through play) | hearts N | wet HOW (0 to 1, the player) | cut N LEFT (a suit of the Nth cut of the counter, so much of it left; 0 is plain iron)
///     breaks (open the real generated floor in a linked run) | bore X Y (excavate the next depth of a shaft) | bore-point X Y DEPTH (cut its exposed rock at this point)
///     fine-bore [COLUMNS] (stage a generated natural roof and clear this many columns across its mouth)
///     yard-bore [open] (show the exposed courtyard pit before or after cutting into the roof below)
///     raise X Y H (that tile of ground is so high: to look down from) | rots X Y SHARE (the roof there bears that share of what it did) | leans X Y BY (it falls to the east, so much a tile)
///     moor X Y A (a boulder that falls upwards, on two chains) | unchain N | piece Boulder X Y H (any figure, as a piece let go of there) | seam X Y N A (an ore, by its number) | star X Y (one comes down there) | hour H (so late, and it goes on)
///     friend Robber X Y TOX TOY [Axe] (somebody else who goes down, there and looking there, with that in hand) | bid N walk X Y S | bid N run X Y S | bid N look X Y | bid N lay WEAPON | bid N charge|guard SECONDS | bid N hit|kick|lamp|still|falls|rises|plates|drink|use|shield-left|shield-right (what the Nth of them does; the first is 1)
///     eyes film|mist|rime|sting|grit|soot|blood|bile|after|lids MUCH (so much of it in the player's eyes from now on, 0 to 1) | eyes (prints what is in them); a shot shows no blink before `eyes lids` was said
///     set calm|flashes|contrast|captions|marks|eyes [off]
///     court-socket on|off (crystal in its socket) | court-signs (enter the plane with example invitations) | court-save (write the current courtyard fixture) | plane-look YAW PITCH (turn in the plane) | court-arrival (a delver takes shape at a free courtyard stone)
fn lab(s: &mut Studio, dir: &str, text: &str) {
    use gem_core::Mode;
    std::fs::create_dir_all(dir).unwrap();
    let mut held = false;
    let mut awake = false;
    let mut keep_hearts = true;
    let mut lids = false;
    let mut kept = String::new();
    let (mut reel, mut rolling): (Option<Reel>, bool) = (None, false);
    for line in text.lines().filter(|l| !l.starts_with('#')).flat_map(|l| l.split(';')) {
        let w: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| w.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or_else(|| panic!("a number, in {line:?}"));
        let n_or = |i: usize, default| w.get(i).map_or(default, |_| n(i));
        let stuff = |i: usize| *gem_matter::Stuff::ALL.iter().find(|s| format!("{s:?}") == w[i]).unwrap_or_else(|| panic!("no stuff called {}", w[i]));
        let weapon = |i: usize| *gem_core::Weapon::ALL.iter().find(|a| **a != gem_core::Weapon::Found && format!("{a:?}") == w[i]).expect("a weapon");
        let (mut secs, mut input, mut going, mut mode) = (0., Input::default(), None, None::<String>);
        let (mut lines, mut last) = (0, String::new());
        let mut combat_bid = None;
        let world = s.game.world.as_mut().unwrap();
        match *w.first().unwrap_or(&"") {
            "" => {}
            "at" => world.lab_stand(n(1), n(2)),
            "to" => s.game.view.yaw = (n(2) - world.player.y).atan2(n(1) - world.player.x),
            "pitch" => s.game.view.pitch = n(1),
            "bridge" => {
                assert!(world.floor.is_land(), "a bridge view needs the land");
                let cut = gem_core::ravine::Cut::new(world.seed);
                let (x, y) = cut.run[2];
                let (px, py) = match w.get(1).copied() {
                    Some("west") => (x - 2.6, y - 0.4),
                    Some("below") => cut.run[3],
                    _ => panic!("bridge west or bridge below"),
                };
                world.lab_stand(px, py);
                s.game.view.yaw = (y - py).atan2(x - px);
                s.game.view.pitch = (cut.high - world.player.z - gem_core::tuning::EYE_H).atan2((x - px).hypot(y - py));
                println!("bridge at {x},{y}, west/below view at {px},{py}");
            }
            "wait" => secs = n(1),
            "stride" => {
                (input.mx, input.my, secs) = (n(1), n(2), n(3));
                input.sprint = w.contains(&"run");
                input.low = w.contains(&"low");
                input.jump = w.contains(&"jump");
                input.kick = w.contains(&"kick");
            }
            "belt" => {
                world.player.items = w[1..].iter().map(|name| *gem_core::Item::ALL.iter().find(|i| format!("{i:?}") == *name).expect("a belt item")).collect();
                world.player.gaps = 0;
            }
            "slot" => { input.slot = n(1) as u8; secs = 0.02; }
            "hearts" => { keep_hearts = false; world.player.lives = (n(1) as i32).clamp(1, world.player.max_lives); }
            "wet" => world.lab_wet(n(1)),
            "cut" => world.lab_cut(n(1) as u8, n(2)),

            // One click and nothing held: the next one goes on from it.
            "click" => (secs, input.attack) = (gem_core::tuning::DT, true),
            "hit" => (secs, input.attack) = (0.9, true),
            "strike" => (secs, input.attack) = (0.3, true),
            "charge" => (secs, input.attack, input.combat) = (n(1), true, true),
            "guard-for" => (secs, input.combat) = (n(1), true),
            "kick" => (secs, input.kick) = (0.6, true),
            "jump" => (secs, input.jump) = (n_or(1, 0.1), true),
            "low" => (secs, input.low) = (n_or(1, 0.18), true),
            "jumpkick" => (secs, input.jump, input.kick) = (n_or(1, 0.13), true, true),
            "offhand" => (secs, input.offhand) = (0.6, true),
            "offhand-draw" => (secs, input.offhand, input.offhand_draw) = (n(1), true, true),
            "fells" => {
                let up = world.mobs.iter().filter(|m| m.fightable()).map(|m| (m.x, m.y)).min_by(|a, b| { let d = |p: &(f32, f32)| (p.0 - world.player.x).hypot(p.1 - world.player.y); d(a).total_cmp(&d(b)) });
                if let Some((x, y)) = up { world.lab_strikes((x + n(1), y + n(2)), (x, y), if w.len() > 3 { n(3) } else { -0.2 }, false); }
                secs = 0.017;
            }
            "strikes" | "kicks" => { world.lab_strikes((n(1), n(2)), (n(3), n(4)), if w.len() > 5 { n(5) } else { -0.2 }, w[0] == "kicks"); secs = 0.017; }
            "walk" => (secs, input.mx, input.my) = (n(3), n(1), n(2)),
            "run" => (secs, input.mx, input.my, input.sprint) = (n(3), n(1), n(2), true),
            "use" => (secs, input.use_) = (0.017, true),
            "uses" => (secs, input.slot) = (0.017, n(1) as u8),
            // What hangs in that place of the belt, thrown or laid down. `has Bomb Snare` fills it first.
            "satchel" => (secs, input.bag) = (0.017, true),
            "toss" => (secs, input.slot, input.toss) = (0.017, n(1) as u8, true),
            "has" => world.player.items = w[1..].iter().map(|n| *gem_core::Item::ALL.iter().find(|i| format!("{i:?}") == *n).unwrap_or_else(|| panic!("no item called {n}"))).collect(),
            "raise" => s.game.ui.raised = w.get(1).and_then(|v| v.parse::<usize>().ok()).map(|v| v - 1),
            "draw" => { world.equip(gem_core::Weapon::Pistol); secs = 0.8; }
            "shoot" => (secs, input.attack) = (1.3, true),
            "hold" => (held, awake) = (true, w.get(1) == Some(&"awake")),
            "free" => held = false,
            "crumbs" => world.lab_crumbs(n(1), n(2)),
            "guard" => {
                let id = world.lab_guard(n(1), n(2), w.contains(&"clad"));
                if let Some(i) = w.iter().position(|&word| word == "strike-at") {
                    let mob = world.mobs.iter_mut().find(|mob| mob.id == id).expect("the guard was just placed");
                    mob.face = (n(i + 2) - mob.y).atan2(n(i + 1) - mob.x);
                    mob.set(Mode::Windup);
                }
            }
            "friend" => {
                let k = world.joins(*gem_core::Delver::ALL.iter().find(|d| format!("{d:?}") == w[1]).unwrap_or_else(|| panic!("nobody called {}", w[1]))).expect("a seat that is free");
                let a = (n(5) - n(3)).atan2(n(4) - n(2));
                world.by(k, |o| {
                    let p = &mut o.player;
                    (p.x, p.y, p.px, p.py, p.face, p.lives) = (n(2), n(3), n(2), n(3), a, 3);
                    if let Some(a) = w.get(6) { p.weapons = gem_core::Weapon::ALL.to_vec(); o.equip(*gem_core::Weapon::ALL.iter().find(|w| format!("{w:?}") == *a).unwrap_or_else(|| panic!("no weapon called {a}"))); }
                });
                s.game.others.resize(k, Input::default());
                s.game.others[k - 1].aim = Some(a);
            }
            "bid" => {
                let k = n(1) as usize;
                let (x, y) = { let p = world.seat(k); (p.x, p.y) };
                let o = &mut s.game.others[k - 1];
                match w[2] {
                    "walk" | "run" => { let a = n(4).atan2(n(3)); (o.mx, o.my, o.sprint, o.aim, secs) = (a.cos(), a.sin(), w[2] == "run", Some(a), n(5)); }
                    "look" => (o.aim, secs) = (Some((n(4) - y).atan2(n(3) - x)), 0.1),
                    "drink" => {
                        world.by(k, |w| { w.player.lives = w.player.max_lives - 1; w.player.items = vec![gem_core::Item::Healing]; w.player.gaps = 0; });
                        (o.slot, secs) = (1, 0.02);
                    }
                    "hit" => o.attack = true,
                    "use" => (o.use_, secs) = (true, gem_core::tuning::DT),
                    "wield-left" => {
                        let weapon = weapon(3);
                        let said = world.by(k, |w| w.equip_in(gem_core::wield::Hand::Left, weapon));
                        assert!(said.is_empty(), "the companion could not wield that weapon: {said}");
                        secs = gem_core::tuning::DT;
                    }
                    "stow" => {
                        let weapon = weapon(3);
                        assert!(world.by(k, |w| w.stow_arm(weapon)), "the companion could not stow that weapon");
                        secs = gem_core::tuning::DT;
                    }
                    "lay" => {
                        let weapon = weapon(3);
                        assert!(world.by(k, |w| w.lay_arm(weapon)), "the companion could not put that weapon down");
                        secs = 0.3;
                    }
                    "charge" | "guard" => { combat_bid = Some((k - 1, w[2] == "charge")); secs = n(3); }
                    "kick" => o.kick = true,
                    "throw-arm" => (o.throw_arm, secs) = (true, gem_core::tuning::DT),
                    "jump" => o.jump = true,
                    "low" => o.low = true,
                    "jumpkick" => { o.jump = true; o.kick = true; }
                    "lamp" => o.lamp = true,
                    "still" => (o.mx, o.my, o.sprint) = (0., 0., false),
                    "falls" => world.by(k, |w| (w.player.lives, w.player.act, w.player.act_t) = (0, gem_core::Act::Dead, 0.)),
                    "rises" => world.raise(k, 1),
                    "plates" => world.by(k, |w| w.lab_gear(0., true, false)),
                    "shield-left" | "shield-right" => { world.by(k, |world| ready_shield(world, w[2] == "shield-left")); secs = 0.6; }
                    o => panic!("nobody can be bid {o}"),
                }
            }
            "beast" => {
                use gem_core::map::MobKind::*;
                let k = gem_core::tries::MOBS.into_iter().find(|k| format!("{k:?}") == w[1]).unwrap_or_else(|| panic!("no beast called {}", w[1]));
                world.lab_beast(k, n(2), n(3));
                // What is small has its own business.
                for m in world.mobs.iter_mut().filter(|m| !matches!(m.kind, Rat | Louse | Stoat | Olm | Chiton)) { m.set(Mode::Chase); m.timer = 60.; }
                // Some are away until something brings them.
                if let Some(m) = world.mobs.last_mut() { m.gone = false; }
            }
            "asleep" => for m in &mut world.mobs { m.set(Mode::Sleep); },
            "rubble" => { world.floor.add_thing(gem_core::map::ThingKind::Rubble, n(1), n(2), 0); world.floor.made_anew(); }
            "stain" => { let at = (world.player.x, world.player.y); assert!(world.lab_stain(w[1], n(2), at), "no stain called {}", w[1]); }
            "soak" | "dry" | "freeze" => {
                use gem_core::soaking::Deed;
                let (deed, k) = match w[0] { "soak" => (Deed::Soak(stuff(1)), 2), "dry" => (Deed::Dry, 1), _ => (Deed::Freeze, 1) };
                let high = if w.len() > k + 2 { n(k + 2) } else { 9. };
                assert!(world.lab_damp(deed, n(k), n(k + 1), 0.7, high) > 0, "nothing stands there: {line:?}");
            }
            "leaf" => world.lab_leaf(n(1), n(2)),
            "thing" => { use gem_core::map::ThingKind::*; let k = [Crate, Barrel, Table, Brazier, Statue, Urn, Dart, Ward, Font, Sac, Bomb, Spikes, Banner].into_iter().find(|k| format!("{k:?}") == w[1]).expect("a thing"); let t = world.floor.add_thing(k, n(2), n(3), 0); t.on = k == Brazier; if w.len() > 4 { t.face = n(4); } let i = t.id; if k == Spikes { world.frame_for(i); } }
            "till" => { mode = Some(w[1].to_string()); secs = 20.; }
            "roll" if w.len() < 3 => { rolling = true; if reel.is_none() { reel = Some(Reel::new(s, &format!("{dir}/{}.mp4", w[1]), 60.)); } }
            "rest" => rolling = false,
            "move" => {
                let (from, view) = ((world.player.x, world.player.y), s.game.view);
                let yaw = (n(5) - n(2)).atan2(n(4) - n(1));
                secs = n(7);
                going = Some((from, (n(1), n(2)), view, (yaw - view.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI, n(6) - view.pitch));
            }
            "clear" => world.mobs.clear(),
            "gear" => world.lab_gear(n(1), w.contains(&"plates"), w.contains(&"crack")),
            "wound" => { let a = gem_core::wounds::Ail::ALL.into_iter().find(|a| format!("{a:?}") == w[1]).unwrap_or_else(|| panic!("no wound called {}", w[1])); world.lab_wound(a, n(2)); secs = 0.02; }
            "slab" => { let (x, y) = (world.player.x + world.player.face.cos() * 1.1, world.player.y + world.player.face.sin() * 1.1); let what: Vec<_> = (1..w.len()).map(stuff).collect(); world.lab_slab(x, y, &what); secs = 0.02; }
            "limb" => { let p = gem_core::limbs::Place::ALL.into_iter().find(|p| format!("{p:?}") == w[1]).unwrap_or_else(|| panic!("no place called {}", w[1])); world.lab_limb(p, stuff(2), n(3)); world.lab_limb_is(p, w.get(4).map_or(0., |v| v.parse().expect("how hot")), w.get(5).map_or(0., |v| v.parse().expect("how brittle"))); secs = 0.02; }
            "roll" if w.len() > 2 => {
                let p = &mut world.player;
                p.loot.put(p.weapon, gem_core::make::Make::roll(w[1].parse().expect("seed"), w[2].parse().expect("depth"), p.weapon));
            }
            "unique" => {
                let one = gem_core::uniques::Unique::ALL.into_iter().find(|u| format!("{u:?}") == w[1]).unwrap_or_else(|| panic!("nothing unique is called {}", w[1]));
                world.lab_unique(one, n(2));
                secs = 0.8;
            }
            "wield" | "wield-left" => {
                let a = weapon(1);
                if !world.player.weapons.contains(&a) { world.player.weapons.push(a); }
                let hand = if w[0] == "wield-left" { gem_core::wield::Hand::Left } else { gem_core::wield::Hand::Right };
                let said = world.equip_in(hand, a);
                assert!(said.is_empty(), "{said}");
                secs = 0.8;
            }
            "heavy" => (secs, input.heavy) = (n(1), true),
            "bench" => (secs, input.bench) = (gem_core::tuning::DT, w[1].parse().unwrap()),
            "counterweight" => world.lab_counterweight(),
            // In the player's hand, or `shield guards`: in everybody's.
            "shield" => if w.get(1) == Some(&"guards") { let of: Vec<u32> = world.mobs.iter().map(|m| m.id).collect(); for id in of { world.lab_shield(Some(id)); } } else { world.lab_shield(None) },
            "shield-left" | "shield-right" => {
                ready_shield(world, w[0] == "shield-left");
                secs = 0.6;
            }
            "torch" => {
                let p = &world.player;
                let x = p.x + 0.5 * p.face.cos();
                let y = p.y + 0.5 * p.face.sin();
                world.floor.add_thing(gem_core::map::ThingKind::Torch, x, y, world.floor.room_of(x, y).max(0) as usize);
                (secs, input.use_) = (gem_core::tuning::DT, true);
            }
            "snap" => world.lab_worn_out(),
            "pick" => world.lab_pick(),
            "found" => { let f = *gem_matter::Figure::ALL.iter().find(|f| format!("{f:?}") == w[1]).expect("a figure"); world.lab_found(f, (n(2), n(3)), n(4), n(5)); }
            "gland" => { let f = *gem_matter::Figure::ALL.iter().find(|f| format!("{f:?}") == w[1]).expect("a figure"); assert!(world.lab_gland(f, n(2), n(3)) > 0, "{f:?} has none"); }
            "strip" => { let of: Vec<_> = gem_matter::Zone::ALL.into_iter().filter(|z| w[1].split(',').any(|n| n == format!("{z:?}"))).collect(); for m in &mut world.mobs { m.strip(&of); } }
            "pour" if w.len() > 4 => world.lab_strew(stuff(1), n(2), n(3), n(4)),
            "pour" => world.lab_pour(stuff(1), n(2), n(3)),
            "spring" => world.lab_spring(n(1), n(2), n(3)),
            "breaks" => world.set_breaks(true),
            "bore" => {
                let tile = world.floor.idx(n(1), n(2));
                assert!(world.breaks(), "enable breaks before digging a bore");
                let open = world.lab_open_ground(tile);
                println!("bore at {},{}: ground {}, open {open}", n(1), n(2), world.floor.bed(tile));
            }
            "fine-bore" => {
                let (ready, tile) = World::lab_fine_bore().expect("a generated natural roof to open");
                *world = ready;
                let (x, y) = ((tile % world.floor.w as usize) as f32, (tile / world.floor.w as usize) as f32);
                let grid = gem_core::land::BORE_GRID;
                let n = n_or(1, 0.) as i32;
                assert!((0..grid).contains(&n));
                world.lab_stand(x + 0.5, y + 0.5);
                let start = (grid - n) / 2;
                for v in start..start + n { for u in start..start + n {
                    assert_eq!(world.lab_bore_point(x + (u as f32 + 0.5) / grid as f32, y + (v as f32 + 0.5) / grid as f32, 0.15), None);
                } }
                (s.game.view.yaw, s.game.view.pitch) = (0., -1.52);
                println!("Fine bore on seed {} at ({x},{y}), {} columns across", world.seed, n);
                if n != 0 { println!("Aperture {:?}", world.floor.shaft_port(tile, false).expect("the bore opens").bounds); }
            }
            "yard-bore" => {
                let (ready, tile, (x, y)) = World::lab_yard_bore().expect("a courtyard pit above a laid roof");
                *world = ready;
                world.mobs.clear();
                let stand = x.floor() + if x.fract() < 0.5 { 0.88 } else { 0.12 };
                world.lab_stand(stand, y);
                if w.get(1) == Some(&"exposed") {
                    let _ = world.lab_laid_bore_strike(x, y);
                    assert!(world.floor.shaft_port(tile, false).is_none());
                    assert!(world.exposed_bore_roofs().any(|(i, _)| i == tile));
                } else if w.get(1) == Some(&"open") {
                    for _ in 0..24 {
                        let _ = world.lab_laid_bore_strike(x, y);
                        if world.floor.shaft_port(tile, false).is_some() { break; }
                    }
                    println!("Courtyard aperture {:?}", world.floor.shaft_port(tile, false).expect("only part of the roof opens").bounds);
                }
                (s.game.view.yaw, s.game.view.pitch) = (0.0f32.atan2(x - stand), -1.27);
                println!("Courtyard bore on seed {} at ({x},{y})", world.seed);
            }
            "bore-point" => {
                let (x, y) = (n(1), n(2));
                assert_eq!(world.lab_bore_point(x, y, n(3)), None);
                println!("bore point at {x},{y}: ground {}", world.floor.bare_at(x, y));
            }
            "sink" => world.lab_pit(n(1) as i32, n(2) as i32, n(3) as i32, n(4) as i32, n(5)),
            "gas" => world.lab_gas(stuff(1), n(2), n(3), n(4), if w.len() > 5 { n(5) } else { 1. }),
            "light" => world.lab_light(n(1), n(2)),
            "made" => { *world = gem_core::World::lab_room(n(1) as u32, gem_core::made::Made::named(w[2]).expect("a room made of something")); s.game.view.yaw = world.player.face; }
            "jar" => { world.lab_jar(stuff(1), n(2), n(3)); }
            "coat" => world.lab_coat(),
            "ill" => if w.get(2) == Some(&"me") { world.lab_ill_me(n(1)); } else { world.lab_ill(n(1)); },
            "bomb" => world.lab_bomb(n(1), n(2)),
            "goods" => {
                use gem_core::map::ThingKind::*;
                let (kind, k) = match w[1] { "gem" => (Gem, 0), "key" => (Key, 0), "charges" => (Charges, 2), v => (Drop, v.parse().unwrap_or_else(|_| panic!("goods gem|key|charges|NUMBER X Y H, in {line:?}"))) };
                let i = world.lab_goods(kind, n(2), n(3), n(4), gem_matter::V::default());
                if k > 0 { world.floor.things[i].n = k; }
            }
            "pillar" => { world.lab_pillar(n(1), n(2)); }
            "moor" => { world.moor(n(1), n(2), n(3)); }
            "star" => world.lab_star(n(1), n(2)),
            "unchain" => world.lab_unchain(n(1) as usize),
            "piece" => { let f = *gem_matter::Figure::ALL.iter().find(|f| format!("{f:?}") == w[1]).unwrap_or_else(|| panic!("no figure called {}", w[1])); world.lab_piece(f, n(2), n(3), n(4)); }
            "seam" => { let k = world.floor.add_thing(gem_core::map::ThingKind::Ore, n(1), n(2), 0).id; (world.floor.things[k].n, world.floor.things[k].face) = (n(3) as i32, n(4)); }
            "give" => { let (x, y) = (n(1), n(2)); let i = world.floor.things.iter().position(|t| !t.gone && gem_core::map::holds_roof(t.kind) && (t.x - x).hypot(t.y - y) < 0.6).expect("a pillar there"); world.lab_give(i); }
            // So many of what holds this room's roof, the nearest ahead of the player first.
            "gives" => {
                let (x, y, yaw) = (world.player.x, world.player.y, s.game.view.yaw);
                let room = world.floor.room_of(x, y);
                let mut all: Vec<(f32, usize)> = world.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && gem_core::map::holds_roof(t.kind) && world.floor.room_of(t.x, t.y) == room && (t.x - x) * yaw.cos() + (t.y - y) * yaw.sin() > 1.).map(|(i, t)| ((t.x - x).hypot(t.y - y), i)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, i) in all.into_iter().take(n(1) as usize) { world.lab_give(i); }
            }
            "cap" => { world.lab_cap(n(1), n(2)); }
            "open" => { let (x, y) = (world.player.x, world.player.y); let i = world.floor.things.iter().filter(|t| t.kind == gem_core::map::ThingKind::Sluice).min_by(|a, b| (a.x - x).hypot(a.y - y).total_cmp(&(b.x - x).hypot(b.y - y))).expect("a gate").id; world.lab_open(i); }
            "undeck" => world.lab_undeck(n(1), n(2)),
            "hollow" => world.lab_hollow(n(1), n(2), n(3) as i32),
            "lamp" if w.len() > 2 => { world.lab_lamp((n(1), n(2)), (n(3), n(4))); }
            "post" => { world.lab_rest(gem_core::map::ThingKind::Post, n(1), n(2)); }
            "boards" => { world.lab_rest(gem_core::map::ThingKind::Boards, n(1), n(2)); }
            "plate" => { let i = world.floor.add_thing(gem_core::map::ThingKind::Dart, n(1), n(2), 0).id; assert!(match w.get(3) { Some(&"bell") => world.chime_for(i), Some(&"blade") => world.blade_for(i), Some(&"pipe") => world.pipe_for(i, gem_matter::Stuff::Oil), _ => world.machine_for(i) }, "no wall for that"); }
            "loads" => { let v = match w[1] { "Bomb" => gem_core::casts::POWDER, "Bile" => gem_core::casts::BILE, _ => gem_core::casts::STONE }; for t in world.floor.things.iter_mut().filter(|t| t.kind == gem_core::map::ThingKind::Wallbow) { t.v = v; } }
            "works" => { let kind = match w[2] { "Grate" => gem_core::map::ThingKind::Grate, "Hatch" => gem_core::map::ThingKind::Hatch, _ => gem_core::map::ThingKind::Cart }; *world = gem_core::World::lab_with(n(1) as u32, kind).0; s.game.view.yaw = world.player.face; }
            "lets" => {
                use gem_core::map::ThingKind::*;
                let (x, y) = (world.player.x, world.player.y);
                let far = |t: &gem_core::map::Thing| (t.x - x).hypot(t.y - y);
                let f = &world.floor.things;
                let by = |t: &&gem_core::map::Thing| !t.gone && (t.kind == Cart || t.kind == Cleat && world.grate_at(t.id).is_some() || t.kind == Lever && world.pull_ends(t.id).is_some_and(|e| f[e].kind == Hatch));
                let i = f.iter().filter(by).min_by(|a, b| far(a).total_cmp(&far(b))).expect("something to let go").id;
                world.lab_use(i);
            }
            "door" => { let b = [gem_core::map::Biome::Timber, gem_core::map::Biome::Stone, gem_core::map::Biome::Moss, gem_core::map::Biome::Cistern, gem_core::map::Biome::Ember, gem_core::map::Biome::Bone]; *world = gem_core::World::lab_door(n(1) as u32, *b.iter().find(|b| format!("{b:?}") == w[2]).expect("a biome")); s.game.view.yaw = world.player.face; }
            // An old hand, who has found out all there is.
            "learnt" => s.game.records.learnt = gem_core::learn::Learnt::everything(),
            "known" => for r in &mut world.floor.rooms { r.visited = true; },
            "walls" => { use gem_core::map::Biome::*; let b = [Timber, Stone, Moss, Cistern, Ember, Bone].into_iter().find(|b| format!("{b:?}") == w[1]).expect("a biome"); *world = gem_core::World::lab_walls(5, b, n(2) as i32); s.game.view.yaw = world.player.face; }
            "blocks" => world.lab_blocks_out(n(1) as i32, n(2) as i32, n(3), n(4)),
            "weak" => { *world = gem_core::World::lab_weak(n(1) as u32); s.game.view.yaw = world.player.face; }
            "pair" => { *world = talkers(n(1) as u32); s.game.view.yaw = world.player.face; told(world); }
            "line" => { (lines, secs) = (n(1) as usize, 90.); last = s.game.ears.as_ref().and_then(|e| Some(e.now(world)?.0.text.clone())).unwrap_or_default(); }
            "cage" => { *world = caged(n(1) as u32, stuff(2)); s.game.view.yaw = world.player.face; told(world); }
            "joist" => { *world = joisted(n(1) as u32, n(2), n(3)); s.game.view.yaw = world.player.face; s.game.view.pitch = 0.5; told(world); }
            "thin" => { *world = gem_core::World::lab_ground(n(1) as u32); s.game.view.yaw = world.player.face; told(world); }
            "hall" => { *world = gem_core::World::lab_hall(n(1) as u32, w[2]); s.game.view.yaw = world.player.face; let r = &world.floor.rooms[world.floor.room_of(world.player.x, world.player.y).max(0) as usize]; println!("seed {} depth {} {} ({}x{}), {:?}", world.seed, world.depth, r.name, r.w, r.h, world.floor.site(r.id)); }
            "first" => {
                *world = World::new(n(1) as u32, Delver::ALL[0]);
                world.phase = Phase::Play;
                let at = world.lost.iter().find(|l| l.suit.is_some()).expect("plates on the first floor").at;
                let free = |x: f32, y: f32| { let f = &world.floor; f.room_of(x, y) == f.room_of(at.0, at.1) && f.flags[f.idx(x, y)] & gem_core::map::SOLID == 0 };
                let (x, y) = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.).map(|a| (at.0 + a.cos() * 1.2, at.1 + a.sin() * 1.2)).find(|p| free(p.0, p.1)).expect("somewhere to stand");
                let p = &mut world.player;
                (p.x, p.y, p.px, p.py) = (x, y, x, y);
                (s.game.view.yaw, s.game.view.pitch) = ((at.1 - y).atan2(at.0 - x), -0.75);
                secs = 0.5;
            }
            "secret" => { let (w, at) = gem_core::World::lab_secret(n(1) as u32, w[2]); s.game.view.yaw = w.player.face; println!("{:?} seed {} depth {} in room {}", at, w.seed, w.depth, w.floor.room_of(w.player.x, w.player.y)); *world = w; }
            "hem" => { let b = |i: usize| *gem_core::map::Biome::ALL.iter().find(|b| format!("{b:?}") == w[i]).expect("a biome"); *world = gem_core::World::lab_hem(n(1) as u32, n(2) as u32, b(3), b(4)); s.game.view.yaw = world.player.face; println!("seed {} depth {} at {:.1} {:.1}", world.seed, world.depth, world.player.x, world.player.y); }
            "relic" => world.player.relics.push(*gem_core::Relic::ALL.iter().find(|r| format!("{r:?}") == w[1]).expect("a relic")),
            "odd" => match gem_core::odd::Odd::named(w[2]).ok_or("no such place".to_string()).and_then(|o| gem_core::World::lab_odd(n(1) as u32, o)) {
                Ok((w, at)) => { s.game.view.yaw = w.player.face; println!("{:?} seed {} depth {}", at, w.seed, w.depth); *world = w; }
                Err(e) => { eprintln!("odd: {e}"); std::process::exit(2) }
            },
            "stand" => { let (d, side) = (n(1), n(2)); let p = &mut world.player; let (s, c) = p.face.sin_cos(); (p.x, p.y) = (p.x + c * d - s * side, p.y + s * d + c * side); let at = (p.x, p.y); world.lab_stand(at.0, at.1); }
            "wisp" => { world.lab_wisp(n(1), n(2)); }
            // The yard from here on, with every way out open, and the house as it is with so many stuffs known and every deed done.
            "house" => *world = World::above_as(5, Delver::ALL[0], 7, Default::default(), gem_core::house::Shown { meetings: n(1) as usize, deeds: gem_core::Deed::ALL.to_vec() }),
            // The yard after so many dives. Every third came back, and each of the others was lost to something else.
            "gone" => {
                use gem_core::{home::{Fate, Gone, Home, Last}, hooks::HOOKS};
                use gem_matter::Stuff::*;
                let gone = (0..(n(1) as usize).min(HOOKS)).map(|k| { let by = [Some(Bone), None, Some(Ash), Some(Iron), None, Some(Venom), Some(Stone), None, Some(Bile)][k]; Gone { end: Last { fate: if by.is_some() { Fate::Lost } else { Fate::Out }, depth: 1 + k as u32 % 4, who: Delver::ALL[k % 5] }, by } }).collect();
                *world = World::above_as(5, Delver::ALL[0], 0, Home { gone, ..Default::default() }, Default::default());
                s.game.view.yaw = world.player.face;
            }
            // Before the first writing on that floor, with nobody about; `use` reads it.
            "writing" => {
                let mut on = World::new(n(1) as u32, Delver::ALL[0]);
                if n(2) > 1. { on.lab_asks(n(2) as u32, None); }
                on.mobs.clear();
                let (at, o) = on.floor.things.iter().find(|t| t.kind == gem_core::map::ThingKind::Writing && !t.gone).map(|t| ((t.x, t.y), t.out())).expect("nobody wrote anything there");
                on.lab_stand(at.0 + o.0 * 1.1, at.1 + o.1 * 1.1);
                *world = on;
                s.game.view.yaw = (-o.1).atan2(-o.0);
                world.player.face = s.game.view.yaw;
            }
            // In front of the smith by day, after somebody was ended by that; `use` has him speak of it.
            "speak" => {
                use gem_core::home::{Fate, Gone, Home, Last};
                let end = Last { fate: Fate::Lost, depth: 2, who: Delver::ALL[0] };
                let mut home = Home { last: Some(end), gone: vec![Gone { end, by: Some(stuff(1)) }], ..Default::default() };
                home.folk[0].met = true;
                *world = World::above_as(7, Delver::ALL[0], 7, home, Default::default());
                let (x, y, face) = world.mobs.iter().find(|m| m.kind == gem_core::folk::PEOPLE[0].kind).map(|m| (m.x, m.y, m.face)).expect("the smith is up");
                let at = (0..16).map(|k| face + k as f32 * 0.4).map(|a| (x + a.cos() * 1.3, y + a.sin() * 1.3)).find(|p| { let k = world.floor.idx(p.0, p.1); world.floor.tiles[k].open() && world.floor.flags[k] & gem_core::map::SOLID == 0 }).expect("room to stand");
                world.lab_stand(at.0, at.1);
                s.game.view.yaw = (y - at.1).atan2(x - at.0);
                world.player.face = s.game.view.yaw;
            }
            // The second floor of that seed after a rest where that was taken, and the place on it that asks for it a few steps ahead.
            "asks" => {
                let p = gem_core::limbs::Place::ALL.into_iter().find(|p| format!("{p:?}") == w[2]).unwrap_or_else(|| panic!("no place called {}", w[2]));
                let mut on = World::new(n(1) as u32, Delver::ALL[0]);
                on.lab_limb(p, stuff(3), 1.);
                on.lab_asks(2, Some((p, stuff(3))));
                let of = |k: gem_core::map::ThingKind| on.floor.things.iter().rfind(|t| t.kind == k && !t.gone).map(|t| (t.x, t.y));
                let at = of(gem_core::map::ThingKind::Bars).filter(|_| p == gem_core::limbs::Place::Blood || stuff(3).row().grows.is_none()).or_else(|| of(gem_core::map::ThingKind::Drop)).expect("it asks for nothing");
                let a = (0..16).map(|k| k as f32 * 0.3927).max_by(|a, b| { let far = |a: f32| gem_core::nav::ray(&on.floor, at.0, at.1, a, 2.6); far(*a).total_cmp(&far(*b)) }).unwrap();
                let d = (gem_core::nav::ray(&on.floor, at.0, at.1, a, 2.6) - 0.3).max(0.8);
                on.lab_stand(at.0 + a.cos() * d, at.1 + a.sin() * d);
                *world = on;
                s.game.view.yaw = a + std::f32::consts::PI;
            }
            // The first floor, and in front of the player whoever that stuff ended on it the last time.
            "followed" => {
                use gem_core::{home::{Fate, Gone, Home, Last}, secrets::Tale};
                let by = gem_matter::Stuff::ALL.iter().copied().find(|s| s.row().name.replace(' ', "_") == w[1]);
                let gone = vec![Gone { end: Last { fate: Fate::Lost, depth: 1, who: Delver::ALL[n(2) as usize % 5] }, by }];
                *world = World::above_as(5, Delver::ALL[0], 0, Home { gone, ..Default::default() }, Default::default());
                world.lab_under();
                let at = world.secrets.scenes.iter().find(|s| s.tale == Tale::Followed).expect("they lie on the floor").at;
                let a = (0..16).map(|k| k as f32 * 0.3927).max_by(|a, b| { let far = |a: f32| gem_core::nav::ray(&world.floor, at.0, at.1, a, 2.6); far(*a).total_cmp(&far(*b)) }).unwrap();
                world.lab_stand(at.0 + a.cos() * 2.2, at.1 + a.sin() * 2.2);
                world.player.face = a + std::f32::consts::PI;
                s.game.view.yaw = world.player.face;
            }
            "crown" => { *world = gem_core::World::lab_crown(n(1) as u32, 0); s.game.view.yaw = world.player.face; }
            "unhang" => for z in gem_matter::Zone::ALL.into_iter().filter(|z| w[1].split(',').any(|n| n == format!("{z:?}"))) { world.lab_unhang(z); },
            "laws" => world.lab_laws(),
            "last" => for m in &mut world.mobs { m.hp = 1; },
            "court-socket" => s.game.ui.channel.open = w.get(1) == Some(&"on"),
            "court-save" => {
                assert!(world.on_courtyard());
                let save = world.save_exact();
                assert!(!save.is_empty());
                std::fs::write(format!("{dir}/courtyard-fixture.txt"), save).expect("the courtyard fixture");
            }
            "court-signs" => {
                let c = &mut s.game.ui.channel;
                c.can_visit = true;
                c.can_host = true;
                c.runes = [("Mira", true, 2, false), ("Ilya", false, 0, false), ("Orra", true, 1, false), ("Ilse", true, 3, true), ("Bram", true, 1, true)]
                    .into_iter().enumerate().map(|(i, (name, above, places, knock))| gem_ui::Rune {
                        lobby: i as u64 + 1, owner: i as u64 + 1, name: name.into(), places, above, knock,
                    }).collect();
                s.game.open_channel(true);
            }
            "plane-look" => {
                let (_, view, _, _) = s.game.picture();
                s.play_from(1. / 60., Press::default(), Input::default(), (n(1) - view.yaw, n(2) - view.pitch));
            }
            "court-arrival" => {
                assert!(world.joins_courtyard(1, Delver::ALL[1]), "a clear courtyard stone");
                let p = world.seat(1);
                let event = gem_core::Event::crossed(1, 1, p.x, p.y);
                s.gfx.frame(Some(world), s.game.view, s.game.alpha, 1. / 60., &[event], &s.game.out, &s.game.settings).expect("a frame");
            }
            "outfitter" => {
                *world = World::above(n(1) as u32, Delver::Vagrant);
                s.game.view.yaw = world.player.face;
            }
            "glade" | "grove" | "above" => {
                *world = match w[0] { "glade" => gem_core::World::lab_glade(n(1) as u32, Default::default()), "grove" => gem_core::World::lab_grove(n(1) as u32, Default::default()), _ => gem_core::World::lab_land(n(1) as u32) };
                s.game.view.yaw = world.player.face;
                if w.len() > 2 && w[2] != "breaks" { world.ways.dives = n(2) as u32; }
                if w[0] == "above" && w.contains(&"breaks") {
                    world.set_breaks(true);
                    println!("Openings: {:?}", world.links().holes);
                }
                println!("{} things, begins at {:?}", world.floor.things.len(), world.floor.start);
            }
            "wood" => {
                *world = gem_core::World::lab_wood(n(1) as u32, n(2) as usize);
                s.game.view.yaw = world.player.face;
                for t in world.floor.things.iter().filter(|t| gem_core::green::is_tree(t.kind)) { println!("{:?} {} at {} {}", t.kind, t.v, t.x, t.y); }
            }
            "sky" => world.sky.fix(Some(gem_core::sky::Weather { hour: n(1), cloud: n(2), rain: n(3), snow: n(4), mist: n(5), wind: n(6), warm: n(7) })),
            "warms" => world.sky_warms(n(1), n(2), n(3)),
            "hour" => world.sky.wait_till(n(1)),
            "moon" => world.lab_moon(n(1)),
            "night" => world.sky.night_fixed = Some(*gem_core::nights::Night::ALL.iter().find(|k| format!("{k:?}") == w[1]).expect("Quiet, Falling, Red, Lights or Lanterns")),
            "lies" => world.lab_snow(n(1), n(2), n(2)),
            "ice" => world.lab_ice(n(1)),
            "heave" => { let i = world.floor.idx(n(1), n(2)); world.floor.ground[i] = n(3); world.floor.opened.push(i); }
            "rots" => world.lab_rots(n(1), n(2), n(3)),
            "leans" => world.lab_leans(n(1), n(2), n(3)),
            "thaw" => world.lab_snow(n(1), n(2), n(3)),
            "year" => world.lab_year(n(1)),
            "bolt" => world.lab_bolt(n(1), n(2)),
            "chip" => { let i = world.floor.things.iter().filter(|t| !t.gone && gem_core::props::stance(t).is_some()).min_by(|a, b| { let d = |t: &gem_core::map::Thing| (t.x - n(1)).hypot(t.y - n(2)); d(a).total_cmp(&d(b)) }).expect("a thing").id; world.lab_chip(i); secs = 0.15; }
            "fell" => { let p = (n(1), n(2)); let i = (0..world.floor.things.len()).filter(|i| gem_core::green::is_tree(world.floor.things[*i].kind)).min_by(|a, b| { let d = |i: usize| { let t = &world.floor.things[i]; (t.x - p.0).hypot(t.y - p.1) }; d(*a).total_cmp(&d(*b)) }).expect("a tree"); world.lab_fell(i, n(3)); }
            "dark" => world.lab_dark(),
            "blade" => world.lab_blade(),
            // An edge, or what a blade is wet with; so much of something to bind; and a power, worked.
            "edge" => world.lab_edge(stuff(1)),
            "store" => world.lab_store(stuff(1), n(2) as u16),
            "device" => { s.device = *[Device::Keyboard, Device::Pad].iter().find(|d| format!("{d:?}") == w[1]).expect("a device"); secs = 0.05; }
            "strap" => assert!(world.player.strap(weapon(1)), "the weapon must be carried with a free mount"),
            "stow" => {
                assert!(world.stow_arm(weapon(1)), "the weapon cannot be stowed here");
                secs = gem_core::tuning::DT;
            }
            "lay" if w.len() > 1 => { assert!(world.lay_arm(weapon(1)), "the weapon cannot be laid down here"); secs = 0.3; }
            "lay" => (secs, input.drop_key) = (0.3, true),
            "throw-arm" => (secs, input.throw_arm) = (gem_core::tuning::DT, true),
            "press" => {
                let mut p = Press::default();
                *match w[1] { "up" => &mut p.up, "down" => &mut p.down, "left" => &mut p.left, "right" => &mut p.right, "accept" => &mut p.accept, "back" => &mut p.back, "bag" => &mut p.inventory, "pause" => &mut p.pause, o => panic!("no press called {o}") } = true;
                s.play(1. / 60., p, Input::default());
                secs = 0.3;
            }
            "power" => {
                world.player.craft.power = *gem_core::powers::Power::ALL.iter().find(|p| p.name().to_lowercase() == w[1].to_lowercase()).expect("a power");
                world.player.ether = world.player.ether.max(60.);
                input.power = true;
                secs = 0.05;
            }
            // Or the walls and the floor would not be looked at again.
            "pond" => { for y in 0..3 { for x in 0..3 { let i = world.floor.idx(n(1) + x as f32 - 1., n(2) + y as f32 - 1.); world.floor.tiles[i] = gem_core::map::Tile::Water; } } world.floor.made_anew(); }
            "bow-focus" => s.gfx.bow_focus(w.get(1) != Some(&"off")),
            "panel" => s.game.inspect(w.get(1) != Some(&"off")),
            "lens" => { s.game.inspect(true); s.game.set_lens(*gem_core::inspect::Lens::ALL.iter().find(|l| format!("{l:?}") == w[1]).unwrap_or_else(|| panic!("no lens called {}", w[1]))); }
            "set" => { let (on, k) = (w.get(2) != Some(&"off"), &mut s.game.settings); *match w[1] { "calm" => &mut k.calm, "flashes" => &mut k.flashes, "contrast" => &mut k.high_contrast, "captions" => &mut k.captions, "marks" => &mut k.marks, "eyes" => &mut k.eyes, o => panic!("no setting called {o}") } = on; }
            "eyes" if w.len() == 1 => { let p = &world.player; println!("eyes: {} | air {:.2?} rain {:.2} open {} at {:.1} {:.1}", s.gfx.eyes(), world.before_eyes(p.x, p.y, p.z + gem_core::tuning::EYE_H), world.rains_on(p.x, p.y), world.floor.under_sky(p.x, p.y), p.x, p.y); },
            "eyes" => { let much = n(2); secs = 0.017; lids |= w[1] == "lids"; assert!(s.gfx.in_eyes(w[1], much), "nothing called {} gets into an eye", w[1]); }
            "quality" => s.game.settings.quality = n(1) as u32,
            "sharp" => s.game.settings.sharp = n(1) as u32,
            "gems" => world.player.gems = n(1) as i32,
            "lamp" => world.player.lamp_up = w.get(1) != Some(&"off"),
            "page" => {
                use gem_core::bench::Page;
                s.game.inspect(true);
                let page = Page::ALL.into_iter().find(|p| format!("{p:?}") == w[1]).unwrap_or_else(|| panic!("no page called {}", w[1]));
                s.game.tools.bench.page = page;
                if w.len() > 3 { assert!(s.game.tools.bench.set(s.game.world.as_mut().unwrap(), page, &w[2].replace('_', " "), &w[3].replace('_', " ")), "no such row: {line:?}"); }
            }
            "ground" => { let w = look::ground(look::biome(w[1]), w.get(2).map_or(0, |_| n(2) as usize)); s.game.view.yaw = w.player.face; look::enter(world, w); told(world); }
            "landing" => { let w = gem_core::World::lab_landing(n(1) as u32, n(2) as u32); s.game.view.yaw = w.player.face; look::enter(world, w); told(world); println!("landing {:?}", world.landing); }
            "chunk" => { let w = look::chunk(n(1) as u32, n(2) as u32, &(3..w.len()).map(|i| n(i) as i32).collect::<Vec<_>>()); s.game.view.yaw = w.player.face; look::enter(world, w); told(world); }
            "show" => { let (w, pitch) = look::show(&w[1].replace('_', " ")); (s.game.view.yaw, s.game.view.pitch) = (w.player.face, pitch); look::enter(world, w); }
            "bank" => look::bank(world, stuff(1), w[2], n(3)),
            "do" => { s.game.tool(gem_ui::Tool::Do); secs = 0.02; }
            "bring" => { assert!(s.game.lab_scene(&kept), "nothing was kept"); secs = 0.02; }
            "back" => { s.game.tool(gem_ui::Tool::Back); secs = 0.02; }
            "slow" => { s.game.tool(gem_ui::Tool::Slow); secs = 0.02; }
            "stop" | "go" => { if s.game.held() != (w[0] == "stop") { s.game.tool(gem_ui::Tool::Hold); } secs = 0.02; }
            "form" => { s.gfx.crooked(n(1)); secs = 0.02; }
            "trees" => s.gfx.wood = n(1) as u32,
            "ether" => { world.player.ether = 90.; world.player.charges = 0; }
            // Of all since the last time it was asked for. What follows says what that was.
            "longest" => { println!("longest: {:.2} ms {}", s.longest, w[1..].join(" ")); s.longest = 0.; }
            // The card's clock is read only now and then, so it goes on until it has been read that often.
            "cost" => {
                let ms = |s: &Studio| s.gfx.info().split(", gpu ").nth(1).and_then(|t| t.split(' ').next()?.parse::<f32>().ok()).expect("a card that tells the time");
                let work = |s: &Studio| s.gfx.info().split(", cpu ").nth(1).and_then(|t| t.split(' ').next()?.parse::<f32>().ok()).unwrap_or(0.);
                let (mut all, mut last, mut cpu) = (vec![], ms(s), vec![]);
                for _ in 0..n(1) as usize * 60 {
                    s.play(1. / 60., Press::default(), Input::default());
                    cpu.push(work(s));
                    s.gfx.read_pixels();
                    if ms(s) != last { last = ms(s); all.push(last); }
                    if all.len() >= n(1) as usize { break; }
                }
                if w.get(2).is_some() { println!("cost: one by one {all:.2?}"); }
                all.sort_by(f32::total_cmp);
                assert!(!all.is_empty(), "the card told no time");
                println!("cost: gpu median {:.3} ms, slowest tenth from {:.3} ms, of {} frames", all[all.len() / 2], all[all.len() * 9 / 10], all.len());
                cpu.sort_by(f32::total_cmp);
                println!("cost: cpu median {:.3} ms, slowest tenth from {:.3} ms, slowest {:.3} ms, of {} frames", cpu[cpu.len() / 2], cpu[cpu.len() * 9 / 10], cpu[cpu.len() - 1], cpu.len());
            }
            "plan" => room::save(world, &format!("{dir}/{}.svg", w[1])).unwrap(),
            "pointer" => {
                let p = Press { pointer: Some((n(2), n(3))), down_now: w[1] == "down", held: matches!(w[1], "down" | "move"), up_now: w[1] == "up", ..Default::default() };
                s.play(1. / 60., p, input);
                s.save(&format!("{dir}/{}.png", w[4]));
            }
            "shot" => { s.gfx.stares = !lids; s.play(1. / 60., Press::default(), input); s.gfx.stares = false; s.save(&format!("{dir}/{}.png", w[1])); }
            _ => panic!("no such thing to do: {line:?}"),
        }
        for k in 0..(secs * 60.) as u32 {
            let world = s.game.world.as_mut().unwrap();
            if keep_hearts { world.player.lives = 9; }
            if mode.as_ref().is_some_and(|q| world.mobs.iter().any(|m| format!("{:?}", m.mode) == *q)) { break; }
            if held && awake { let (x, y) = (world.player.x, world.player.y); for m in world.mobs.iter_mut().filter(|m| m.mode != Mode::Dead) { m.set(Mode::Idle); m.face = (y - m.y).atan2(x - m.x); } }
            else if held { for m in world.mobs.iter_mut().filter(|m| !matches!(m.mode, Mode::Dead | Mode::Stagger)) { m.set(Mode::Stagger); m.timer = 0.4; } }
            if let Some((from, to, view, turn, tilt)) = going {
                let u = (k + 1) as f32 / (secs * 60.).floor();
                let u = u * u * (3. - 2. * u);
                (world.player.x, world.player.y) = (from.0 + (to.0 - from.0) * u, from.1 + (to.1 - from.1) * u);
                (s.game.view.yaw, s.game.view.pitch) = (view.yaw + turn * u, view.pitch + tilt * u);
            }
            if let Some((seat, attack)) = combat_bid {
                let other = &mut s.game.others[seat];
                (other.combat, other.attack) = (true, attack);
            }
            s.play(1. / 60., Press::default(), { let on = Input { mx: input.mx, my: input.my, heavy: input.heavy, sprint: input.sprint, combat: input.combat, attack: input.combat && input.attack, offhand: input.offhand_draw && input.offhand, offhand_draw: input.offhand_draw, ..Input::default() }; std::mem::replace(&mut input, on) });
            if rolling { if let Some(r) = &mut reel { r.take(s); } }
            if lines > 0 && let (Some(w), Some(e)) = (&s.game.world, &s.game.ears) && let Some((l, _)) = e.now(w) && (w.time as f64) > (l.at + l.end) / 2. && l.text != last {
                println!("{:.1} s, {}: {}", w.time, l.who.name(), l.text);
                (lines, last) = (lines - 1, l.text.clone());
                if lines == 0 { break; }
            }
            for a in &s.game.asks { if let gem_dungeon::game::Ask::Print(t) = a { println!("{t}"); if t.starts_with("lab1 ") { kept.clone_from(t); } } }
        }
    }
    if let Some(r) = reel { r.cut(); }
}

/// Milliseconds this thread has actually run, whatever the clock on the wall says; 0 where nobody can tell.
fn worked() -> f32 {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn GetCurrentThread() -> isize; fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32; }
        static START: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        let mut c = 0u64;
        // SAFETY: a handle to this very thread, and somewhere to put the answer.
        unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
        let start = START.get_or_init(|| c);
        // The counter ticks at the processor's nominal speed.
        ((c - start) as f64 / (NOMINAL_GHZ * 1e6)) as f32
    }
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" { fn clock_gettime(which: i32, to: *mut [i64; 2]) -> i32; }
        static START: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
        let mut t = [0i64; 2];
        // SAFETY: 3 is this thread's own clock, and there is room for the answer: seconds and nanoseconds.
        unsafe { clock_gettime(3, &mut t) };
        let now = t[0] as f64 * 1e3 + t[1] as f64 * 1e-6;
        (now - START.get_or_init(|| now)) as f32
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { 0. }
}
/// Of the machine this is measured on (i7-10700).
#[cfg(windows)]
const NOMINAL_GHZ: f64 = 2.9;

fn main() {
    let a = Args(std::env::args().skip(1).collect());
    if a.0.first().is_some_and(|c| c == "list") { return look::list(); }
    // `Renderer::afresh` goes back to the art that was built in.
    assert!(!(a.checkout().is_some() && a.0.first().is_some_and(|c| c == "scenes")), "scenes are drawn with what was built in: no --from");
    if let Some(from) = a.checkout() { look::shaders(std::path::Path::new(from)); }
    if a.0.first().is_some_and(|c| c == "check") { return; }
    if a.0.first().is_some_and(|c| c == "names") { return scenes::names(); }
    if a.0.first().is_some_and(|c| c == "scenes") { return scenes::all(&a); }
    let mut s = Studio::new(&a);
    match a.0.first().map(|s| s.as_str()) {
        Some("shot") => {
            s.wait(&a);
            for k in a.get("--press").unwrap_or("").split_whitespace() {
                let mut p = Press::default();
                match k { "up" => p.up = true, "down" => p.down = true, "left" => p.left = true, "right" => p.right = true, "accept" => p.accept = true, "back" => p.back = true, "pause" => p.pause = true, "map" => p.map = true, _ => { s.save(&format!("{}-{k}.png", a.0[1].trim_end_matches(".png"))); continue; } }
                s.frame(1. / 60., p);
                for _ in 0..if k == "pause" || k == "accept" { 40 } else { 8 } { s.frame(1. / 60., Press::default()); }
            }
            s.save(&a.0[1]);
            s.game.leave();
            let w = s.game.world.as_ref();
            println!("{} | {}", s.gfx.info(), w.map_or("title".into(), |w| format!("depth {} room {} {:?} lives {} gems {}", w.depth, w.player.room, w.phase, w.player.lives, w.player.gems)));
        }
        Some("film") if a.has("--tape") => scenes::tape(&mut s, &a),
        Some("film") if a.has("--party") => scenes::party(&mut s, &a),
        Some("film") => {
            let (from, secs, fps) = (a.num("--from", 0.), a.num("--seconds", 20.), a.num("--fps", 60.));
            for _ in 0..(from * 60.) as u32 { s.frame(1. / 60., Press::default()); }
            let mut reel = Reel::new(&mut s, &a.0[1], fps);
            for _ in 0..(secs * fps) as u32 { s.frame(1. / fps, Press::default()); reel.take(&mut s); }
            reel.cut();
        }
        Some("lab") => { let text = a.get("--script").map(|f| std::fs::read_to_string(f).unwrap()).or(a.get("--do").map(String::from)).unwrap_or("wait 1; shot lab".into()); lab(&mut s, &a.0[1], &text); println!("{}", s.gfx.info()); }
        Some("bench") => {
            // Figures are sampled while the title is up, so that is not part of a frame.
            while !gem_matter::warm(std::time::Duration::MAX) {}
            let n = (a.num("--seconds", 30.) * 60.) as usize;
            // Per frame: the whole, the game's half of it, the renderer's, when, and what this thread itself worked.
            let mut t: Vec<[f32; 5]> = Vec::with_capacity(n);
            for i in 0..n {
                let was = worked();
                let (all, game) = s.frame(1. / 60., Press::default());
                t.push([all, game, all - game, i as f32 / 60., worked() - was]);
                if let Some(w) = &mut s.game.world { w.player.lives = 3; }
                // `--gas 1`: every kind of gas all round, topped up every second.
                if a.num("--gas", 0.) > 0. && i % 60 == 0 && let Some(w) = &mut s.game.world { let (x, y) = (w.player.x, w.player.y); for k in gem_core::smoke::HANGS { w.lab_gas(k, x, y, 40., 0.6); } }
            }
            for (k, name) in ["frame", "rules and interface", "renderer"].into_iter().enumerate() {
                t.sort_by(|a, b| a[k].total_cmp(&b[k]));
                println!("{name}, CPU ms: median {:.2}, 99th {:.2}, worst {:.1}", t[n / 2][k], t[n * 99 / 100][k], t[n - 1][k]);
            }
            // On a busy machine the clock mostly measures the other programs. This does not.
            t.sort_by(|a, b| a[4].total_cmp(&b[4]));
            println!("own work, CPU ms: median {:.2}, 99th {:.2}, worst {:.1} at {:.2}s", t[n / 2][4], t[n * 99 / 100][4], t[n - 1][4], t[n - 1][3]);
            t.sort_by(|a, b| b[0].total_cmp(&a[0]));
            println!("slowest: {}", t.iter().take(8).map(|t| format!("{:.2}s {:.0}+{:.0}", t[3], t[1], t[2])).collect::<Vec<_>>().join(", "));
            println!("{}", s.gfx.info());
        }
        _ => println!("capture shot|film|bench ..."),
    }
}
