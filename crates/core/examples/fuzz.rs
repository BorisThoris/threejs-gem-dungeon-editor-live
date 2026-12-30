//! Plays the rules at random until something breaks. Build it once, and then run the program itself:
//!
//! `cargo build -p gem_core --release --example fuzz`
//! `target/release/examples/fuzz --mode mixed,lab --from 0 --runs 500 --minutes 20 --threads 2`
//!
//! A line for every failure says the mode, the seed and the step. `--mode lab --seed 41` plays that one again, and `--shrink`
//! looks for the shortest list of things to do that still breaks it, and prints that. `--soft` also says where a floor could
//! not be left any more. Whatever is done to a world is an `Op`, so a run is a list of them and can be played again word for word.

use gem_core::bench::{Bench, Done, Page};
use gem_core::bot::Bot;
use gem_core::map::*;
use gem_core::play::{Style, check};
use gem_core::rng::Rng;
use gem_core::scene::Place;
use gem_core::tries::{Aim, MOBS};
use gem_core::tuning::*;
use gem_core::*;
use gem_matter::{Stuff, V};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Something done to a world. Between steps there is everything the shell does, whether it makes sense or not.
#[derive(Clone, Copy, Debug)]
pub enum Op { Step(Input), Use(usize), Equip(usize), Swap(usize, usize), Guess([(usize, usize); 3]), Cycle, Crown, Climb, /// A key, out of nowhere.
    Key,
    /// The lab's bench, as its keys work it.
    Page(i32), Row, Turn(i32), Do,
    /// The lab's own functions, by number, with a stuff or a creature and a place.
    Raw(u8, usize, f32, f32),
    /// Goes to stand by a thing; breaks it outright; lays a bomb beside it. By its number, or what is left when that is taken round.
    To(usize), Smash(usize), Blast(usize), /// A pick in hand, and all the hearts there are.
    Pick }

/// Where a run begins.
#[derive(Clone, Debug)]
pub enum Start { New(u32, usize), Save(String), Lab(u32, usize), Scene(String) }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Mode { /// The bot for a minute, then chaos, and so on, from the first floor.
    Mixed, /// The same from a save further down, with lives enough to see something.
    Deep, /// Nothing but chaos.
    Chaos, /// And with numbers in it that no hand makes.
    Odd, /// One small thing over and over again.
    Habit, /// Players of every style, left alone.
    Bots, /// Every room of the lab, by its bench.
    Lab, /// And by its functions.
    Raw, /// Whatever stands is brought down, by hand and by powder.
    Break, /// Saves that somebody has been at.
    Save, /// And lines of the lab's.
    Scene, /// Down through one floor after another with a pick, and into whatever else is in reach.
    Dig }
impl Mode {
    pub const ALL: [Mode; 12] = [Mode::Mixed, Mode::Deep, Mode::Chaos, Mode::Odd, Mode::Habit, Mode::Bots, Mode::Lab, Mode::Raw, Mode::Break, Mode::Save, Mode::Scene, Mode::Dig];
    pub fn named(s: &str) -> Option<Mode> { Mode::ALL.into_iter().find(|m| format!("{m:?}").eq_ignore_ascii_case(s)) }
    /// How long a run of it is, in steps.
    fn long(self) -> usize { match self { Mode::Mixed | Mode::Deep => 36_000, Mode::Bots => 90_000, Mode::Chaos | Mode::Odd | Mode::Dig => 12_000, Mode::Habit => 30_000, Mode::Lab | Mode::Raw => 4_000, Mode::Break => 9_000, Mode::Save | Mode::Scene => 150 } }
}

