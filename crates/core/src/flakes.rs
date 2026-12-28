//! What comes off anything that is struck, trodden on or dropped: which stuff, how many grains, which way and how fast. The rules say
//! it, in one event (`Ev::Off`), and whoever draws or sounds it asks the bank what such a stuff does when it flies.
//!
//! These are the grains nobody will miss: real loose ones (`World::free`) are not counted in it, so nothing is seen twice, and nothing in
//! the rules follows from it. The few filings of a hard blow that are hot still when they land are real ones (`World::clash_at`).

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Grain, Skin};
use crate::map::*;
use crate::state::*;
use crate::tuning::flakes::*;
use gem_matter::{Figure, Stuff, Zone, anatomy, bank::sears, lay::{self, Side}, plan, ring::clash};

/// Grains on their way off something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flakes {
    pub of: Stuff, pub rgb: [u8; 3], pub lost: u32, /// Tiles a second, along the way the event has in `n`, and upward.
    pub speed: f32, pub up: f32,
    pub how: How,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum How { /// Knocked out of something whole.
    #[default] Broken, /// It lay there loose, and is only stirred up.
    Raised, /// So hot from the blow that it burns as it flies, as filings do.
    Glowing }
/// For `n`: no way more than another.
pub const EVERY_WAY: f32 = 10.;
const MOST: u32 = (1 << 14) - 1;

impl Flakes {
    /// As the one number an event has for it.
    pub fn pack(self) -> u64 {
        let tenths = |v: f32, n: f32| (v * 10.).round().clamp(0., n) as u64;
        let how = match self.how { How::Broken => 0, How::Raised => 1, How::Glowing => 2 };
        self.of as u64 | (self.lost.smaller(MOST) as u64) << 6 | tenths(self.speed, 127.) << 20 | tenths(self.up, 127.) << 27 | how << 34 | (u32::from_be_bytes([0, self.rgb[0], self.rgb[1], self.rgb[2]]) as u64) << 40
    }
    pub fn of(cells: u64) -> Option<Flakes> {
        let bits = |from: u32, n: u32| cells >> from & ((1 << n) - 1);
        let [_, r, g, b] = (bits(40, 24) as u32).to_be_bytes();
        Some(Flakes { of: *Stuff::ALL.get(bits(0, 6) as usize)?, lost: bits(6, 14) as u32, speed: bits(20, 7) as f32 / 10., up: bits(27, 7) as f32 / 10., how: [How::Broken, How::Raised, How::Glowing][(bits(34, 2) as usize).min(2)], rgb: [r, g, b] })
    }
}

/// What a grain of a stuff looks like when there is no better answer: as it is laid on an edge, lies in a pool or grows.
/// How hard a piece came down (`Ev::PieceDown`): 1 is somebody of flesh and bone who falls a storey.
pub fn weighs_down(e: &Event) -> f32 { e.cells as f32 * e.n.fract() * 10. / crate::tuning::bowled::FELT }
pub fn colour(s: Stuff) -> [u8; 3] {
    let r = s.row();
    // What runs is seen through when it lies, and catches the light when it flies.
    if let Some(f) = r.flow { return f.rgb.map(|c| (c as u16 * 3 / 2 + 24).min(255) as u8); }
    if let Some(g) = r.grows { return g.rgb; }
    match s { Stuff::Wood => crate::groan::crumb(s), Stuff::Stone => [128, 118, 108], Stuff::Ash => [92, 86, 84], Stuff::Cloth => [104, 104, 78], _ => s.hone().map_or_else(|| crate::groan::crumb(s), |h| h.rgb) }
}

/// Grains that go in one blow, counted by stuff: what most of them are, and their colour between them.
pub(crate) struct Tally { of: [(u32, [u32; 3]); KINDS] }
impl Default for Tally { fn default() -> Tally { Tally { of: [Default::default(); KINDS] } } }
impl Tally {
    pub fn add(&mut self, s: &Skin) { let (n, rgb) = &mut self.of[s.stuff as usize]; *n += 1; for k in 0..3 { rgb[k] += s.rgb[k] as u32; } }
    /// Each stuff there is something of.
    pub fn each(&self) -> impl Iterator<Item = (Stuff, [u8; 3], u32)> + '_ { self.of.iter().zip(Stuff::ALL).filter(|(t, _)| t.0 > 0).map(|((n, rgb), s)| (s, rgb.map(|c| (c / n) as u8), *n)) }
}
const KINDS: usize = Stuff::ALL.len();
const _: () = assert!(KINDS < 64, "`Flakes` has six bits for it");

