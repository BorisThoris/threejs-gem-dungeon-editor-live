//! Two stuffs meet, and this is what it sounds like: footsteps, blows on furniture, things coming down. Nothing here knows
//! what a barrel is. Each stuff rings by its row in `gem_matter::ring`; a big thing is lower than a small one, what is
//! cracked is dull and beats against itself, what is hollow booms, and whatever is soft takes the ring out of what it meets.

use crate::dsp::{Pass::*, exp2};
use crate::patches::Kit;
use crate::shower::{S, Shower, rain};
use crate::voice::{Body, Src::*, T, Tone};
use gem_core::{Ev, Event, World, groan};
use gem_matter::breaks::Breaks;
use gem_matter::{Figure, Stuff, plan, ring::{Ring, Timbre}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Whole, Cracked, Hollow, /// Not struck but pulled along.
    Dragged, /// Full of water: dull and short.
    Soaked, /// Dried out: high, and it crackles.
    Parched, /// Frozen through: it rings like glass.
    Frozen }
const STATES: [State; 7] = [State::Whole, State::Cracked, State::Hollow, State::Dragged, State::Soaked, State::Parched, State::Frozen];

/// What touches what. An event has one number to say it in: `pack`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Touch {
    /// What is struck or stood on, and what does it.
    pub on: Stuff, pub by: Stuff, pub state: State,
    /// Of what is struck, or of whoever walks: 0 a rat, a half an arm's length of something, 1 a wall.
    pub size: f32, /// 0 to 1.
    pub force: f32, /// How much iron is hung on whoever walks, 0 to 1; or how much else came down with it.
    pub mail: f32,
}
impl Default for Touch { fn default() -> Self { Touch { on: Stuff::Stone, by: Stuff::Cloth, state: State::Whole, size: 0.5, force: 0.5, mail: 0. } } }
/// The float a touch is written over: its last 26 bits are free.
const PLAIN: f32 = 2.;
impl Touch {
    /// In the bits of a float, for a number of 26 bits is more than one holds exactly: what comes out is 2 or more, or for the last
    /// three states -2 or less, and never nothing or without end.
    pub fn pack(self) -> f32 {
        let q = |v: f32, n: f32| (v.clamp(0., 1.) * n).round() as u32;
        let n = q(self.force, 15.) | q(self.size, 15.) << 4 | (self.state as u32 & 3) << 8 | q(self.mail, 3.) << 10 | (self.on as u32 & 127) << 12 | (self.by as u32 & 127) << 19;
        let n = f32::from_bits(PLAIN.to_bits() | n);
        if self.state as u32 > 3 { -n } else { n }
    }
    /// Any number at all is something.
    pub fn of(n: f32) -> Touch {
        // A number nobody packed is taken as it stands.
        let k = if n.abs() < PLAIN { n.abs() as u32 } else { n.to_bits() & (1 << 26) - 1 };
        let stuff = |i: u32| Stuff::ALL[(i & 127) as usize % Stuff::ALL.len()];
        Touch { force: (k & 15) as f32 / 15., size: (k >> 4 & 15) as f32 / 15., state: STATES[((k >> 8 & 3) as usize + if n.is_sign_negative() { 4 } else { 0 }).min(STATES.len() - 1)], mail: (k >> 10 & 3) as f32 / 3., on: stuff(k >> 12), by: stuff(k >> 19) }
    }
}
/// How big something a unit across, or as tall as that, is for the ear.
pub fn size(units: f32) -> f32 { ((units.max(0.05) / 0.9).log2() * 0.22 + 0.5).clamp(0., 1.) }

/// How heavily somebody that tall treads.
fn weight(tall: f32) -> f32 { ((tall / 1.7).log2() * 0.9 + 0.45).clamp(0., 1.) }