// ------------------------------------------------------------------ doing it
/// Whether two words of the lab's line say the same. A piece of something lies where it is worked out to lie, and that is only good
/// to a few of the four places it is written with; everything else has to be the same to the letter.
pub fn alike(a: &str, b: &str) -> bool {
    let (Some(x), Some(y)) = (a.strip_prefix("shard="), b.strip_prefix("shard=")) else { return a == b };
    let (x, y): (Vec<&str>, Vec<&str>) = (x.split(',').collect(), y.split(',').collect());
    x.len() == y.len() && x.iter().zip(&y).enumerate().all(|(k, (a, b))| a == b || (1..13).contains(&k) && matches!((a.parse::<f32>(), b.parse::<f32>()), (Ok(a), Ok(b)) if (a - b).abs() < 0.005))
}
/// A world and what somebody holds who works on it.
pub struct Play { pub w: World, bench: Bench, seed: u32, place: Place, lab: bool, kept: Option<String> }
impl Play {
    /// None where a line of text is not one: that is an answer too.
    pub fn new(s: &Start) -> Option<Play> {
        let of = |w: World, seed, place, lab| Play { w, bench: Bench::default(), seed, place, lab, kept: None };
        Some(match s {
            Start::New(seed, d) => of(World::new(*seed, Delver::ALL[d % Delver::ALL.len()]), *seed, Place::Own, false),
            Start::Save(t) => of(World::resume(t)?, 0, Place::Own, false),
            Start::Lab(seed, p) => { let p = Place::ALL[p % Place::ALL.len()]; of(World::lab_at(*seed, p), *seed, p, true) }
            Start::Scene(t) => { let (w, seed, p) = World::lab_read(t)?; of(w, seed, p, true) }
        })
    }
    /// The line of sight, and where it ends: as `tools.rs` has it.
    fn aim(&self, pitch: f32) -> Aim {
        let w = &self.w;
        let ((s, c), (up, flat)) = (w.player.face.sin_cos(), pitch.clamp(-1.3, 1.3).sin_cos());
        let (eye, dir) = (V(w.player.x, w.player.y, EYE_H), V(c * flat, s * flat, up));
        let wall = nav::ray(&w.floor, eye.0, eye.1, w.player.face, 12.) - 0.1;
        let down = if dir.2 < -0.01 { EYE_H / -dir.2 * flat } else { 12. };
        let far = w.look(eye, dir, 12.).map_or(down, |l| l.far * flat).min(wall).max(0.);
        let at = |d: f32| (eye.0 + c * d, eye.1 + s * d);
        let clear = |(x, y): (f32, f32)| [(-0.3, -0.3), (0.3, -0.3), (-0.3, 0.3), (0.3, 0.3)].iter().all(|o| { let i = w.floor.idx(x + o.0, y + o.1); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 }) && w.mobs.iter().all(|m| m.gone || (m.x - x).hypot(m.y - y) > 0.7);
        Aim { eye, dir, spot: at(far), room: (0..).map(|k| far - k as f32 * 0.1).take_while(|d| *d > 0.7).map(at).find(|p| clear(*p)) }
    }
    /// The set-up as a line, read back: it is the same set-up, and the same line.
    fn line(&self) -> Result<String, String> {
        let t = self.w.lab_text(self.seed, self.place);
        let Some((v, ..)) = World::lab_read(&t) else { return Err(format!("the lab cannot read its own line: {t}")) };
        check::all(&v).map_err(|e| format!("the lab's line read back: {e}"))?;
        let u = v.lab_text(self.seed, self.place);
        // What has lost its hold and is still up there is read as down already, so then it is the second reading that has to be the same.
        let loose = self.w.building.rests.iter().any(|r| matches!(r.on, gem_core::support::On::Thing(i) if self.w.floor.things[i].gone));
        let (t, u) = if loose { let Some((v, ..)) = World::lab_read(&u) else { return Err(format!("the lab cannot read its own line: {u}")) }; (u, v.lab_text(self.seed, self.place)) } else { (t, u) };
        if t.split(' ').count() != u.split(' ').count() || !t.split(' ').zip(u.split(' ')).all(|k| alike(k.0, k.1)) { let (a, b): (Vec<&str>, Vec<&str>) = (t.split(' ').collect(), u.split(' ').collect()); let k = (0..a.len().max(b.len())).find(|k| !alike(a.get(*k).unwrap_or(&""), b.get(*k).unwrap_or(&""))).unwrap_or(0); let (a, b) = (a.get(k).unwrap_or(&"(end)"), b.get(k).unwrap_or(&"(end)"));
            // A body can be a long word: from a little before where they part.
            // Where a piece lies may be a hair off, so it is what comes after that.
            let (a, b) = if a.starts_with("shard=") && b.starts_with("shard=") { (a.rsplit(',').next().unwrap_or(a), b.rsplit(',').next().unwrap_or(b)) } else { (*a, *b) };
            let same = a.chars().zip(b.chars()).take_while(|c| c.0 == c.1).count().saturating_sub(40);
            let (of, a, b): (String, String, String) = (a.chars().take(30).collect(), a.chars().skip(same).take(200).collect(), b.chars().skip(same).take(200).collect());
            return Err(format!("the lab's line comes back another: {of}, from {same}: {a} / {b}")); }
        Ok(t)
    }
    pub fn go(&mut self, op: &Op) -> Result<(), String> {
        let w = &mut self.w;
        match *op {
            Op::Step(i) => w.step(&i),
            Op::Use(k) => { w.use_item(k); }
            Op::Equip(k) => { w.equip(Weapon::ALL[k % Weapon::ALL.len()]); }
            Op::Swap(a, b) => w.swap(a, b),
            Op::Guess(g) => { let i = |k: usize| Item::ALL[k % Item::ALL.len()]; w.guess(&g.map(|(a, b)| (i(a), i(b)))); }
            Op::Cycle => w.continue_cycle(), Op::Crown => w.face_crown(), Op::Climb => w.climb_out(), Op::Key => w.player.keys += 1,
            Op::Pick => { w.player.lives = w.player.max_lives; if w.player.gear.piece.as_ref().is_none_or(|p| !p.digs()) { w.lab_pick(); } w.equip(Weapon::Found); }
            Op::To(n) | Op::Smash(n) | Op::Blast(n) => {
                let stands: Vec<usize> = w.floor.things.iter().filter(|t| !t.gone && (t.solid || matches!(t.kind, ThingKind::Cleat | ThingKind::Boards | ThingKind::Lamp))).map(|t| t.id).collect();
                if stands.is_empty() { return Ok(()); }
                let i = stands[n % stands.len()];
                let (x, y, kind) = (w.floor.things[i].x, w.floor.things[i].y, w.floor.things[i].kind);
                if let Op::Smash(_) = op { if is_breakable(kind) { w.lab_do(|w| w.lab_break(i)); } return Ok(()); }
                let to = [(0.9, 0.), (-0.9, 0.), (0., 0.9), (0., -0.9)].map(|d| (x + d.0, y + d.1)).into_iter().cycle().skip(n % 4).take(4).find(|p| { let i = w.floor.idx(p.0, p.1); w.floor.tiles[i].open() && w.floor.flags[i] & SOLID == 0 && w.floor.door_at[i] < 0 });
                let Some(to) = to else { return Ok(()) };
                if let Op::Blast(_) = op { w.lab_do(|w| w.lab_bomb(to.0, to.1)); } else { let p = &mut w.player; p.lives = p.max_lives; (p.x, p.y, p.px, p.py, p.face) = (to.0, to.1, to.0, to.1, (y - to.1).atan2(x - to.0)); }
            }
            Op::Page(by) => self.bench.next_page(by),
            Op::Row => if !matches!(self.bench.page, Page::Look | Page::Cost) { self.bench.next_row(w) },
            Op::Turn(by) => self.bench.turn(w, by),
            Op::Do => {
                let aim = self.aim(-0.5 + 0.3 * (self.w.time * 1.7).sin());
                match self.bench.act(&mut self.w, &aim) {
                    Done::Go(at) => { let rows = self.w.trial(); (self.w, self.place) = (World::lab_at(self.seed, at), at); self.w.lab_rows(rows); }
                    Done::Keep(_) => if self.w.lab_stands(self.seed, self.place) { self.kept = Some(self.line()?) },
                    Done::Bring(_) => if let Some(t) = &self.kept { let Some((w, s, p)) = World::lab_read(t) else { return Err(format!("a line that was kept cannot be brought back: {t}")) }; (self.w, self.seed, self.place) = (w, s, p); },
                    Done::Load(l) => { let rows = self.w.trial(); (self.w, self.place) = (World::lab(self.seed), Place::Own); self.w.lab_rows(rows); self.w.lab_do(|w| w.lab_load(l)); }
                    _ => {}
                }
            }
            Op::Raw(k, n, x, y) => {
                let (x, y) = (x * w.floor.w as f32, y * w.floor.h as f32);
                let i = w.floor.idx(x, y);
                // Things are set down where there is room for them: nobody in the lab can do otherwise.
                if !w.floor.tiles[i].open() || w.floor.flags[i] & SOLID != 0 || i == w.floor.idx(w.player.x, w.player.y) { return Ok(()); }
                let s = Stuff::ALL[n % Stuff::ALL.len()];
                w.lab_do(|w| match k % 14 {
                    0 => { w.lab_guard(x, y, n % 2 == 0); } 1 => w.lab_gear((n % 5) as f32 / 4., n % 2 == 0, n % 3 == 0), 2 => { w.lab_beast(MOBS[n % MOBS.len()], x, y); } 3 | 4 => w.lab_pour(s, x, y),
                    5 => { w.lab_wisp(x, y); } 6 => w.lab_blade(), 7 => w.lab_light(x, y), 8 => w.lab_bomb(x, y), 9 => { w.lab_cap(x, y); }
                    10 => if !w.floor.doors.is_empty() { let d = n % w.floor.doors.len(); w.lab_bar(d, n % 2 == 0, (n % 3) as f32 * 4.) },
                    11 => { w.lab_pillar(x.floor() + 0.5, y.floor() + 0.5); } 12 => w.lab_store(s, n as u16), _ => if hones(s) { w.lab_edge(s) },
                });
            }
        }
        Ok(())
    }
}
/// What can be on a blade at all.
fn hones(s: Stuff) -> bool { s.hone().is_some() || gem_core::craft::coats(s) }