impl World {
    /// What a wall is of behind its face, `h` above the ground before it, and its colour there. `out` is the way that face looks.
    pub(crate) fn wall_of(&self, x: f32, y: f32, h: f32, out: (i32, i32)) -> (Stuff, [u8; 3]) {
        let high = self.floor.ground_at(x + out.0 as f32 * 0.6, y + out.1 as f32 * 0.6) + h;
        if let Some((s, rgb)) = self.floor.rock_behind(x, y, high, out).and_then(|s| Some((s, s.rgb()?))) { return (s, rgb); }
        let l = lay::wall(self.floor.look_of(x, y, high, out), lay::along(out, x, y), high, 1);
        (l.stuff(), l.rgb)
    }
    /// The same of whatever is there: the ceiling over an open place, and of a wall the side the player is on.
    pub(crate) fn built_of(&self, x: f32, y: f32, h: f32) -> (Stuff, [u8; 3]) {
        if self.floor.tile(x, y).open() { let l = lay::flat(Side::Ceiling, self.floor.look_at(Side::Ceiling, x, y), x, y, 1); return (l.stuff(), l.rgb); }
        let to = (self.player.x - x, self.player.y - y);
        let near = |s: &(i32, i32)| s.0 as f32 * to.0 + s.1 as f32 * to.1;
        let out = crate::building::SIDES.into_iter().filter(|s| self.floor.tile(x + s.0 as f32, y + s.1 as f32).open()).max_by(|a, b| near(a).against(&near(b))).unwrap_or((1, 0));
        self.wall_of(x, y, h, out)
    }