/// What the ear makes of how far over rest, dried out and frozen something is. None: it is as it always was.
fn damp([wet, dry, cold]: [f32; 3]) -> Option<State> { if cold > 0.4 { Some(State::Frozen) } else if wet > 0.35 { Some(State::Soaked) } else if dry > 0.4 { Some(State::Parched) } else { None } }
/// The figure an event is about, for those that say one: what it was made as is known, if nobody saw which piece of it was met.
pub fn figure(w: &World, e: &Event) -> Option<Figure> {
    match e.kind {
        Ev::Chip | Ev::BarsGive | Ev::TrapBreaks => Figure::ALL.get(e.n as usize).copied(),
        Ev::Smash => Figure::ALL.get((e.cells as usize).checked_sub(1)?).copied(),
        Ev::DoorFall => w.floor.doors.iter().find(|d| { let c = d.center(); (c.0 - e.x).hypot(c.1 - e.y) < 1. }).map(|d| gem_core::doors::figure(&w.floor, d)),
        Ev::Parried => gem_core::Weapon::from_index((e.cells & 255) as usize).map(gem_core::seen::weapon),
        Ev::Swing => gem_core::Weapon::from_index(e.n as usize).map(gem_core::seen::weapon),
        Ev::Kill | Ev::BoneDown => w.mobs.iter().filter(|m| (m.x - e.x).hypot(m.y - e.y) < 0.5).map(|m| m.figure()).next(),
        _ => None,
    }
}
/// What an event says of what touched what, for those that go by this rule: the number `play` is given.
pub fn heard(w: &World, e: &Event) -> Option<f32> {
    let here = || { let g = w.underfoot(e.x, e.y); Touch { on: g.wet.unwrap_or(g.stuff), state: if g.cracked { State::Cracked } else if g.hollow { State::Hollow } else { State::Whole }, ..Touch::default() } };
    let thing = |f: Figure, force: f32| {
        let state = if let Some(s) = damp(w.dampness_at(e.x, e.y)) { s } else if w.worn_at(e.x, e.y) > 0.45 { State::Cracked } else if groan::hollow(f) { State::Hollow } else { State::Whole };
        // What stands there may have become something else.
        let on = w.floor.things.iter().filter(|t| (t.x - e.x).hypot(t.y - e.y) < 0.7).find_map(|t| w.props.iter().find(|p| p.thing == t.id)).map_or_else(|| groan::mostly(f), |p| p.body.mostly(f));
        Touch { on, by: Stuff::Iron, state, size: size(plan(f).size.1), force, mail: 0. }
    };
    Some(match e.kind {
        Ev::Step | Ev::Splash => Touch { size: weight(1.7), force: if e.n > 0.5 { 1. } else { 0.27 }, ..here() },
        Ev::Jump => Touch { size: weight(1.7), force: (e.n / 6.).clamp(0.35, 0.9), ..here() },
        Ev::Land => Touch { size: weight(1.7), force: (e.n / 11.).clamp(0.2, 1.), ..here() },
        Ev::Tread | Ev::WardenStep => {
            let m = w.mobs.iter().find(|m| m.id as u64 == e.cells)?;
            let foot = e.n.abs();
            // One that is half gone comes down hard on what is left of it.
            let force = if m.mode == gem_core::Mode::Chase { 0.6 } else { 0.4 } + if foot < 0.5 { 0.3 } else { 0. };
            let at = here();
            Touch { by: m.foot(w.tread.left(m.id)), state: if e.n < 0. { State::Dragged } else { at.state }, size: weight(plan(m.figure()).size.1), force, mail: m.armour(), ..at }
        }
        Ev::Chip => thing(*Figure::ALL.get(e.n as usize)?, 0.3 + e.cells as f32 / 170.),
        Ev::Smash => { let t = thing(*Figure::ALL.get((e.cells as usize).checked_sub(1)?)?, 1.); Touch { on: if e.n >= 2. { *Stuff::ALL.get(e.n as usize - 2)? } else { t.on }, ..t } }
        Ev::DoorFall => { let d = w.floor.doors.iter().find(|d| { let c = d.center(); (c.0 - e.x).hypot(c.1 - e.y) < 1. })?; Touch { state: State::Whole, ..thing(gem_core::doors::figure(&w.floor, d), 1.) } }
        // Its fist on its own breastplate: a big hollow thing of iron, and duller when much of it is gone. Each fifth is harder.
        Ev::Knock => {
            let worn = w.mobs.iter().any(|m| Some(m.kind) == e.mob && !m.body.skin.is_empty() && (m.body.left as f32) < 0.6 * m.body.skin.len() as f32);
            Touch { on: Stuff::Iron, by: Stuff::Iron, state: if worn { State::Cracked } else { State::Hollow }, size: 0.75, force: if (e.n as u32).is_multiple_of(5) { 1. } else { 0.7 }, mail: 0. }
        }
        // Something heavier than the Warden, against the rock and from under it.
        Ev::Answers => Touch { on: Stuff::Stone, by: Stuff::Iron, state: State::Hollow, size: 1., force: 1., mail: 0. },
        // A piece of something, on whatever lies there.
        Ev::PieceDown => {
            let at = here();
            Touch { on: *Stuff::ALL.get(e.n as usize)?, by: at.on, state: if at.state == State::Hollow { State::Hollow } else { State::Whole }, size: crate::heap::weighs(e.cells as f32), force: e.n.fract() * 1.2, mail: 0. }
        }
        // How much of it goes, goes by how big it was.
        Ev::ComesApart => { let size = crate::heap::weighs(e.cells as f32); Touch { on: *Stuff::ALL.get(e.n as usize)?, by: here().on, size, force: 0.35 + 0.65 * size, state: damp(gem_core::soaking::damp_of(e.n)).unwrap_or(State::Whole), ..Touch::default() } }
        Ev::GroundGives => Touch { on: gem_core::tread::laid(w.floor.built_at(w.floor.idx(e.x, e.y))).0, state: State::Hollow, size: 0.9, force: 1., ..Touch::default() },
        // How big it is, it says by what it weighs or by how high it is.
        Ev::Groan => Touch { on: *Stuff::ALL.get(e.n as usize)?, by: Stuff::Stone, size: if e.cells > 0 { crate::heap::weighs(e.cells as f32) } else { size(e.h) }, force: e.n.fract(), ..Touch::default() },
        Ev::Holds => Touch { on: *Stuff::ALL.get(e.n as usize)?, by: Stuff::Stone, size: 0.9, force: 0.5, ..Touch::default() },
        // Force is how long it has: a quarter of a second to each of its fifteen steps.
        Ev::Creak => Touch { on: (e.cells as usize).checked_sub(1).and_then(|s| Stuff::ALL.get(s)).copied().unwrap_or(Stuff::Wood), size: if e.cells > 0 { 0.9 } else { 0.5 }, force: e.n / GIVES, ..Touch::default() },
        Ev::PillarGives => {
            let on = w.floor.things.iter().filter(|t| (t.x - e.x).hypot(t.y - e.y) < 0.3).find_map(gem_core::props::stance).map_or(Stuff::Stone, |s| groan::mostly(s.0));
            Touch { on, size: 0.8, force: e.n / GIVES, ..Touch::default() }
        }
        // One tile of it: a wall as high as a door is and as thick as it stands, a roof as thick as a slab, from as high as it hung.
        Ev::WallFall | Ev::RoofFall => {
            let i = w.floor.idx(e.x, e.y);
            let on = w.floor.faced(i);
            let (thick, high) = if e.kind == Ev::WallFall { (gem_core::map::DOOR_H, gem_core::map::DOOR_H * 0.5) } else { (SLAB, (w.floor.ceil_at(e.x, e.y) - w.floor.ground_at(e.x, e.y)).clamp(1., 8.)) };
            Touch { on, by: Stuff::Stone, size: crate::heap::weighs(thick * GRAINS * on.weighs()), force: ((2. * 14. * high).sqrt() / 12.).min(1.), ..Touch::default() }
        }
        // In its grooves in the wall. The bigger the opening the bigger what fills it.
        Ev::DoorOpen | Ev::DoorShut => {
            let d = w.floor.doors.iter().find(|d| { let c = d.center(); (c.0 - e.x).hypot(c.1 - e.y) < 0.1 })?;
            let f = gem_core::doors::figure(&w.floor, d);
            let i = w.floor.idx(e.x, e.y);
            let mass = plan(f).slots.iter().map(|s| s.stuff.weighs()).sum::<f32>() * d.tiles().count() as f32;
            Touch { on: groan::mostly(f), by: w.floor.faced(i), size: crate::heap::weighs(mass), force: 0.5, ..Touch::default() }
        }
        Ev::Hit | Ev::Kick => {
            let m = gem_core::blow::Met::of(e.cells)?;
            let size = if e.kind == Ev::Kick { 0.32 + 0.60 * e.n.clamp(0., 1.) } else { 0.4 };
            Touch { on: m.on, by: m.by, size, force: m.force, state: damp(w.dampness_at(e.x, e.y)).unwrap_or(State::Whole), ..Touch::default() }
        }
        Ev::Chest => { let f = w.floor.things.iter().filter(|t| (t.x - e.x).hypot(t.y - e.y) < 0.1).find_map(gem_core::props::stance).map_or(Figure::Chest, |s| s.0); Touch { by: Stuff::Iron, ..thing(f, 0.5) } }
        // Something let go of has landed.
        Ev::Clang if e.h < 0.1 && e.cells == 0 && e.mob.is_none() => {
            let by = w.lost.iter().find(|l| (l.at.0 - e.x).hypot(l.at.1 - e.y) < 0.3).map_or(Stuff::Iron, |l| l.body.mostly(l.figure));
            Touch { by, size: 0.35, force: 0.5, ..here() }
        }
        // Of what is under it, or of the wall a shot goes into. How much of it goes is the event's own number.
        Ev::FlagCrack | Ev::FlagFall | Ev::GroundCracks => { let at = here(); Touch { state: State::Hollow, size: 0.7, force: if e.kind == Ev::FlagCrack { 0.3 } else if e.kind == Ev::FlagFall { 0.8 } else { e.n }, ..at } }
        Ev::WallOpen => Touch { on: w.floor.faced(w.floor.idx(e.x, e.y)), by: Stuff::Stone, size: 0.9, force: 0.8, ..Touch::default() },
        Ev::Puff => Touch { on: if e.h > 0.06 { w.floor.faced(w.floor.idx(e.x, e.y)) } else { here().on }, by: Stuff::Iron, size: 0.4, force: (e.n / 1.7).clamp(0.3, 1.), ..Touch::default() },
        Ev::EdgeGoes => Touch { on: *Stuff::ALL.get(e.n as usize)?, by: Stuff::Iron, size: 0.2, force: 0.5, ..Touch::default() },
        Ev::IceBreaks => Touch { on: Stuff::Ice, by: here().on, size: crate::heap::weighs(e.n * 12.), force: 0.4 + (e.n / 60.).clamp(0., 0.6), ..Touch::default() },
        Ev::Idle => Touch { by: *Stuff::ALL.get(e.n as usize)?, on: *Stuff::ALL.get(e.cells as usize)?, ..Touch::default() },
        Ev::Drip => return Some(crate::drop::heard(e)),
        Ev::Sings => return Some(crate::birds::heard(e)),
        _ => return None,
    }.pack())
}