// ------------------------------------------------------------------ making it up
/// Decides what is done next. Everything it does comes out of its seed and the world it sees.
pub struct Chaos { r: Rng, mode: Mode, now: Input, left: u32, beat: u32, bot: Bot, bot_for: i32, habit: u32, count: usize }
impl Chaos {
    pub fn new(seed: u32, mode: Mode) -> Chaos {
        let bot = if mode == Mode::Bots { Style::ALL[seed as usize % Style::ALL.len()].player() } else { Bot::new(seed % 2 == 0) };
        Chaos { r: Rng::named(seed, &format!("fuzz{mode:?}")), mode, now: Input::default(), left: 0, beat: 0, bot, bot_for: match mode { Mode::Mixed => 3600, Mode::Bots => i32::MAX, _ => 0 }, habit: seed, count: 0 }
    }
    fn odd(&mut self) -> f32 { *self.r.pick(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30, 1e-30, 0., -0., 40., -7., f32::MAX, f32::MIN]) }
    /// Another thing to be at, for a second or two.
    fn turn(&mut self, w: &World) {
        let p = &w.player;
        let mut i = Input::default();
        self.left = self.r.int(4, 130) as u32;
        // Half the time there is something near worth walking up to.
        let near: Vec<(f32, f32)> = if self.r.chance(0.6) { w.floor.things.iter().filter(|t| !t.gone).map(|t| (t.x, t.y)).chain(w.mobs.iter().filter(|m| !m.gone).map(|m| (m.x, m.y))).chain(w.floor.doors.iter().map(|d| d.center())).filter(|t| (t.0 - p.x).hypot(t.1 - p.y) < 6.).collect() } else { vec![] };
        let a = if near.is_empty() { self.r.between(-3.2, 3.2) } else { let t = *self.r.pick(&near); (t.1 - p.y).atan2(t.0 - p.x) };
        let k = if self.r.chance(0.75) { self.r.between(0.3, 1.) } else { 0. };
        (i.mx, i.my) = (a.cos() * k, a.sin() * k);
        i.aim = if self.r.chance(0.8) { Some(if self.r.chance(0.8) { a } else { self.r.between(-7., 7.) }) } else { None };
        i.pitch = if self.r.chance(0.5) { self.r.between(-1.4, 0.6) } else { 0. };
        i.sprint = self.r.chance(0.3);
        // These are pressed over and over while it lasts, but for `power`, which may be held.
        i.attack = self.r.chance(0.5); i.kick = self.r.chance(0.12); i.use_ = self.r.chance(0.5); i.lamp = self.r.chance(0.05); i.bar = self.r.chance(0.07); i.mark = self.r.chance(0.02);
        i.drop_key = self.r.chance(0.05); i.next = self.r.chance(0.1); i.prev = self.r.chance(0.05); i.power = self.r.chance(0.2);
        i.slot = if self.r.chance(0.06) { self.r.int(1, 6) as u8 } else { 0 };
        i.toss = self.r.chance(0.4);
        i.bag = self.r.chance(0.02);
        if self.mode == Mode::Odd && self.r.chance(0.5) {
            match self.r.int(0, 5) { 0 => i.aim = Some(self.odd()), 1 => i.pitch = self.odd(), 2 => i.mx = self.odd(), 3 => i.my = self.odd(), 4 => i.slot = self.r.int(5, 255) as u8, _ => (i.mx, i.my) = (self.odd(), self.odd()) }
        }
        (self.now, self.beat) = (i, self.r.int(1, 24) as u32);
    }
    fn hands(&mut self, w: &World) -> Input {
        if self.left == 0 { self.turn(w); }
        self.left -= 1;
        let mut i = self.now;
        if !self.left.is_multiple_of(self.beat) { (i.attack, i.kick, i.use_, i.lamp, i.bar, i.mark, i.drop_key, i.next, i.prev, i.slot) = (false, false, false, false, false, false, false, false, false, 0); if self.beat < 12 { i.power = false; } }
        i
    }
    fn call(&mut self) -> Op {
        let n = |c: &mut Chaos, m| c.r.int(0, m) as usize;
        match n(self, 7) { 0..=2 => Op::Use(if self.r.chance(0.05) { usize::MAX } else { n(self, 7) }), 3 => Op::Equip(n(self, 9)), 4 => Op::Swap(n(self, 7), n(self, 7)), 5 => { let i = n(self, 12); let g = |c: &mut Chaos| { let a = n(c, 12); (a, if c.r.chance(0.7) { a } else { n(c, 12) }) }; Op::Guess(if self.r.chance(0.2) { [(i, i); 3] } else { [g(self), g(self), g(self)] }) } 6 => *self.r.pick(&[Op::Cycle, Op::Crown, Op::Climb]), _ => Op::Use(0) }
    }
    /// None when there is nothing more to do.
    pub fn next(&mut self, w: &World) -> Option<Op> {
        self.count += 1;
        match w.phase {
            Phase::Lost => return None,
            Phase::Crossroads | Phase::Won => return if self.mode == Mode::Bots { None } else { Some(match self.r.int(0, 9) { 0..=3 => Op::Crown, 4..=7 => Op::Cycle, 8 if self.mode == Mode::Deep => Op::Climb, _ => Op::Step(Input { use_: true, attack: true, ..Input::default() }) }) },
            Phase::Descend => return Some(Op::Step(Input { use_: self.r.chance(0.3), ..Input::default() })),
            Phase::Play => {}
        }
        if self.mode == Mode::Break && self.r.chance(0.02) {
            let n = self.r.int(0, 4000) as usize;
            return Some(match self.r.int(0, 9) { 0..=3 => Op::To(n), 4 | 5 => Op::Smash(n), 6..=8 => Op::Blast(n), _ => Op::Raw(11, n, self.r.unit(), self.r.unit()) });
        }
        if matches!(self.mode, Mode::Lab | Mode::Raw) && self.r.chance(0.12) {
            if self.mode == Mode::Raw { return Some(Op::Raw(self.r.int(0, 255) as u8, self.r.int(0, 4000) as usize, self.r.unit(), self.r.unit())); }
            return Some(match self.r.int(0, 11) { 0 => Op::Page(1), 1 => Op::Page(-1), 2 | 3 => Op::Row, 4..=7 => Op::Turn(if self.r.chance(0.7) { 1 } else { -1 }), _ => Op::Do });
        }
        if self.bot_for > 0 {
            self.bot_for -= 1;
            return Some(Op::Step(self.bot.play(w)));
        }
        if self.mode == Mode::Habit { return Some(self.habit(w)); }
        if self.mode == Mode::Dig {
            if self.count % 400 == 1 { return Some(Op::Pick); }
            if self.left == 0 {
                self.turn(w);
                // Mostly it stands and digs, down more often than along or up, and long enough to get through.
                if self.r.chance(0.7) { self.left = self.r.int(200, 900) as u32; self.beat = 2; self.now = Input { aim: Some(self.r.between(-3.2, 3.2)), pitch: if self.r.chance(0.8) { self.r.between(-1.3, -0.4) } else { self.r.between(-0.4, 1.) }, attack: true, use_: self.r.chance(0.3), ..Input::default() }; }
            }
        }
        if matches!(self.mode, Mode::Mixed | Mode::Deep) { self.bot_for -= 1; if self.bot_for < -900 { self.bot_for = 3600; } }
        if self.r.chance(0.008) { return Some(self.call()); }
        Some(Op::Step(self.hands(w)))
    }
    /// A person with nothing better to do. The same few presses, thousands of times.
    fn habit(&mut self, w: &World) -> Op {
        let k = self.count;
        if k == 1 { return Op::Key; }
        let is = |n: usize, of: usize| k % of == n;
        let still = Input { aim: Some(w.player.face), pitch: -0.7, ..Input::default() };
        let rattle = w.player.items.iter().position(|i| *i == Item::Rattle);
        Op::Step(match self.habit % 6 {
            // The key or the plates down, and up again.
            0 => Input { drop_key: is(0, 20), use_: is(10, 20), ..still },
            1 => { if is(0, 20) && let Some(r) = rattle { return Op::Use(r); } Input { use_: is(10, 20), ..still } }
            2 => Input { bar: is(0, 10), use_: is(5, 10), ..still },
            3 => Input { attack: true, aim: Some(w.player.face + 0.01), ..still },
            4 => Input { power: is(0, 12) || k % 600 < 30, use_: is(6, 12), ..still },
            _ => Input { lamp: is(0, 8), next: is(3, 8), use_: is(5, 8), mark: is(6, 8), ..still },
        })
    }
}