    /// So many grains of a stuff fly off at a place, `way` or every way, and are not kept.
    #[allow(clippy::too_many_arguments)]
    pub fn flies_off(&mut self, of: Stuff, rgb: [u8; 3], lost: u32, at: (f32, f32, f32), way: Option<f32>, speed: f32, up: f32) { self.off(Flakes { of, rgb, lost, speed, up, how: How::Broken }, at, way); }
    pub(crate) fn off(&mut self, f: Flakes, at: (f32, f32, f32), way: Option<f32>) {
        if f.lost == 0 || !self.anybody(|p| (at.0 - p.x).hypotenuse(at.1 - p.y) <= SEEN) { return; }
        self.events.push(Event { kind: Ev::Off, x: at.0, y: at.1, h: at.2, n: way.unwrap_or(EVERY_WAY), cells: f.pack(), mob: None });
    }
    /// All of a tally, off the way `v` goes.
    pub(crate) fn off_all(&mut self, t: &Tally, at: (f32, f32, f32), v: (f32, f32, f32)) {
        let flat = v.0.hypotenuse(v.1);
        for (of, rgb, n) in t.each() { self.flies_off(of, rgb, n, at, (flat > 0.1).then(|| v.1.arctangent2(v.0)), flat.larger(0.8), v.2.larger(0.3)); }
    }
    /// Filings, where something as hard as iron meets iron or stone; on wood and flesh there are none. `k`: how hard, 0 to 1.
    pub(crate) fn strikes_fire(&mut self, on: Stuff, at: (f32, f32, f32), way: Option<f32>, k: f32) {
        if clash(Stuff::Iron, on, k, 1.).born > 0. { self.filings(Stuff::Iron, at, way, k); }
    }
    fn filings(&mut self, of: Stuff, at: (f32, f32, f32), way: Option<f32>, k: f32) {
        self.off(Flakes { of, rgb: colour(of), lost: (FILINGS * k.clamp(0.1, 1.)) as u32, speed: 1.8 + 2.6 * k, up: 1.1, how: How::Glowing }, at, way);
    }
    /// What the player strikes with: what is bound over the edge, or what the weapon is made of, as far as there is metal in its pattern.
    /// A haft that has lost its head is only a haft.
    pub(crate) fn strikes_with(&self) -> Stuff {
        let (p, w) = (&self.player, self.player.weapon);
        if p.gear.bound.edges[w as usize].is_some() || p.found().is_some() { return self.blade_is(); }
        let mut there = plan(crate::blows::arm(w)).slots.iter().enumerate().filter(|(i, s)| s.zone == Zone::Held && p.gear.there(w, *i)).map(|(_, s)| s.stuff);
        let first = there.next().unwrap_or(Stuff::Wood);
        if !first.goes().metal && !there.any(|s| s.goes().metal) { return first; }
        p.loot.get(w).map_or(Stuff::Iron, |m| m.material())
    }
    /// `by` and `on` have met at a place, so hard and so much of it along the face, both 0 to 1. Filings fly if the two make a spark, and
    /// a few of them are real: they come down at the foot of the blow, and light there what a dropped flame would.
    pub(crate) fn clash_at(&mut self, by: Stuff, on: Stuff, at: (f32, f32, f32), way: Option<f32>, (force, across): (f32, f32)) {
        let c = clash(by, on, force, across);
        if c.born <= 0. { return; }
        self.filings(c.of, at, way, force.larger(DULL_RING));
        let (x, y) = self.home(at.0, at.1, at.2, self.within(at.0, at.1));
        for k in 0..c.grains {
            // The first goes straight up and down. Which way the others go is no throw of the run's dice.
            let h = crate::paving::hash((x * 64.) as i32, (y * 64.) as i32, self.sim.beat as i32, k);
            let (s, u) = ((h & 1023) as f32 / 1024. * std::f32::consts::TAU).sine_cosine();
            let v = if k == 0 { 0. } else { STRAYS * (h >> 10 & 1023) as f32 / 1023. };
            self.free(Grain { heat: c.born, ..Grain::dust(x, y, at.2, (u * v, s * v, LEAPS), c.of, colour(c.of)) });
        }
    }
    /// A blow has met something hard in a body, a shield or a piece of furniture, and `stopped` of it was stopped there. The player's
    /// weapon strikes with what it is of. A ball, a boot and the blow of somebody else count as iron, and what they strike off is only seen.
    pub(crate) fn blow_clashes(&mut self, on: Stuff, at: (f32, f32, f32), back: f32, stopped: f32, cuts: bool) {
        let mine = self.sim.edge.is_some() && self.sim.force.is_some() && !self.sim.fist && self.player.holds().balls == 0;
        if !mine { return self.strikes_fire(on, at, Some(back), stopped.larger(DULL_RING)); }
        self.clash_at(self.strikes_with(), on, at, Some(back), (stopped, if cuts { CUTS } else { THRUSTS }));
    }
    /// Somebody's weapon, of `on` where it was met, has been turned aside by the player's. Two that make no spark only knock.
    pub(crate) fn blades_meet(&mut self, m: &Mob, on: Stuff) {
        let (by, p) = (self.strikes_with(), &self.player);
        let at = ((p.x + m.x) * 0.5, (p.y + m.y) * 0.5, crate::tuning::EYE_H - 0.25);
        if clash(by, on, PARRIES.0, PARRIES.1).born <= 0. && let Some(e) = self.events.iter_mut().rev().find(|e| e.kind == Ev::Parried) { e.stays_dark(); }
        self.clash_at(by, on, at, None, PARRIES);
    }
    /// Whether a flame that is dropped here would find something to burn that lies or grows on the floor.
    pub(crate) fn floor_burns(&self, x: f32, y: f32) -> bool {
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        self.fuel_on(tx, ty) > 0. || self.growth_fuel(tx, ty) > 0. || self.green_fuel(tx, ty) > 0.
    }
    /// So many grains of it fly off alight.
    fn throws_hot(&mut self, of: Stuff, lost: u32, at: (f32, f32, f32), way: Option<f32>, speed: f32, up: f32) { self.off(Flakes { of, rgb: colour(of), lost, speed, up, how: How::Glowing }, at, way); }
    /// What lies on the floor at a place goes up: dust where it is dry, drops where it is wet. `k` is how hard it was stirred.
    pub(crate) fn stirs_up(&mut self, at: (f32, f32), k: f32, speed: f32) {
        let g = self.underfoot(at.0, at.1);
        let (of, much, how) = match g.wet { Some(s) => (s, k, if sears(s) { How::Glowing } else { How::Broken }), None => (g.stuff, k * g.stuff.ring().grit, How::Raised) };
        self.off(Flakes { of, rgb: colour(of), lost: much.ceil() as u32, speed, up: if g.wet.is_some() { speed * 1.6 } else { speed * 0.5 }, how }, (at.0, at.1, 0.05), None);
    }
    /// Dust off a wall or a ceiling, that falls.
    fn trickles(&mut self, at: (f32, f32, f32), n: u32) { let (of, rgb) = self.built_of(at.0, at.1, at.2); self.off(Flakes { of, rgb, lost: n, speed: 0.6, up: 0., how: How::Raised }, at, None); }
    /// So much of what the place is built of breaks out from the floor up to `top`.
    fn breaks_out(&mut self, at: (f32, f32), top: f32, n: u32, speed: f32) {
        // Not all of it is of one stuff, so it is asked in more than one place.
        for k in 0..6 { let h = top * (k as f32 + 0.5) / 6.; let (of, rgb) = self.built_of(at.0 + 0.3 * (k as f32 - 2.5) / 2.5, at.1, h); self.flies_off(of, rgb, n / 6, (at.0, at.1, h), None, speed, speed * 0.8); }
    }