pub(crate) fn body(t: Timbre) -> Body {
    match t { Timbre::Bell => Body::Bell, Timbre::Crystal => Body::Crystal, Timbre::Glass => Body::Glass, Timbre::Wood => Body::Wood, Timbre::Stone => Body::Stone, Timbre::Iron => Body::Iron, Timbre::Bone => Body::Bone, Timbre::Skin => Body::Skin }
}
/// Whether it closes over what falls into it. Some of what once ran has gone hard, and that is stone; and what lies in heaps only
/// takes the blow.
pub(crate) fn runs(s: Stuff) -> bool { s.row().flow.is_some() && s.row().warmth.melts.is_none() && s.ring().hard < 0.5 && gem_matter::bank::rests(s).is_none() }
/// How thick a slab of roof is, in tiles, and how many grains fill a tile.
const SLAB: f32 = 0.35;
const GRAINS: f32 = 1. / (gem_matter::GRAIN * gem_matter::GRAIN * gem_matter::GRAIN);
/// The longest warning there is, in seconds.
pub const GIVES: f32 = 3.75;
/// What a stuff of this size and in this state is pitched at, and how long it lasts when `with` is against it.
fn bend(r: Ring, with: Ring, state: State, size: f32) -> (f32, f32) {
    let (f, d) = (r.pitch * exp2(1.2 - 2.4 * size), r.decay * (0.7 + 0.8 * size) * (0.35 + 0.65 * with.hard));
    match state { State::Whole | State::Dragged => (f, d), State::Cracked => (f * 0.94, d * 0.5), State::Hollow => (f * 0.72, d * 1.35),
        State::Soaked => (f * 0.8, d * 0.3), State::Parched => (f * 1.16, d * 0.75), State::Frozen => (f * 1.35, d * 1.5) }
}