/// The save of a run that has got somewhere: `text` with other numbers in it.
pub fn put(text: &str, key: &str, to: &str) -> String { text.split(' ').map(|p| match p.split_once('=') { Some((k, _)) if k == key => format!("{k}={to}"), _ => p.to_string() }).collect::<Vec<_>>().join(" ") }
fn list(r: &mut Rng, most: i32, of: usize, twice: bool) -> String { let mut v: Vec<i32> = (0..r.int(0, most)).map(|_| r.int(0, of as i32 - 1)).collect(); if !twice { v.sort(); v.dedup(); } v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",") }
pub fn deep(seed: u32, r: &mut Rng) -> String {
    let mut t = World::new(seed, Delver::ALL[seed as usize % Delver::ALL.len()]).checkpoint().to_string();
    let weapons = format!("0,1,{}", list(r, 3, Weapon::ALL.len(), false)).trim_end_matches(',').to_string();
    let weapons = { let mut v: Vec<&str> = weapons.split(',').collect(); v.sort(); v.dedup(); v.join(",") };
    let lowest = FLOORS as i32 + r.chance(0.2) as i32;
    for (k, v) in [("depth", r.int(1, lowest).to_string()), ("cycle", r.int(0, 3).to_string()), ("lives", "90".into()), ("max", "90".into()), ("gems", r.int(0, 40).to_string()), ("slots", "9".into()), ("ether", r.int(0, 100).to_string()), ("charges", r.int(0, 24).to_string()),
        ("weapons", weapons), ("items", list(r, 9, Item::ALL.len(), true)), ("known", list(r, 9, Item::ALL.len(), false)), ("relics", list(r, 6, Relic::ALL.len(), false)), ("dull", "0.5,0.2,1,0,0.9".into()), ("plates", if r.chance(0.5) { "Ironhand:900".into() } else { "none".into() }),
        ("edges", format!("0:{:?}:200", r.pick(&Stuff::ALL))), ("store", Stuff::ALL.iter().map(|s| format!("{s:?}:300")).collect::<Vec<_>>().join(","))] { t = put(&t, k, &v); }
    t
}
/// Somebody has been at it.
pub fn garble(text: &str, r: &mut Rng) -> String {
    let mut p: Vec<String> = text.split(' ').map(String::from).collect();
    for _ in 0..r.int(1, 4) {
        let bad = r.pick(&["", "-1", "0", "1", "2", "7", "255", "256", "65535", "65536", "4294967295", "2147483647", "-2147483648", "99999999999999999999", "1e38", "-1e38", "NaN", "inf", "-inf", "1e-40", "x", "\u{1f48e}", ",,,", ":", "0:0:0", "0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0", "1000000", "-0.5"]).to_string();
        let (k, n) = (r.int(1, p.len() as i32 - 1) as usize, r.int(0, 9));
        let Some((key, v)) = p[k].split_once('=').map(|q| (q.0.to_string(), q.1.to_string())) else { continue };
        match n {
            0 => { p.remove(k); if p.len() < 3 { break; } }
            1 => { let t = p.join(" "); let mut at = r.int(0, t.len() as i32) as usize; while !t.is_char_boundary(at) { at -= 1; } return t[..at].to_string(); }
            2 => { let q = p[k].clone(); let at = r.int(1, p.len() as i32) as usize; p.insert(at, q); }
            3 => { let o = r.int(1, p.len() as i32 - 1) as usize; if let Some(v) = p[o].split_once('=').map(|q| q.1.to_string()) { p[k] = format!("{key}={v}"); } }
            // One part of what is said, and not all of it.
            4..=7 => { let cut = |c: char| ",:+/*".contains(c); let parts: Vec<&str> = v.split(cut).collect(); let at = r.int(0, parts.len() as i32 - 1) as usize; let mut out = String::new(); let mut seps = v.chars().filter(|c| cut(*c)); for (i, q) in parts.iter().enumerate() { out += if i == at { &bad } else { q }; if let Some(s) = seps.next() { out.push(s); } } p[k] = format!("{key}={out}"); }
            _ => p[k] = format!("{key}={bad}"),
        }
    }
    p.join(" ")
}
pub fn start(mode: Mode, seed: u32) -> Start {
    let mut r = Rng::named(seed, &format!("start{mode:?}"));
    let dungeon = seed.wrapping_mul(7919).wrapping_add(5);
    match mode {
        Mode::Deep => Start::Save(deep(dungeon, &mut r)),
        Mode::Habit => Start::Save(put(&deep(dungeon, &mut r), "items", &format!("{0},{0},{0}", Item::Rattle as usize))),
        Mode::Chaos | Mode::Odd if seed % 3 > 0 => Start::Save(deep(dungeon, &mut r)),
        Mode::Lab | Mode::Raw | Mode::Break => Start::Lab(seed / 21 + 5, seed as usize),
        // A few floors are enough: it is the text that differs.
        Mode::Save => { let t = deep(seed % 40, &mut r); Start::Save(garble(&t, &mut r)) }
        Mode::Scene => {
            // Something has gone on there first.
            let at = if seed % 4 == 0 { seed as usize / 4 } else { 0 };
            let mut p = Play::new(&Start::Lab(5, at)).expect("a lab");
            let mut c = Chaos::new(seed, Mode::Raw);
            for _ in 0..200 { p.w.player.lives = 9; if let Some(o) = c.next(&p.w) { let _ = p.go(&o); } p.w.events.clear(); }
            Start::Scene(garble(&p.w.lab_text(5, Place::ALL[at % Place::ALL.len()]), &mut r))
        }
        _ => Start::New(dungeon, seed as usize),
    }
}