    /// A blow that got through to the player: drops of what runs in people, back towards where it came from.
    pub(crate) fn bleeds_out(&mut self, lives: i32, fx: f32, fy: f32) {
        let (dx, dy) = (fx - self.player.x, fy - self.player.y);
        let d = dx.hypotenuse(dy).larger(0.01);
        // In front of the eyes, whoever it was.
        self.flies_off(Stuff::Blood, [150, 22, 26], BLEEDS * lives.max(1) as u32, (self.player.x + dx / d * 0.45, self.player.y + dy / d * 0.45, 1.), Some(dy.arctangent2(dx)), 1.8, 1.4);
    }

    /// At the end of a step: what came off for everything that happened in it, where the event and the place say all there is to know.
    /// Blows on bodies, walls and pieces say it themselves, for only they know what they took.
    pub(crate) fn flakes_step(&mut self, from: usize) {
        for k in from..self.events.len() {
            let e = self.events[k];
            let at = (e.x, e.y);
            if !self.anybody(|p| (e.x - p.x).hypotenuse(e.y - p.y) <= SEEN) { continue; }
            let who = self.whose(k);
            self.sit(who);
            match e.kind {
                Ev::Step => if e.n > 0.5 { self.stirs_up(at, 6., 1.); },
                Ev::Tread => self.stirs_up(at, 4. * e.n.abs(), 0.6),
                Ev::Splash | Ev::ToadPlop => self.stirs_up(at, if e.kind == Ev::Splash { 12. } else { 24. }, 1.7),
                Ev::WardenStep | Ev::Gather => self.stirs_up(at, 18., 1.3),
                Ev::Kill | Ev::HarrierDown | Ev::BoneRise => self.stirs_up(at, 24., 1.4),
                Ev::DoorOpen | Ev::DoorShut | Ev::Bar | Ev::Unbar => self.stirs_up(at, 14., 1.2),
                Ev::DoorFall | Ev::GrateDrop | Ev::GrateBreak => { self.stirs_up(at, 50., 2.2); if e.kind != Ev::DoorFall { let on = self.underfoot(e.x, e.y).stuff; self.strikes_fire(on, (e.x, e.y, 0.1), None, 0.3); } }
                Ev::GrateLift => self.trickles((e.x, e.y, 1.8), 12),
                Ev::SpikesUp | Ev::SnareSprung => self.stirs_up(at, 16., 1.5),
                Ev::SpikesArm | Ev::Plate | Ev::SnareSet | Ev::Rattle | Ev::Shift | Ev::PanMoves | Ev::BowDraws => self.stirs_up(at, 8., 0.9),
                Ev::Dart => self.trickles((e.x, e.y, 1.), 6),
                Ev::FlagCrack | Ev::GroundCracks => { let k = if e.kind == Ev::FlagCrack { 0.5 } else { e.n }; self.flies_off(Stuff::Stone, colour(Stuff::Stone), 6 + (20. * k) as u32, (e.x, e.y, 0.05), None, 0.8, 1.2); self.stirs_up(at, 20. * k, 1.); }
                Ev::FlagFall | Ev::GroundGives => { self.flies_off(Stuff::Stone, colour(Stuff::Stone), 70, (e.x, e.y, 0.05), None, 1.4, 1.8); self.stirs_up(at, 60., 1.4); }
                // Somebody beats at a door: what the leaf is of, where the blow went in.
                Ev::BarHit => {
                    let Some(d) = self.floor.doors.iter().min_by(|a, b| { let r = |d: &Door| { let c = d.center(); (c.0 - e.x).hypotenuse(c.1 - e.y) }; r(a).against(&r(b)) }) else { continue };
                    let of = crate::groan::mostly(crate::doors::figure(&self.floor, d));
                    self.flies_off(of, colour(of), 40, (e.x, e.y, 1.1), None, 2.2, 1.);
                }
                Ev::TrapBreaks | Ev::TrapJams => { let of = Figure::ALL.get(e.n as usize).map_or(Stuff::Iron, |f| crate::groan::mostly(*f)); self.strikes_fire(of, (e.x, e.y, 0.2), None, 0.15); self.stirs_up(at, 10., 1.); }
                Ev::BarsGive => self.strikes_fire(Stuff::Iron, (e.x, e.y, 0.9), None, 0.3),
                Ev::Land => self.stirs_up(at, 6. * e.n.clamp(0.5, 6.), 1.2),
                Ev::Knock => self.strikes_fire(Stuff::Iron, (e.x, e.y, e.h), None, 0.1),
                Ev::Clatter => if e.n == crate::beings::TREADS { self.stirs_up(at, 4., 0.6) } else { self.flies_off(Stuff::Wood, colour(Stuff::Wood), 14, (e.x, e.y, 0.5), None, 1.2, 1.); },
                Ev::Seethe if e.n == crate::beings::OWN => self.flies_off(Stuff::Clinker, colour(Stuff::Clinker), 24, (e.x, e.y, 0.6), None, 1.3, 1.2),
                Ev::Seethe => { let treads = e.n == crate::beings::TREADS; self.throws_hot(Stuff::Ember, if treads { 2 } else { 22 }, (e.x, e.y, if treads { 0.05 } else { 0.8 }), None, if treads { 0.7 } else { 2.4 }, if treads { 0.5 } else { 2.2 }); }
                Ev::Drip if e.n as usize != Stuff::Water as usize => if let Some(of) = Stuff::ALL.get(e.cells as usize) { self.flies_off(*of, colour(*of), 3, (e.x, e.y, e.h.larger(0.04)), None, 0.4, 0.8); },
                // As heavy as somebody: what lies on the floor goes up, and some of the floor.
                Ev::PieceDown => {
                    let much = weighs_down(&e);
                    if much > 1. {
                        let (on, much) = (self.underfoot(e.x, e.y).stuff, much.smaller(4.));
                        // It comes out all round from under whatever lies there now.
                        for k in 0..5 {
                            let (u, v) = (k as f32 * std::f32::consts::TAU / 5.).sine_cosine();
                            let to = (e.x + v * 0.5, e.y + u * 0.5);
                            self.stirs_up(to, 60. * much, 0.8 + 0.4 * much);
                            self.flies_off(on, colour(on), (10. * much) as u32, (to.0, to.1, 0.05), None, 2., 1.8);
                        }
                    }
                }
                Ev::Lands => { self.stirs_up(at, 120., 3.); self.flies_off(Stuff::Stone, colour(Stuff::Stone), 40, (e.x, e.y, 0.1), None, 4., 3.); }
                Ev::WardenStagger | Ev::KeeperKneels => self.stirs_up(at, 24., 1.6),
                Ev::CrownReels => { self.stirs_up(at, 80., 3.5); if e.n > 0.5 { self.breaks_out(at, 2., 120, 3.); } }
                Ev::BossDead => { self.stirs_up(at, 120., 4.); self.throws_hot(Stuff::Ember, 220, (e.x, e.y, 1.8), None, 5., 5.); }
                Ev::Nearly if !(0.05..=1.5).contains(&e.n) => { let of = Stuff::ALL.get(e.cells as usize).copied().filter(|s| s.row().flow.is_some()).unwrap_or(Stuff::Water); self.flies_off(of, colour(of), 3, (e.x, e.y, 0.1), None, 0.6, 0.8); }
                Ev::Toll if e.n <= 0.5 => {}
                Ev::BatsBurst | Ev::Toll => self.trickles((e.x, e.y, 2.2), 24),
                Ev::Hollow | Ev::Draft => self.trickles((e.x, e.y, if e.h > 0. { e.h } else { 0.8 }), (14. * e.n.clamp(0.4, 1.)) as u32),
                Ev::RoofFall if e.cells != 0 => {}
                Ev::WallOpen | Ev::WallFall | Ev::RoofFall => { self.breaks_out(at, DOOR_H, FALLS, 1.6); self.stirs_up(at, 60., 1.6); }
                Ev::Vein => { self.flies_off(Stuff::Gem, colour(Stuff::Gem), 30, (e.x, e.y, 1.1), None, 1.8, 1.8); let (of, rgb) = self.built_of(e.x, e.y, 1.1); self.flies_off(of, rgb, 60, (e.x, e.y, 1.1), None, 1.8, 1.4); }
                Ev::IceBreaks => self.flies_off(Stuff::Ice, colour(Stuff::Ice), (e.n * 4.) as u32, (e.x, e.y, e.h.larger(0.06)), None, 2., 2.),
                Ev::Reap => {
                    let of = if self.floor.under_sky(e.x, e.y) { Stuff::Leaf } else { self.growth.at(e.x, e.y).map_or(Stuff::Creeper, |g| g.0) };
                    self.flies_off(of, if of == Stuff::Leaf { [84, 120, 50] } else { colour(of) }, (e.n * 6.) as u32, (e.x, e.y, 0.3), None, 1.3, 1.6);
                }
                Ev::Burst => self.off(Flakes { of: Stuff::Fungus, rgb: SPORES, lost: 160, speed: 1.6, up: 0.6, how: How::Raised }, (e.x, e.y, 0.5), None),
                Ev::Clang if e.mob.is_none() && e.cells == 0 => { let on = self.underfoot(e.x, e.y).stuff; if e.h < 0.1 { self.strikes_fire(on, (e.x, e.y, 0.05), None, e.n); } }
                Ev::Disarm => self.strikes_fire(Stuff::Iron, (e.x, e.y, e.h), None, 0.8),
                Ev::Plated => { let (dx, dy) = (e.x - self.player.x, e.y - self.player.y); let d = dx.hypotenuse(dy).larger(0.01); let at = (self.player.x + dx / d * 0.5, self.player.y + dy / d * 0.5, 1.1); self.strikes_fire(Stuff::Iron, at, Some(dy.arctangent2(dx)), 0.6); }
                // At the wheel: off the edge, and off the stone.
                Ev::Whet => { let f = self.player.face; let at = (e.x + f.cosine() * 0.7, e.y + f.sine() * 0.7, 0.95); self.strikes_fire(Stuff::Iron, at, None, 0.4); self.flies_off(Stuff::Iron, colour(Stuff::Iron), 10, at, None, 0.6, 0.3); }
                Ev::Crack => { let f = self.player.face; self.flies_off(Stuff::Gem, PANE, 30, (e.x + f.cosine() * 0.6, e.y + f.sine() * 0.6, 1.), None, 1.2, 0.6); }
                // A blade breaks across: iron torn from iron.
                Ev::Snaps => self.strikes_fire(Stuff::Iron, (e.x, e.y, e.h), None, 0.4),
                // One plate of crystal has been struck, and whatever has leaves loses some when it stirs.
                Ev::Shiver if e.n == crate::tuning::changes::prism::RINGS => self.flies_off(Stuff::Gem, colour(Stuff::Gem), 8, (e.x, e.y, e.h), None, 2.2, 1.2),
                Ev::Rustle if e.h > 0. => self.flies_off(Stuff::Creeper, colour(Stuff::Creeper), if e.n == crate::beings::STRIKES { 10 } else { 5 }, (e.x, e.y, 0.8), None, 1.4, 0.8),
                Ev::CrownLoses => { self.strikes_fire(Stuff::Iron, (e.x, e.y, 2.), None, 1.); self.throws_hot(Stuff::Ember, 60, (e.x, e.y, 1.8), None, 3., 3.); }
                // Powder: what it burns to goes out before the ball and is still alight, and the rest is smoke. Out of the purse it is ether.
                Ev::Shoot => {
                    let (p, k) = (&self.player, if e.n as usize == crate::data::Weapon::Blunderbuss as usize { 1.7 } else { 1. });
                    let side = if e.left_shot() { -0.14 } else { 0.14 };
                    let (a, at) = (p.face, (p.x + p.face.cosine() * 0.8 - p.face.sine() * side, p.y + p.face.sine() * 0.8 + p.face.cosine() * side, 1.15 + self.sim.pitch.tangent() * 0.8));
                    if self.events[from..].iter().any(|e| e.kind == Ev::EtherShot) { self.throws_hot(Stuff::Ether, (20. * k) as u32, at, Some(a), 6., 0.4); continue; }
                    self.throws_hot(Stuff::Ash, (24. * k) as u32, at, Some(a), 6., 0.4);
                }
                // Flint on steel, and nothing takes it.
                Ev::DryFire => { let f = self.player.face; self.strikes_fire(Stuff::Iron, (e.x + f.cosine() * 0.5, e.y + f.sine() * 0.5, 1.25), None, 0.1); }
                Ev::BombLit | Ev::BombTick => self.throws_hot(Stuff::Ash, 8, (e.x, e.y, 0.5), None, 1.4, 1.8),
                // The iron it was in goes every way, and what the powder burnt to. Whatever stood there loses its own.
                Ev::Boom => {
                    let k = e.n / crate::tuning::BOMB_RADIUS;
                    if e.n > 1. { self.throws_hot(Stuff::Iron, (180. * k) as u32, (e.x, e.y, 0.4), None, 9., 4.); }
                    self.throws_hot(Stuff::Ash, (220. * k) as u32, (e.x, e.y, 0.4), None, 5., 4.);
                    self.stirs_up(at, 160. * k, 4.);
                }
                // Air that went off leaves next to nothing, and that is alight.
                Ev::Flash => self.throws_hot(Stuff::Ash, (e.n * 3.).clamp(20., 90.) as u32, (e.x, e.y, 0.5), None, 4., 1.6),
                Ev::LampUp => self.throws_hot(Stuff::Ember, 4, (e.x + self.player.face.cosine() * 0.6, e.y + self.player.face.sine() * 0.6, 0.9), None, 0.6, 0.8),
                // Fire has had the last of it: ash, and what is still glowing in that.
                Ev::Consumed => {
                    let lost = if e.n >= 0. { 120 } else { (e.cells / 8).clamp(12, 120) as u32 };
                    self.off(Flakes { of: Stuff::Ash, rgb: colour(Stuff::Ash), lost, speed: 0.7, up: 0.8, how: How::Raised }, (e.x, e.y, e.h.larger(0.4)), None);
                    self.throws_hot(Stuff::Ember, lost / 5, (e.x, e.y, e.h.larger(0.3)), None, 1.2, 1.6);
                }
                // Water spits when it boils. What goes up is steam, and in the air of the place.
                Ev::Quench => self.flies_off(Stuff::Water, colour(Stuff::Water), 4 + (12. * e.n) as u32, (e.x, e.y, 0.05), None, 0.9, 1.8),
                Ev::Tempered => { let of = Stuff::ALL[e.cells as usize]; self.flies_off(of, colour(of), 6 + e.n as u32 / 8, (e.x, e.y, e.h), None, 1.2, 1.6); }
                Ev::Freeze => self.off(Flakes { of: Stuff::Ice, rgb: colour(Stuff::Ice), lost: 12 + (e.n * 2.).smaller(24.) as u32, speed: 0.5, up: 0.2, how: How::Broken }, (e.x, e.y, 0.06), None),
                // Whatever it came up through.
                Ev::Bubble => if let Some((of, _)) = self.pools.at(e.x, e.y) { self.flies_off(of, colour(of), 4, (e.x, e.y, 0.05), None, 0.4, 1.2); },
                Ev::BossStrike => { self.stirs_up(at, 120., 3.); self.flies_off(Stuff::Stone, colour(Stuff::Stone), 40, (e.x, e.y, 0.1), None, 4., 3.); self.throws_hot(Stuff::Ember, 60, (e.x, e.y, 0.1), None, 6., 2.4); }
                Ev::WardenRout => self.throws_hot(Stuff::Ember, 70, (e.x, e.y, 1.4), None, 3., 3.),
                Ev::Ratchet if e.n == crate::beings::OWN => self.strikes_fire(Stuff::Iron, (e.x, e.y, 1.2), None, 0.2),
                Ev::Slosh if e.n != crate::beings::TREADS => { let of = anatomy(Figure::Slime).bleeds.unwrap_or(Stuff::Water); self.flies_off(of, colour(of), 20, (e.x, e.y, 0.3), None, 1.4, 1.4); }
                Ev::Grind => { let own = e.n != crate::beings::TREADS; self.stirs_up(at, if own { 40. } else { 10. }, 1.2); if own { self.flies_off(Stuff::Stone, colour(Stuff::Stone), 20, (e.x, e.y, 0.4), None, 1.2, 1.); } }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn offs(w: &World) -> Vec<(Event, Flakes)> { w.events.iter().filter(|e| e.kind == Ev::Off).map(|e| (*e, Flakes::of(e.cells).unwrap())).collect() }

    #[test]
    fn one_number_says_it_all() {
        for (k, of) in Stuff::ALL.into_iter().enumerate() {
            let f = Flakes { of, rgb: [k as u8, 255, 7], lost: (1 + k as u32 * 700).smaller(MOST), speed: 0.1 * k as f32, up: 12.7 - 0.1 * k as f32, how: [How::Broken, How::Raised, How::Glowing][k % 3] };
            let g = Flakes::of(f.pack()).unwrap();
            assert!((f.speed - g.speed).abs() + (f.up - g.up).abs() < 0.01);
            assert_eq!(Flakes { speed: 0., up: 0., ..f }, Flakes { speed: 0., up: 0., ..g });
        }
        assert_eq!(Flakes::of(63), None, "no such stuff");
        let much = Flakes { of: Stuff::Stone, rgb: [0; 3], lost: MOST * 9, speed: 99., up: 99., how: How::Broken };
        assert_eq!(Flakes::of(much.pack()).map(|f| (f.of, f.lost, f.how)), Some((Stuff::Stone, MOST, How::Broken)), "too much is cut short, and spoils nothing beside it");
    }

    /// A blade in a barrel gets wood out of it and nothing else, away from whoever struck, and no more than was in it.
    #[test]
    fn what_flies_is_of_what_was_struck() {
        for (kind, stuff) in [(ThingKind::Crate, Stuff::Wood), (ThingKind::Statue, Stuff::Stone)] {
            let mut w = World::lab(5);
            w.mobs.clear();
            w.player.face = 0.;
            let i = w.floor.add_thing(kind, w.player.x + 1.1, w.player.y, 0).id;
            w.events.clear();
            let cut = w.aimed(0., false);
            w.chip(i, 3, 0., cut);
            let took: u64 = w.events.iter().filter(|e| e.kind == Ev::Chip).map(|e| e.cells).sum();
            let off = offs(&w);
            let most = off.iter().filter(|o| o.1.how == How::Broken).max_by_key(|o| o.1.lost).expect("something came off");
            assert_eq!(most.1.of, stuff, "{kind:?}");
            assert!(off.iter().filter(|o| o.1.how == How::Broken).map(|o| o.1.lost as u64).sum::<u64>() <= took, "{kind:?}");
            assert_eq!(off.iter().any(|o| o.1.how == How::Glowing), stuff == Stuff::Stone, "iron strikes fire on stone and not on wood");
        }
    }

    /// A blow on a wall gives what lies in it there: in a room of bones mostly bone, in a mine wood, and iron strikes fire only on the hard.
    #[test]
    fn a_wall_gives_what_it_is_built_of() {
        for (biome, most) in [(Biome::Timber, Stuff::Wood), (Biome::Stone, Stuff::Stone), (Biome::Bone, Stuff::Bone)] {
            let mut w = World::lab(5);
            w.mobs.clear();
            for r in &mut w.floor.rooms { r.biome = biome; }
            let (mut n, mut of) = (0, 0);
            for along in 0..20 { for up in 1..12 {
                let i = w.floor.idx(w.player.x, w.player.y) as i32;
                let (y, mut x) = (i / w.floor.w, i % w.floor.w);
                while w.floor.tiles[(y * w.floor.w + x) as usize].open() { x -= 1; }
                w.events.clear();
                let m = crate::building::Meets { x, y, side: 0, along: along as f32 / 20., far: 1. };
                (w.player.x, w.player.y) = (x as f32 + 2., y as f32 + 0.5);
                w.mar(m, up as f32 * 0.2, 2.);
                let off = offs(&w);
                let f = off.iter().find(|o| o.1.how == How::Broken).expect("something came out").1;
                assert_eq!(off.iter().any(|o| o.1.how == How::Glowing), clash(Stuff::Iron, f.of, 1., 1.).born > 0., "{:?}", f.of);
                n += 1;
                of += (f.of == most) as i32;
            } }
            assert!(of * 2 > n, "{biome:?}: {of} of {n} were {most:?}");
        }
    }

    /// The smoke of powder hangs in the air of the place and thins out like any other, and what flies are the iron and the ash.
    #[test]
    fn a_bomb_leaves_smoke_and_no_picture_of_it() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let (x, y) = (w.player.x + 5., w.player.y);
        w.events.clear();
        w.boom(x, y);
        w.flakes_step(0);
        let ash = |w: &World| w.smoke.tiles().iter().map(|i| w.smoke.of_kind(0, *i as usize)).sum::<f32>() + w.billows().iter().map(|b| b.holds).sum::<f32>();
        let had = ash(&w);
        assert!(had > 0.5 * BOMB_SMOKE, "{had}");
        assert!(offs(&w).iter().any(|o| (o.1.of, o.1.how) == (Stuff::Iron, How::Glowing)) && offs(&w).iter().any(|o| (o.1.of, o.1.how) == (Stuff::Ash, How::Glowing)));
        w.fires.clear();
        for _ in 0..60 * 60 { w.smoke_step(); }
        assert!(ash(&w) < had * 0.2, "{} of {had}", ash(&w));
    }

    /// Dry stone gives dust under a runner, water gives water.
    #[test]
    fn a_foot_stirs_what_lies_there() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let (x, y) = (w.player.x, w.player.y);
        let mut step = |wet: bool| { if wet { for _ in 0..6 { w.lab_pour(Stuff::Oil, x, y); } } w.events.clear(); w.emit(if wet { Ev::Splash } else { Ev::Step }, x, y, 1.); w.flakes_step(0); offs(&w)[0].1 };
        assert_eq!(step(false).how, How::Raised);
        let f = step(true);
        assert_eq!((f.of, f.how), (Stuff::Oil, How::Broken));
    }
}