/// The ring of what is struck or broken as it is now, by what it has drunk. Water in it dulls it. Frozen, what would give or splinter
/// has ice all through it, and that is what is heard: three parts of its pitch are the ice's.
pub(crate) fn as_is(t: Touch) -> Ring {
    let r = t.on.ring();
    let drinks = matches!(t.on.breaks(), Breaks::Splinters | Breaks::Gives);
    match t.state {
        State::Frozen if drinks => { let ice = Stuff::Ice.ring(); Ring { timbre: ice.timbre, pitch: ice.pitch * (r.pitch / ice.pitch).powf(0.25), decay: ice.decay, grit: r.grit.max(ice.grit), hard: r.hard.max(ice.hard), ..r } }
        State::Soaked => Ring { pitch: r.pitch * 0.8, decay: r.decay * 0.4, grit: r.grit * 0.2, hard: r.hard * 0.8, ..r },
        State::Parched => Ring { pitch: r.pitch * 1.16, grit: (r.grit * 2.).max(0.4), ..r },
        _ => r,
    }
}
impl State {
    /// How much higher it is and how much longer it goes on by itself than as it was made.
    fn bends(self) -> (f32, f32) {
        match self { State::Whole | State::Dragged => (1., 1.), State::Cracked => (0.94, 0.35), State::Hollow => (0.86, 1.), State::Soaked => (0.8, 0.3), State::Parched => (1.16, 0.8), State::Frozen => (1.35, 1.6) }
    }
}
/// Seconds two are against each other: longer the softer, the heavier and the slower they are.
fn meets(a: Ring, b: Ring, size: f32, force: f32) -> f32 {
    let pair = 2. / (1. / a.hard + 1. / b.hard);
    0.0006 * (0.12 + 1.2 * size) * (1. + 7. * (1. - pair).powi(2)) * (0.25 / (0.05 + force)).powf(0.2)
}
/// The ring of what is struck: of the very piece if that is known, and otherwise of any of its stuff and size, at `f`.
fn rings(k: &mut Kit, t: Touch, (f, d): (f32, f32), bright: f32, g: f32, at: f32) {
    let on = t.on.ring();
    let Some(m) = k.form else { return k.hit(body(on.timbre), f, bright, d, g, at) };
    let (up, long) = t.state.bends();
    // A hand, a floor or a body against it takes the ring out of it, and out of a light thing sooner.
    k.t(Tone { src: Shape(m.parts, bright.min(1.)), f: m.f * up, d: (d * 1.6).max(0.03), tap: meets(on, t.by.ring(), m.size, t.force), own: (m.own * long).max(1.), amp: g * 1.15, at, loose: 0.03, ..T });
}
/// What was struck there, as far as its piece tells, by that and so hard. None if nobody knows what piece it was.
pub fn piece(k: &Kit, by: Stuff, force: f32) -> Option<Touch> { k.form.map(|m| Touch { on: m.of[0].0, by, size: m.size, force, ..Touch::default() }) }

/// One knock, `g` loud, `at` seconds from now.
pub fn strike(k: &mut Kit, t: Touch, g: f32, at: f32) {
    let (on, by) = (t.on.ring(), t.by.ring());
    if runs(t.on) { return splash(k, t.on, g, at); }
    let (f, d) = bend(on, by, t.state, t.size);
    let bright = (0.25 + 0.65 * by.hard) * match t.state { State::Cracked => 0.7, State::Soaked => 0.35, State::Frozen => 1.25, _ => 1. };
    rings(k, t, (f, d), bright, g, at);
    // The other half of it, or the same one again a shade off, which beats.
    if t.state == State::Cracked { k.hit(body(on.timbre), f * 1.09, bright, d * 0.8, g * 0.6, at + 0.004); }
    if by.hard > 0.5 { let (f, d) = bend(by, on, State::Whole, 0.35); k.hit(body(by.timbre), f, 0.4 + 0.4 * on.hard, d, 0.35 * g, at + 0.002); }
    if t.state == State::Hollow { k.t(Tone { f: f * 0.62, to: f * 0.5, slide: 0.05, d: 0.09 + 0.12 * t.size, amp: 0.55 * g, at, send: 0.8, loose: 0.03, ..T }); }
    // The water in it is slapped out; ice in it breaks.
    if t.state == State::Soaked { k.t(Tone { src: Noise, pass: Some(Low), c: 900., cto: 260., ct: 0.05, a: 0.003, d: 0.1, amp: 0.5 * g, at, ..T }); }
    if t.state == State::Frozen { k.hit(Body::Glass, f * 2.4, 0.9, 0.1, 0.4 * g, at + 0.003); }
    let crumbs = match t.state { State::Cracked => on.grit * 1.7, State::Soaked => on.grit * 0.2, State::Parched => (on.grit * 2.).max(0.4), State::Frozen => on.grit.max(0.5), _ => on.grit };
    if crumbs > 0.08 { k.grit(90. + 260. * crumbs, 1300. + 1500. * on.hard, 0.01 + 0.05 * crumbs * t.size, 0.05 + 0.12 * t.size, 0.55 * g * crumbs.min(1.), at + 0.004); }
}
/// The one and then the other, each with a hand on it: two knocks that go nowhere.
pub fn dull(k: &mut Kit, t: Touch) {
    for (i, s) in [t.by, t.on].into_iter().enumerate() {
        let r = s.ring();
        k.hit(body(r.timbre), (r.pitch * 0.5).clamp(90., 900.), 0.12, (r.decay * 0.25).clamp(0.03, 0.07), 0.5 - 0.12 * i as f32, 0.13 * i as f32);
    }
}
/// What runs, trodden on or fallen into: thick stuff is duller and slower.
fn splash(k: &mut Kit, s: Stuff, g: f32, at: f32) {
    // Oil and what is thicker holds together.
    let thick = s.row().flow.map_or(0., |f| ((f.stands - 0.35) / 0.65).clamp(0., 1.).sqrt());
    let up = 1. - 0.45 * thick;
    k.t(Tone { src: Noise, pass: Some(Band), c: 1250. * up, cto: 420. * up, ct: 0.14, q: 0.9, a: 0.006, d: 0.22, amp: 0.6 * g, at, ..T });
    for i in 0..3 { let f = (500. + 900. * k.roll()) * up; k.t(Tone { f, to: f * 1.9, slide: 0.03, d: 0.07, amp: 0.16 * g, at: at + 0.05 + i as f32 * 0.05, loose: 0.2, ..T }); }
}