// ------------------------------------------------------------------ watching it
/// Whether a floor can still be left: the stair can be walked to, and there are gems enough where somebody can get at them.
/// `Err` is what is missing.
pub fn way_on(w: &World) -> Result<(), String> {
    let (f, p) = (&w.floor, &w.player);
    if w.phase != Phase::Play || w.boss.is_some() { return Ok(()); }
    let Some(stair) = f.things.iter().find(|t| t.kind == ThingKind::Stairs) else { return Err("no stair".into()) };
    let key = p.keys > 0 || f.things.iter().any(|t| !t.gone && t.kind == ThingKind::Key) || p.items.contains(&Item::Bomb) || p.items.contains(&Item::Snare);
    let mut seen = vec![false; f.tiles.len()];
    let mut q = vec![f.idx(p.x, p.y)];
    seen[q[0]] = true;
    while let Some(i) = q.pop() { for n in [i + 1, i - 1, i + f.w as usize, i - f.w as usize] {
        if seen[n] || f.flags[n] & SOLID != 0 { continue; }
        let d = f.door_at[n];
        if d >= 0 && f.doors[d as usize].locked && !key { continue; }
        seen[n] = true;
        q.push(n);
    } }
    let by = |x: f32, y: f32| [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| seen[f.idx(x + d.0, y + d.1)]);
    if !by(stair.x, stair.y) { return Err("the stair cannot be reached".into()); }
    let mut gems = p.gems;
    for t in f.things.iter().filter(|t| !t.gone && by(t.x, t.y)) { gems += match t.kind { ThingKind::Gem | ThingKind::Vein => 1, ThingKind::Nest => t.n, ThingKind::Plinth if !t.on => t.n, ThingKind::Lectern if !t.on => 2, _ => 0 }; }
    gems += w.mobs.iter().filter(|m| m.kind == MobKind::Cutpurse && m.mode == gem_core::Mode::Carry).count() as i32;
    if gems < w.toll { return Err(format!("{gems} gems in all for a toll of {}: {} spent, {} taken", w.toll, w.stats.spent, w.stats.taken)); }
    let kept = w.mobs.iter().any(|m| m.kind == MobKind::Keeper && m.mode != gem_core::Mode::Kneel);
    let bomb = p.items.contains(&Item::Bomb) || f.things.iter().any(|t| !t.gone && (t.kind == ThingKind::Bomb && t.on || t.kind == ThingKind::Drop && t.n == Item::Bomb as i32 || t.kind == ThingKind::Stand && t.goods == Goods::Bomb && !t.on || t.kind == ThingKind::Chest && !t.on || matches!(t.kind, ThingKind::Barrel | ThingKind::Crate | ThingKind::Urn)));
    if kept && !bomb { return Err("the Keeper stands on the stair, and there is no bomb to be had".into()); }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Fault { pub at: usize, pub what: String }
impl Fault {
    /// The same trouble has the same name, wherever it happened.
    pub fn name(&self) -> String { self.what.chars().filter(|c| !c.is_ascii_digit() && !matches!(c, '-' | '.')).take(60).collect() }
}
/// What a run came to.
#[derive(Clone, Debug, Default)]
pub struct Seen { pub steps: usize, pub secs: f32, pub deepest: u32, pub cycles: u32, pub floors: u32, pub crown: bool, pub won: bool, pub lost: bool, pub refused: bool, pub slowest: (f32, usize), /// The most there was of everything, and where a floor could no longer be left.
    pub most: BTreeMap<&'static str, usize>, pub soft: Vec<(usize, String)>, marks: Vec<(usize, Vec<(&'static str, u64)>)> }

thread_local! { static SAID: RefCell<String> = const { RefCell::new(String::new()) }; }
/// Panics are kept, and not printed.
pub fn hush() { std::panic::set_hook(Box::new(|p| { let at = p.location().map_or(String::new(), |l| format!("{}:{}", l.file().rsplit("crates/").next().unwrap_or(""), l.line())); let says = p.payload().downcast_ref::<String>().cloned().or(p.payload().downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default(); SAID.with(|s| *s.borrow_mut() = format!("panic at {at}: {says}")); })); }
fn caught<T>(go: impl FnOnce() -> T) -> Result<T, String> { catch_unwind(AssertUnwindSafe(go)).map_err(|_| SAID.with(|s| s.borrow().clone())) }

/// How closely a run is looked at. A copy is taken along when `twin` says, and must go on as the world itself does.
#[derive(Clone, Copy)]
pub struct Watch { pub twin: Option<usize>, pub marks: bool, pub soft: bool }

/// Plays a run of whatever `next` says and puts it down in `tape`.
pub fn play(from: &Start, tape: &mut Vec<Op>, watch: Watch, next: impl FnMut(&World, usize) -> Option<Op>) -> (Seen, Option<Fault>) {
    play_recording(from, Some(tape), watch, next)
}
fn play_recording(from: &Start, mut tape: Option<&mut Vec<Op>>, watch: Watch, mut next: impl FnMut(&World, usize) -> Option<Op>) -> (Seen, Option<Fault>) {
    let (mut seen, mut at) = (Seen::default(), 0);
    let r = caught(|| -> Result<(), String> {
        let Some(mut p) = Play::new(from) else { seen.refused = true; return Ok(()) };
        check::all(&p.w).map_err(|e| format!("at the start: {e}"))?;
        saved(&p.w, p.lab)?;
        let cycle = p.w.cycle;
        let mut floor = (p.w.cycle, p.w.depth);
        let mut twin: Option<World> = None;
        let mut aloft: BTreeMap<u32, usize> = BTreeMap::new();
        while let Some(op) = next(&p.w, at) {
            if let Some(tape) = &mut tape { tape.push(op); }
            at += 1;
            if watch.twin == Some(at) { twin = Some(p.w.clone()); }
            let t = Instant::now();
            p.go(&op)?;
            let secs = t.elapsed().as_secs_f32();
            if secs > seen.slowest.0 { seen.slowest = (secs, at); }
            check::step(&p.w)?;
            // The shell drains these every frame.
            if p.w.events.len() > 6000 { return Err(format!("{} events in one step", p.w.events.len())); }
            p.w.events.clear();
            if at % 40 == 0 {
                check::all(&p.w)?;
                check::room(&p.w)?;
                // Half a minute is long enough to fall in.
                aloft = p.w.lost.iter().filter(|l| l.shard.is_some() && !l.rests).map(|l| (l.id, aloft.get(&l.id).map_or(at, |n| *n))).collect();
                if let Some((id, _)) = aloft.iter().find(|a| at - a.1 > 1800) { let l = p.w.lost.iter().find(|l| l.id == *id).expect("it is there"); return Err(format!("a piece of {:?} never comes to rest: at {:?} going {:?}", l.figure, l.at, l.v)); }
            }
            if at % 600 == 0 { for (k, n, _) in check::sizes(&p.w) { let m = seen.most.entry(k).or_default(); *m = (*m).max(n); } }
            if (p.w.cycle, p.w.depth) != floor { floor = (p.w.cycle, p.w.depth); seen.floors += 1; saved(&p.w, p.lab)?; }
            if let Some(mut o) = twin.take() {
                let tool = matches!(op, Op::Page(_) | Op::Row | Op::Turn(_) | Op::Do | Op::Raw(..));
                if !tool {
                    let mut q = Play { w: o, bench: Bench::default(), seed: p.seed, place: p.place, lab: p.lab, kept: None };
                    q.go(&op)?;
                    q.w.events.clear();
                    o = q.w;
                    let on = at - watch.twin.unwrap_or(0);
                    if on == 1 || on % 200 == 0 { if let Some(k) = check::differs(&p.w, &o) { return Err(format!("a copy goes another way: {k}, {on} steps on")); } }
                    if on < 2400 { twin = Some(o); }
                }
            }
            if watch.marks && at % 500 == 0 { seen.marks.push((at, check::sums(&p.w))); }
            if watch.soft && !p.lab && at % 1200 == 0 && let Err(e) = way_on(&p.w) { if seen.soft.last().is_none_or(|l| l.1 != e) { seen.soft.push((at, e)); } }
            (seen.deepest, seen.cycles) = (seen.deepest.max(p.w.depth), seen.cycles.max(p.w.cycle));
            seen.crown |= p.w.boss.is_some();
            seen.won |= p.w.phase == Phase::Won;
            seen.lost |= p.w.phase == Phase::Lost;
        }
        check::all(&p.w)?;
        seen.secs = p.w.stats.seconds;
        if watch.marks { seen.marks.push((at, check::sums(&p.w))); }
        // Whoever beat the Crown there and went on is on a floor that is no place of the lab.
        if p.lab && p.w.phase == Phase::Play && p.w.cycle == cycle && p.w.lab_stands(p.seed, p.place) { p.line()?; }
        Ok(())
    });
    seen.steps = at;
    let what = match r { Ok(Ok(())) => None, Ok(Err(e)) | Err(e) => Some(e) };
    (seen, what.map(|what| Fault { at, what }))
}
/// The start of this floor out of its own line, and the line again.
fn saved(w: &World, lab: bool) -> Result<(), String> {
    let t = w.checkpoint();
    if lab || t.is_empty() { return Ok(()); }
    let r = World::resume(t).ok_or_else(|| format!("it does not read its own save: {t}"))?;
    check::all(&r).map_err(|e| format!("a save read back: {e}"))?;
    if r.checkpoint() != t { return Err(format!("a save comes back another: {t} / {}", r.checkpoint())); }
    if (&r.floor.tiles, r.floor.things.len(), r.toll, r.depth) != (&w.floor.tiles, w.floor.things.len(), w.toll, w.depth) { return Err("a save brings back another floor".into()); }
    Ok(())
}
/// One run of a mode, whole; played twice over if `twice`, which has to come to the same.
pub fn run(mode: Mode, seed: u32, long: usize, soft: bool, twice: bool) -> (Start, Vec<Op>, Seen, Option<Fault>) {
    let from = match caught(|| start(mode, seed)) { Ok(s) => s, Err(what) => return (Start::New(0, 0), vec![], Seen::default(), Some(Fault { at: 0, what: format!("making the start: {what}") })) };
    let mut tape = vec![];
    let mut c = Chaos::new(seed, mode);
    let watch = Watch { twin: Some(1 + (seed as usize * 977) % long.min(9000)), marks: twice, soft };
    let (seen, mut bad) = play(&from, &mut tape, watch, |w, k| if k < long { c.next(w) } else { None });
    if twice && bad.is_none() {
        let (again, worse) = replay(&from, &tape, Watch { twin: None, marks: true, soft: false });
        bad = worse;
        if bad.is_none() && seen.marks.len() != again.marks.len() {
            bad = Some(Fault { at: tape.len(), what: "the replay has a different number of marks".into() });
        }
        if let Some((a, b)) = seen.marks.iter().zip(&again.marks).find(|(a, b)| a != b).filter(|_| bad.is_none()) { let k = a.1.iter().zip(&b.1).find(|(a, b)| a != b).map_or("steps", |k| k.0.0); bad = Some(Fault { at: a.0, what: format!("the same again comes out otherwise: {k}") }); }
    }
    (from, tape, seen, bad)
}
pub fn replay(from: &Start, ops: &[Op], watch: Watch) -> (Seen, Option<Fault>) { play_recording(from, None, watch, |_, k| ops.get(k).copied()) }

// ------------------------------------------------------------------ making it small
/// The fewest things to do that still come to the same trouble, as far as can be found out in the time.
fn shrink(from: &Start, mut ops: Vec<Op>, bad: &Fault, until: Instant) -> Vec<Op> {
    let none = Watch { twin: None, marks: false, soft: false };
    let still = |o: &[Op]| replay(from, o, none).1.filter(|b| b.name() == bad.name()).map(|b| b.at);
    let Some(at) = still(&ops) else { println!("  it does not happen again without a copy beside it: {} things done", ops.len()); return ops };
    ops.truncate(at);
    let mut o = Vec::with_capacity(ops.len());
    let mut size = (ops.len() / 2).max(1);
    loop {
        let mut k = 0;
        let had = ops.len();
        while k < ops.len() && Instant::now() < until {
            o.clear();
            o.extend_from_slice(&ops[..k]);
            o.extend_from_slice(&ops[(k + size).min(ops.len())..]);
            if let Some(at) = still(&o) { o.truncate(at); std::mem::swap(&mut ops, &mut o); } else { k += size; }
        }
        if Instant::now() >= until || size == 1 && ops.len() == had { break; }
        size = (size / 2).max(1);
    }
    // And then what is pressed for nothing.
    let blank = Input::default();
    let less: [fn(&mut Input, &Input); 13] = [|i, _| i.bag = false, |i, _| i.sprint = false, |i, _| i.attack = false, |i, _| i.kick = false, |i, _| i.use_ = false, |i, _| i.lamp = false, |i, _| i.bar = false, |i, _| i.power = false, |i, _| (i.next, i.prev, i.mark, i.drop_key) = (false, false, false, false), |i, b| (i.slot, i.toss) = (b.slot, b.toss), |i, b| i.aim = b.aim, |i, b| i.pitch = b.pitch, |i, _| (i.mx, i.my) = (0., 0.)];
    for f in less {
        let mut size = ops.len().max(1);
        while size > 0 && Instant::now() < until {
            for k in (0..ops.len()).step_by(size) { o.clone_from(&ops); for p in &mut o[k..(k + size).min(ops.len())] { if let Op::Step(i) = p { f(i, &blank); } } if still(&o).is_some() { std::mem::swap(&mut ops, &mut o); } if Instant::now() >= until { break; } }
            size /= 2;
        }
    }
    ops
}
/// As it would be written down in a test, the same ones after another as one.
fn told(ops: &[Op]) -> Vec<String> {
    let one = |o: &Op| match o {
        Op::Step(i) => {
            let mut v: Vec<String> = vec![];
            if i.mx != 0. || i.my != 0. { v.push(format!("mx: {:?}, my: {:?}", i.mx, i.my)); }
            if i.pitch != 0. { v.push(format!("pitch: {:?}", i.pitch)); }
            if i.aim.is_some() { v.push(format!("aim: {:?}", i.aim)); }
            for (n, b) in [("sprint", i.sprint), ("attack", i.attack), ("kick", i.kick), ("use_", i.use_), ("lamp", i.lamp), ("bar", i.bar), ("mark", i.mark), ("drop_key", i.drop_key), ("next", i.next), ("prev", i.prev), ("power", i.power), ("toss", i.toss), ("bag", i.bag)] { if b { v.push(format!("{n}: true")); } }
            if i.slot > 0 { v.push(format!("slot: {}", i.slot)); }
            format!("step {{ {} }}", v.join(", "))
        }
        o => format!("{o:?}"),
    };
    let mut out: Vec<(String, usize)> = vec![];
    for o in ops { let s = one(o); match out.last_mut() { Some(l) if l.0 == s => l.1 += 1, _ => out.push((s, 1)) } }
    out.into_iter().map(|(s, n)| if n > 1 { format!("{n} x {s}") } else { s }).collect()
}

#[allow(dead_code)]
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f32| get(k).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{k} wants a number")));
    let has = |k: &str| a.iter().any(|x| x == k);
    let modes: Vec<Mode> = get("--mode").map_or(Mode::ALL.to_vec(), |v| v.split(',').map(|m| Mode::named(m).unwrap_or_else(|| panic!("no mode {m}"))).collect());
    let (minutes, soft) = (num("--minutes", 5.), has("--soft"));
    let until = Instant::now() + Duration::from_secs_f32(minutes * 60.);
    let long = |m: Mode| get("--steps").map_or(m.long(), |v| v.parse().expect("--steps wants a number"));
    while !gem_matter::warm(Duration::MAX) {}
    hush();
    if let Some(seed) = get("--seed").map(|s| s.parse::<u32>().expect("--seed wants a number")) {
        let mut failed = false;
        for m in modes {
            let (from, ops, seen, bad) = run(m, seed, long(m), true, true);
            println!("{m:?} {seed}: {} steps, floor {}, cycle {}, slowest {:.0} ms at {}, from {from:?}", seen.steps, seen.deepest, seen.cycles, seen.slowest.0 * 1e3, seen.slowest.1);
            for (at, e) in &seen.soft { println!("  at {at}: {e}"); }
            let Some(b) = bad else { println!("  nothing wrong"); continue };
            failed = true;
            println!("  at {}: {}", b.at, b.what);
            if has("--shrink") { let o = shrink(&from, ops, &b, until); println!("  {} things to do:", o.len()); for l in told(&o) { println!("    {l}"); } }
        }
        if failed && has("--require-clean") { std::process::exit(1); }
        return;
    }
    // The machine is shared.
    let load = || std::fs::read_to_string("/proc/loadavg").ok().and_then(|l| l.split(' ').next().and_then(|l| l.parse::<f32>().ok())).unwrap_or(0.);
    let (first, runs, threads) = (num("--from", 0.) as u32, num("--runs", 1e6) as u32, (num("--threads", 2.) as usize).clamp(1, 4));
    let next = AtomicU32::new(0);
    let (faults, all) = (Mutex::new(BTreeMap::<(Mode, String), (u32, u32)>::new()), Mutex::new(BTreeMap::<Mode, (u32, Seen, (f32, u32, usize), [u32; 7], u64)>::new()));
    let at_work = Mutex::new(vec![(Mode::Mixed, 0u32, Instant::now()); threads]);
    let done = AtomicU32::new(0);
    std::thread::scope(|s| {
        // One that hangs has to be known by its name.
        s.spawn(|| { while done.load(Ordering::Relaxed) < threads as u32 { std::thread::sleep(Duration::from_millis(500)); for t in at_work.lock().unwrap().iter_mut() { if t.2.elapsed() > Duration::from_secs(240) { println!("HANGS? {:?} {} for {} s", t.0, t.1, t.2.elapsed().as_secs()); t.2 += Duration::from_secs(240); } } } });
        for me in 0..threads { let (next, faults, all, at_work, done, modes, long, load) = (&next, &faults, &all, &at_work, &done, &modes, &long, &load); s.spawn(move || {
            loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let (m, seed) = (modes[k as usize % modes.len()], first + k / modes.len() as u32);
                if seed >= first + runs || Instant::now() > until { break; }
                while load() >= 48. && Instant::now() < until { std::thread::sleep(Duration::from_secs(5)); }
                at_work.lock().unwrap()[me] = (m, seed, Instant::now());
                let (_, _, seen, bad) = run(m, seed, long(m), soft || m == Mode::Bots, seed % 4 == 0);
                at_work.lock().unwrap()[me].2 = Instant::now();
                if let Some(b) = &bad {
                    let mut f = faults.lock().unwrap();
                    let e = f.entry((m, b.name())).or_insert((0, seed));
                    e.0 += 1;
                    if e.0 <= 3 { println!("BROKEN {m:?} {seed} at {}: {:.700}", b.at, b.what); }
                }
                for (at, e) in &seen.soft { println!("SOFT {m:?} {seed} at {at} floor {} cycle {}: {e}", seen.deepest, seen.cycles); }
                let mut all = all.lock().unwrap();
                let e = all.entry(m).or_insert((0, Seen::default(), (0., 0, 0), [0; 7], 0));
                e.0 += 1;
                e.4 += seen.steps as u64;
                if seen.slowest.0 > e.2.0 { e.2 = (seen.slowest.0, seed, seen.slowest.1); }
                for (n, is) in e.3.iter_mut().zip([seen.deepest >= 2, seen.deepest >= 3, seen.crown, seen.cycles > 0, seen.won, seen.lost, seen.refused]) { *n += is as u32; }
                for (k, n) in seen.most { let m = e.1.most.entry(k).or_default(); *m = (*m).max(n); }
            }
            done.fetch_add(1, Ordering::Relaxed);
        }); }
    });
    println!("{:<7}{:>7}{:>10}{:>8}{:>8}{:>7}{:>7}{:>6}{:>6}{:>9}  slowest step", "mode", "runs", "steps", "floor2", "floor3", "crown", "cycle", "won", "lost", "refused");
    for (m, (n, seen, slow, c, steps)) in all.lock().unwrap().iter() {
        println!("{:<7}{n:>7}{steps:>10}{:>8}{:>8}{:>7}{:>7}{:>6}{:>6}{:>9}  {:.0} ms, seed {} at {}", format!("{m:?}"), c[0], c[1], c[2], c[3], c[4], c[5], c[6], slow.0 * 1e3, slow.1, slow.2);
        println!("        most of {}", seen.most.iter().filter(|k| *k.1 > 0).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    }
    let faults = faults.into_inner().unwrap();
    for ((m, name), (n, seed)) in &faults { println!("{n:>6} x {m:?}, first {seed}: {name}"); }
    if !faults.is_empty() { std::process::exit(1); }
}