/// A foot comes down: weight, then what it stands on, then what hangs on whoever it is.
pub fn foot(k: &mut Kit, t: Touch) {
    if t.state == State::Dragged { return scrape(k, t, 0.3 + 0.25 * t.size); }
    let g = 0.27 + 0.73 * t.force;
    let (on, by) = (t.on.ring(), t.by.ring());
    let heavy = t.size * t.size;
    k.t(Tone { f: 118. - 50. * t.size, to: 60. - 26. * t.size, slide: 0.02 + 0.02 * heavy, d: 0.05 + 0.22 * heavy, amp: g * (0.14 + 1.15 * heavy), send: 0.3, loose: 0.06, ..T });
    if runs(t.on) { splash(k, t.on, g, 0.); } else {
        // A floor is as big as it is; the foot only picks how much of it speaks. A hollow one is boards.
        let (f, d) = bend(on, by, t.state, 0.62 - 0.25 * (1. - t.size));
        let soft = 0.25 + 0.75 * on.hard.max(by.hard);
        k.t(Tone { src: Strike(body(on.timbre), 0.25 + 0.4 * by.hard), f: f * (1. + 0.1 * t.force), d, amp: 0.95 * g * soft, loose: 0.08, ..T });
        if t.state == State::Hollow { k.t(Tone { f: f * 0.8, to: f * 0.62, slide: 0.03, d: 0.08, amp: 0.3 * g, loose: 0.08, ..T }); }
        if t.state == State::Cracked { k.grit(200., 1900., 0.03, 0.2, 0.5 * g, 0.03); }
        // Earth and ash give under a sole; stone only scuffs.
        k.t(Tone { src: Noise, pass: Some(Low), c: 380. + 1500. * on.hard, cto: 240. + 500. * on.hard, ct: 0.05, a: 0.004, d: 0.045 + 0.05 * (1. - on.hard), amp: g * (0.25 + 0.55 * (1. - on.hard)), loose: 0.1, ..T });
        if on.grit > 0.15 { k.t(Tone { src: Grit(200. + 700. * on.grit), pass: Some(Band), c: 1300. + 900. * on.hard, q: 1., a: 0.006, h: 0.02 * on.grit, d: 0.08, amp: 0.5 * g * on.grit, at: 0.015, loose: 0.12, ..T }); }
        // A bare claw or a shod heel has a sound of its own.
        if by.hard > 0.4 { let (f, d) = bend(by, on, State::Whole, 0.15 + 0.45 * t.size); k.t(Tone { src: Strike(body(by.timbre), 0.5), f, d: d * 0.8, amp: 0.4 * g * by.hard, loose: 0.14, ..T }); }
    }
    mail(k, t.mail, g, t.size);
}
/// Plates on whoever moves, the fewer the less.
pub fn mail(k: &mut Kit, much: f32, g: f32, size: f32) {
    if much < 0.05 { return; }
    let r = Stuff::Iron.ring();
    for i in 0..1 + (much * 1.5) as i32 { let f = r.pitch * exp2(1. - size + 0.9 * k.roll()); k.hit(Body::Iron, f, 0.35, 0.05 + 0.11 * size, 0.24 * g * much, 0.03 + 0.05 * i as f32); }
}

/// Dragged along: what the two of them wear off each other.
pub fn scrape(k: &mut Kit, t: Touch, secs: f32) {
    let (on, by) = (t.on.ring(), t.by.ring());
    let g = 0.3 + 0.5 * t.force;
    k.t(Tone { src: Noise, pass: Some(Band), c: 500. + 1500. * on.hard * by.hard, cto: 420. + 900. * on.hard, ct: secs, q: 1.3, a: secs * 0.4, h: secs * 0.2, d: secs * 0.6, amp: 0.7 * g, loose: 0.1, ..T });
    k.grit(70. + 200. * on.grit, 900. + 1400. * on.hard, secs * 0.6, secs * 0.5, 0.6 * g * (0.3 + on.grit), 0.02);
    if by.hard > 0.8 { k.hit(body(by.timbre), by.pitch * 1.6, 0.3, 0.12, 0.12 * g, secs * 0.3); }
    // Slow and dry it catches and lets go again.
    let stick = (on.stick * by.stick).sqrt() * (1.3 - 0.9 * t.force);
    if stick > 0.35 { rain(k, Shower { rate: 20. + 40. * t.force, end: 24. + 60. * t.force, secs: secs * 0.8, lo: by.pitch * exp2(0.8 - 1.2 * t.size), hi: by.pitch * exp2(2.2 - 1.2 * t.size), ring: 0.03, second: 0.6, beat: 0.85, ..S }, 0.9 * g * stick, secs * 0.1, 0.); }
    mail(k, t.mail, g, t.size);
}

/// It comes down in pieces, `n` of them over so many seconds, each its own size.
pub fn tumble(k: &mut Kit, t: Touch, n: usize, secs: f32, g: f32) {
    let r = t.on.ring();
    for i in 0..n {
        let (f, d) = bend(r, t.by.ring(), State::Whole, (t.size - 0.15 + 0.3 * k.roll()).clamp(0., 1.));
        let at = secs * (i as f32 + 0.6 * k.roll()) / n as f32;
        k.hit(body(r.timbre), f, 0.7, d, g * (1. - 0.4 * i as f32 / n as f32), at);
    }
}

/// Two hard faces do not meet once: they chatter for a hundredth of a second.
pub(crate) fn chatters(k: &mut Kit, f: f32, g: f32) { rain(k, Shower { rate: 420., end: 90., secs: 0.014, lo: (f * 3.).min(5000.), hi: (f * 14.).min(11000.), ring: (1.5 / f).min(0.004), second: 0., tilt: 1.2, ..S }, 0.8 * g, 0., 0.); }

/// A piece of something comes down on something: its weight, its own ring, what the ground says to that, and what comes off.
/// `run`: how many came just before it.
pub fn lands(k: &mut Kit, t: Touch, run: u32) {
    if t.state == State::Dragged { return scrape(k, t, 0.34); }
    let (on, by) = (t.on.ring(), t.by.ring());
    let heavy = t.size * t.size;
    let g = hard(t) * (0.45 + 0.85 * t.size) / (1. + 0.09 * run.min(12) as f32).sqrt();
    // Once it is a clatter nobody hears each one's dust and crumbs, and they would take every voice there is.
    let clatter = run >= 3;
    let wet = runs(t.by);
    // Only what weighs something is felt in the floor.
    if heavy > 0.08 { k.t(Tone { f: 170. - 70. * t.size, to: 74. - 32. * t.size, slide: 0.03 + 0.03 * heavy, d: 0.06 + 0.22 * heavy, amp: g * (0.12 + 0.48 * heavy), drive: 0.2 * heavy, send: 0.4, loose: 0.06, ..T }); }
    if wet { plunge(k, t, g, clatter); }
    // What is soft makes no sound of its own, only of what it falls on.
    // And what rings long would drown what only knocks.
    let ring = if on.hard < 0.2 { 0.25 } else { 0.85 } * if wet { 0.35 } else { 1. } * (0.2 / on.decay.max(0.2)).sqrt();
    let with = if wet { on } else { by };
    // A block is lower than a chip, but not so low that nothing of its stuff is left on a small speaker.
    let f = on.pitch * exp2(1.1 - 1.1 * t.size);
    let d = on.decay * (0.7 + 0.8 * t.size) * (0.35 + 0.65 * with.hard) * (1. + 2.2 * on.own / (on.own + 40.));
    // The softer of the two has the say in how long they are against each other, and so in what is set ringing.
    let tap = meets(on, with, t.size, t.force);
    let (src, f, own, other) = match k.form { Some(m) => (Shape(m.parts, 1.), m.f, m.own, 1.), None => (Strike(body(on.timbre), 1.), f, on.own, 1.26) };
    k.t(Tone { src, f, d, tap, own, amp: 1.5 * g * ring, loose: 0.07, ..T });
    if on.hard < 0.2 { k.t(Tone { src: Noise, pass: Some(Low), c: 420., cto: 180., ct: 0.05, a: 0.003, d: 0.07 + 0.08 * t.size, amp: 0.6 * g, loose: 0.1, ..T }); }
    if wet { return; }
    if on.hard.min(by.hard) > 0.6 && !clatter { chatters(k, f, g); }
    if t.state == State::Hollow { k.t(Tone { f: 128. - 44. * t.size, to: 84. - 30. * t.size, slide: 0.04, d: 0.1 + 0.16 * t.size, amp: 0.55 * g, send: 0.8, loose: 0.05, ..T }); }
    if !clatter { crate::shower::bends(k, t, g); }
    // It comes down on one end and then on the other. In a heap of them nobody can tell.
    if t.size > 0.3 && !clatter { let at = 0.05 + 0.13 * t.size; k.t(Tone { src, f: f * other, d: d * 0.8, tap, own, amp: 0.8 * g * ring, at, loose: 0.12, ..T }); }
    // The flat of something big: a slap, well over what a small speaker leaves out.
    if heavy > 0.3 { k.t(Tone { src: Noise, pass: Some(Low), c: (on.pitch * 4.5).clamp(500., 4000.), cto: on.pitch * 0.9, ct: 0.06, a: 0.002, d: 0.1 + 0.12 * heavy, amp: 0.95 * g * heavy, send: 0.5, loose: 0.1, ..T }); }
    if on.grit > 0.08 && !clatter { k.grit(80. + 240. * on.grit, 1000. + 1500. * on.hard * (1.2 - t.size), 0.02 + 0.1 * t.size, 0.08 + 0.3 * t.size, 0.6 * g * on.grit.sqrt(), 0.01); }
    // Dust, pressed out from under it.
    if heavy > 0.3 && !clatter { k.t(Tone { src: Noise, pass: Some(Low), c: 900., cto: 170., ct: 0.3, a: 0.03, d: 0.35 + 0.5 * heavy, amp: 0.4 * g * heavy, send: 0.6, ..T }); }
    // And all the others, as one.
    if t.mail > 0.2 {
        k.t(Tone { src: Noise, pass: Some(Band), c: on.pitch * 1.6, cto: on.pitch * 0.8, ct: 0.15, q: 1.1, a: 0.01, d: 0.16, amp: 0.4 * g * t.mail, at: 0.02, loose: 0.15, ..T });
        k.grit(70. + 160. * t.mail, on.pitch * 3.2, 0.05, 0.14, 0.7 * g * t.mail * (0.3 + 0.7 * on.hard), 0.02);
    }
}
/// How loud what comes down that hard is. What only rocks where it lies is far under what has fallen.
pub fn hard(t: Touch) -> f32 { 0.08 + 0.92 * t.force }
/// Into something that runs: it opens, and closes over it. On what is hot enough it is mostly hiss.
fn plunge(k: &mut Kit, t: Touch, g: f32, clatter: bool) {
    splash(k, t.by, g * (0.6 + 0.9 * t.size), 0.);
    if clatter { return; }
    if t.size > 0.35 {
        let f = 260. - 130. * t.size;
        k.t(Tone { f, to: f * 2.2, slide: 0.14, a: 0.03, d: 0.16 + 0.12 * t.size, amp: 0.6 * g * t.size, at: 0.07, loose: 0.1, ..T });
        k.t(Tone { src: Noise, pass: Some(Band), c: 700., cto: 260., ct: 0.3, q: 0.7, a: 0.08, h: 0.05, d: 0.3 + 0.4 * t.size, amp: 0.55 * g * t.size, at: 0.09, ..T });
    }
    if gem_matter::bank::sears(t.by) {
        k.t(Tone { src: Noise, pass: Some(High), c: 3400., cto: 5200., ct: 0.4, a: 0.02, h: 0.08, d: 0.45 + 0.4 * t.size, amp: 0.3 * g, ..T });
        k.grit(150., 3800., 0.15, 0.4, 0.5 * g, 0.04);
    }
}

/// How far gone something is when it begins to creak, and when its cracks begin to run together.
const CREAKS: f32 = 0.5;
const RUNS: f32 = 0.9;
/// How much a stuff has to catch on itself to creak: what catches less grinds.
const CATCHES: f32 = 0.45;
/// On its way to coming down; `force` is how far, 0 to 1. First it only ticks, and lets a little sand go. Then what catches on itself
/// creaks, what does not grinds, and what rings sings two notes that beat. At the last its cracks run together, and whoever hears that
/// has no time left. What is big does it low.
pub fn groan(k: &mut Kit, t: Touch) {
    let (r, gone) = (t.on.ring(), t.force);
    let g = 0.2 + 0.7 * gone * gone.sqrt();
    let low = exp2(0.8 - 1.6 * t.size);
    let f = r.pitch * low;
    for i in 0..1 + (2.4 * gone) as i32 { let (up, at) = (1.1 + 0.6 * k.roll(), (0.05 + 0.24 * i as f32) * (0.7 + 0.6 * k.roll())); k.hit(body(r.timbre), f * up, 0.4 + 0.4 * gone, r.decay * 0.8, 0.5 * g, at); }
    if r.grit > 0.1 { k.grit(30. + 110. * gone, 1500., 0.1 + 0.25 * gone, 0.3, 0.5 * g * r.grit.max(0.3), 0.1); }
    if gone >= CREAKS {
        // 0 where it begins, 1 at the end.
        let more = (gone - CREAKS) / (1. - CREAKS);
        if matches!(r.timbre, Timbre::Crystal | Timbre::Glass | Timbre::Bell) {
            // Two of it a hair apart: the closer to the end, the wider and the quicker they beat.
            for f in [f * 0.5, f * (0.502 + 0.01 * gone)] { k.t(Tone { f, a: 0.12, h: 0.3, d: 0.5, amp: 0.12 * g, vib: (5. + 6. * gone, 0.12 * gone), send: 1.4, ..T }); }
        } else if r.stick >= CATCHES {
            // It slips and catches, quicker as it goes; the second begins before the first is done.
            for i in 0..1 + (1.6 * more) as i32 {
                let (up, at) = (0.9 + 0.35 * k.roll(), 0.32 * i as f32);
                rain(k, Shower { rate: 16. + 10. * more, end: 34. + 40. * more, secs: 0.4 + 0.25 * more, lo: f * up, hi: f * 2.8 * up, ring: 0.03, second: 0.7, beat: 0.92, ..S }, 1.5 * r.stick * g, at, 0.);
            }
        } else {
            k.t(Tone { src: Noise, pass: Some(Low), c: 140. * low, cto: (200. + 200. * gone) * low, ct: 0.4, q: 2., a: 0.06, h: 0.15 + 0.4 * gone, d: 0.25, amp: 0.8 * g, ..T });
        }
    }
    if gone >= RUNS { rain(k, Shower { rate: 9., end: 90., secs: 0.8, lo: f * 1.5, hi: (r.pitch * 7.).min(9000.), ring: 0.02 + 0.06 * r.decay, ..S }, 1.4 * g, 0.1, 0.); }
}
/// It has found its rest: it comes down on what bears it, once and low, breathes out, and the last sand trickles. Nothing in it creaks
/// and nothing rises, so that nobody takes it for the warning.
pub fn settles(k: &mut Kit, t: Touch) {
    let r = t.on.ring();
    let f = r.pitch * exp2(0.6 - 1.6 * t.size);
    k.t(Tone { f: 96. - 30. * t.size, to: 52. - 12. * t.size, slide: 0.09, a: 0.004, d: 0.35, amp: 0.7, send: 0.8, ..T });
    k.hit(body(r.timbre), f, 0.5, r.decay * 1.2, 0.8, 0.);
    k.t(Tone { src: Noise, pass: Some(Low), c: 620., cto: 150., ct: 0.45, q: 0.8, a: 0.05, h: 0.05, d: 0.5, amp: 0.45, at: 0.07, send: 0.8, ..T });
    if r.grit > 0.1 { rain(k, Shower { rate: 60., end: 4., secs: 1.1, lo: r.pitch * 1.6, hi: (r.pitch * 7.).min(9000.), ring: 0.014, ratio: 2., second: 0.4, tilt: 1.6, ..S }, 0.8 * r.grit.sqrt(), 0.25, 0.); }
}
/// It has had too much, and this is how long it lasts: slow at first, then crack upon crack, and the last where it goes.
pub fn gives(k: &mut Kit, t: Touch) {
    let r = t.on.ring();
    let long = (t.force * GIVES).max(0.4);
    let low = exp2(0.8 - 1.6 * t.size);
    if matches!(r.timbre, Timbre::Wood | Timbre::Iron) {
        let f = r.pitch * 0.3 * low;
        for (from, to, h, amp, at) in [(1., 1.35, 0.5, 0.4, 0.), (0.8, 1.9, 0.42, 0.62, 0.5)] { k.creak(f * from, f * to, r.pitch * 2.8 * low, long * h, amp, long * at); }
    } else {
        k.t(Tone { src: Noise, pass: Some(Low), c: 130., cto: 360., ct: long * 0.8, q: 2.2, a: 0.25 * long, h: 0.62 * long, d: 0.25, amp: 0.5, ..T });
        k.creak(46., 74., 270., 0.8 * long, 0.4, 0.05);
    }
    let n = 3 + (3. * long) as i32;
    for i in 0..n {
        let u = (i as f32 + 0.35) / n as f32;
        let up = (1.5 - 0.6 * u) * (0.85 + 0.3 * k.roll());
        k.t(Tone { src: Strike(body(r.timbre), 0.5 + 0.35 * u), f: r.pitch * up * low, d: r.decay * (0.7 + 0.5 * u), amp: 0.35 + 0.6 * u, at: long * u.sqrt(), loose: 0.03, ..T });
    }
    if r.grit > 0.1 { k.t(Tone { src: Grit(60. + 150. * r.grit), pass: Some(Band), c: 1500., q: 1.6, a: 0.6 * long, h: 0.35 * long, d: 0.3, amp: 0.9 * r.grit, loose: 0.1, ..T }); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_goes_through_one_number_and_back() {
        for on in Stuff::ALL { for by in Stuff::ALL { for state in STATES {
            let t = Touch { on, by, state, size: 0.6, force: 0.2, mail: 1. };
            assert_eq!(Touch::of(t.pack()), t);
        } } }
        for n in [-3., 1e9, f32::NAN, f32::INFINITY] { let t = Touch::of(n); assert!(t.size <= 1. && t.force <= 1.); }
    }

    /// Walking on slag that had gone hard used to splash.
    #[test]
    fn what_has_gone_hard_is_not_splashed_in() {
        assert!(!runs(Stuff::Clinker) && !runs(Stuff::Ice) && runs(Stuff::Slag) && runs(Stuff::Water));
        assert!([Stuff::Sand, Stuff::Gravel, Stuff::Earth].iter().all(|s| !runs(*s)), "nothing splashes in a heap");
    }

    #[test]
    fn size_wear_and_what_it_meets_bend_the_ring() {
        let r = Stuff::Iron.ring();
        let (soft, hard) = (Stuff::Cloth.ring(), Stuff::Stone.ring());
        assert!(bend(r, hard, State::Whole, 0.9).0 < bend(r, hard, State::Whole, 0.2).0 * 0.5, "big is low");
        assert!(bend(r, soft, State::Whole, 0.5).1 < bend(r, hard, State::Whole, 0.5).1 * 0.5, "cloth stops it");
        let of = |s| bend(r, hard, s, 0.5);
        assert!(of(State::Cracked).1 < of(State::Whole).1 && of(State::Hollow).1 > of(State::Whole).1 && of(State::Hollow).0 < of(State::Whole).0);
        assert!(size(0.3) < size(0.9) && size(0.9) < size(1.9) && size(3.) <= 1.);
    }
}
