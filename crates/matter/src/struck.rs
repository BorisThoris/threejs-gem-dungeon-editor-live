//! How whoever is struck gives: a push goes into the bone it meets, through its joints into the ones next to it, and is taken up by
//! muscles, feet and weight until the body is back where the rules have it.
//!
//! Only for the picture. The rules hold whoever is struck still for a moment and then let go of all of it in one step (`stuck` and `limp` in
//! core). Here it is under way from the first step, as fast as they are about to send it or somewhat slower. When they let go, what they do at
//! once is taken off what is seen, so that it goes on as it went, and runs into theirs. It is kept as how far each bone is from where the rules
//! have it. Nobody living is seen further from there than they can be back before the next blow could land: that is `Beat::soon`.
//!
//! What becomes of a push follows from what the grains weigh, what they are of, where the joints are and what stands on the floor. It is
//! worked out in the arithmetic of the rules and in fixed steps, two to one of theirs, and allocates nothing.

use crate::bones::{Bone, angle, between, corners, frame, square, within};
use crate::same::{Alike, Same};
use crate::{Can, Figure, GRAIN, Part, R, Stuff, V, Zone, able, plan, v};
use std::sync::OnceLock;

/// One meeting of a weapon with something, worked out once, at the moment they touch.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// Where, in the world: tiles, z up.
    pub at: V,
    /// Which way the edge goes there, of length 1. What is struck is pushed along it.
    pub way: V,
    /// What goes over to the struck in all, in newton seconds, and for how many seconds from the first touch.
    pub push: f32, pub drags: f32,
    /// What the edge met, and what the edge is of. How hard they are together is in `drags` already.
    pub on: Stuff, pub by: Stuff,
}

/// What the rules make of a contact.
#[derive(Clone, Copy, Default)]
pub struct Sent<'a> {
    /// How many kilograms are behind the edge, and for how many seconds the rules hold still whoever is struck before they let them go.
    pub heavy: f32, pub still: f32,
    /// How fast each bone is to go then, its middle and about it, if they send them. Whether it is dead.
    pub goes: Option<&'a dyn Fn(usize) -> (V, V)>, pub dead: bool, /// Whether it goes as a whole, because the rules do not sway its bones.
    pub slides: bool,
}

/// How the rules have somebody in one step, or in one beat while a hit holds the world still.
pub struct Beat<'a> {
    /// Where its parts are, counted from the same place as those of the contact.
    pub parts: &'a [Part], pub has: Has, /// Whether it is held still by a hit.
    pub held: bool, /// In how many seconds a blow could find it, at the earliest. Nothing can part from whoever is dead.
    pub soon: f32, /// Whether there is room at a place, if there is anything near that it could run into.
    pub free: Option<&'a dyn Fn(V) -> bool>,
}

/// What the rules do with somebody meanwhile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Has { /// All its strength.
    Stands, /// Less of it: it staggers, in a pose and no more.
    Staggers, /// The rules sway its bones themselves. Its weight is theirs, and only the shock is seen here.
    Sways, /// No muscles. The rules let it fall.
    Dead }
impl Has {
    /// How strong its joints are, and how well it keeps over its feet.
    fn holds(self) -> (f32, f32) { match self { Has::Stands => (1., KEEPS), Has::Sways => (1., YIELDS), Has::Staggers => (SLACK, KEEPS), Has::Dead => (0., LETS) } }
}

/// Steps to one of the rules, and how long one of those is.
const PARTS: usize = 2;
const DT: f32 = 1. / 60.;
const H: f32 = DT / PARTS as f32;
/// As many bones as `bones` ever makes.
const MOST: usize = 16;

/// Metres of a tile and kilograms of a grain of stone: a man of 1.74 m and 73 kg is 1.65 tiles high and 2600 grains heavy
/// (`tumble::A_HEAD`, `tumble::A_MAN`, `sinew::measure`). Reckoned.
pub const METRES: f32 = 1.74 / 1.65;
const A_MAN: f32 = 73.;
pub const KILOS: f32 = A_MAN / 2600.;
/// No bone is lighter than this share of the whole: a neck between a helmet and a trunk would be lost in the rounding.
const LEAST: f32 = 0.012;
/// No bone is easier to turn than this for its weight, in tiles squared, as in `tumble`.
const LEAST_ROUND: f32 = 0.004;

/// No grain of whoever is alive is seen further than this from where the rules have it, in tiles: of its trunk, and of its limbs and its head. What
/// it holds may be twice as far.
pub const ASTRAY: (f32, f32) = (5. * GRAIN, 7. * GRAIN);
const HOLDS: f32 = 2.;
/// And no further than it is back from before a blow could land, at so many tiles a second: a grain in each step of the rules.
pub const CLOSES: f32 = 60. * GRAIN;
/// The dead are let go as far as this, which is no bound but a guard against nonsense.
const LET_GO: f32 = 2.;
/// It is measured at the corners, and a few grains lie beyond those.
const SURE: f32 = 0.92;
/// By how many times its own time what goes back has to be there before the blow. Reckoned: then a seventh is left, and `ASTRAY` takes that.
const CLOSED: f32 = 1.5;
/// The fastest a push sends what it meets, in tiles a second, and turns it, in radians a second.
const FASTEST: f32 = 5.;
const WHIRLS: f32 = 16.;

/// How hard muscles pull a joint back, in turns a second of a radian, for what has no hold in itself and for the hardest there is. A body of
/// flesh comes to about 18, which is `tumble::PULLS`. Estimated.
const PULLS: (f32, f32) = (9., 26.);
/// What is left of it to whoever staggers. Estimated.
const SLACK: f32 = 0.65;
/// How it keeps over its feet as a whole, whatever its joints do, and how the shock of somebody dead runs out into their fall. Estimated.
const KEEPS: f32 = 12.;
/// The same for whoever the rules sway themselves by now: the shock makes room for that.
const YIELDS: f32 = 14.;
/// Held still by a hit, a body has as good as no muscles: nobody braces in a tenth of a second. Real, in kind.
const UNAWARES: (f32, f32) = (0.1, 0.5);
/// How much of the speed the rules are about to give somebody they hold still is seen from the first step on, at the most. What they do in their time without
/// the standstill it does in all of it, so that both are there together. Estimated by eye and by `leaps`.
const LEADS: f32 = 0.55;
/// While they hold it still it goes on so fast that it would be this many times as far as it may, and slows by this many times its speed: together it
/// is there just as they let go, and never stands.
const EASES: (f32, f32) = (1.4, 0.9);
/// For how many steps after they let go all that they do at once is taken off what is seen, and how many seconds it takes until none is.
const FRESH: f32 = 4.;
const FADES: f32 = 0.3;
/// A part that goes further than this in one step within its own bone, in tiles, leaps: a new pose begins there. That is taken off too, and gone
/// again at this rate a second.
const LEAPS: f32 = 1.5 * GRAIN;
const MENDS: f32 = 11.;
/// A place that far from the last one is another place, and not a leap.
const ELSEWHERE: f32 = 0.8;
/// What a blow sends off its feet goes up with this share of the speed it goes away with: it comes in from above, and what is low is
/// turned over it. Estimated.
const LIFTS: f32 = 0.4;
const DROPS: f32 = 9.81 / METRES;
/// The one thing that is shown and not so: what is hard and too heavy to go anywhere shakes, by this much at the place that was met, in
/// tiles, this often a second and for so many seconds. In truth it does so by less than a hair, and is heard.
const SHAKES: f32 = 1.2 * GRAIN;
/// Whoever weighs this many times what is behind the edge takes half of the push up in going, and shakes with the other half. Estimated.
const TAKES: f32 = 10.;
const OFTEN: f32 = 10.;
const DIES: f32 = 0.11;
/// Of that so much goes on over each joint.
const PASSES: f32 = 0.7;
const LETS: f32 = 12.;
/// Joints without muscles only drag, a second, by what hangs right on them.
const DRAGS: f32 = 7.;
/// How stiff a foot is on the floor, and how much of the weight on it keeps it from sliding. Estimated.
const STEADY: f32 = 45.;
/// And how hard a joint brakes that goes no further, a second. Estimated.
const ENDS: f32 = 300.;
const GRIPS: f32 = 0.9;
/// What is so near to the floor stands on it, in tiles.
const TOUCHES: f32 = 1.6 * GRAIN;
/// Tiles a second squared.
const WEIGHT: f32 = 9.81 / METRES;
/// A bone knocked away this fast, in tiles a second, leaves its joints half their strength, which is back after so many seconds. Estimated.
const NUMBS: f32 = 2.5;
const WAKES: f32 = 0.22;
/// A blow comes in from above and meets what is low over its middle, by so much in tiles; and nothing is seen to turn over faster than this, in
/// radians a second. Estimated.
const OVER: f32 = 1.5 * GRAIN;
const TUMBLES: f32 = 7.;
/// Whoever would not go up faster than this stays on the floor, in tiles a second.
const LEAST_HOP: f32 = 0.25;
/// Slower than this, in tiles a second, and nearer than this to its pose, in tiles, it is over.
const STILL: (f32, f32) = (0.02, 0.003);

fn back(r: R) -> R { R(v(r.0.0, r.1.0, r.2.0), v(r.0.1, r.1.1, r.2.1), v(r.0.2, r.1.2, r.2.2)) }
/// A turn by so many radians about each axis at once.
fn by(w: V) -> R {
    let a = w.len();
    if a < 1e-7 { return R::ID; }
    let (n, (s, c)) = (w * (1. / a), a.sine_cosine());
    let of = |p: V| p * c + n.cross(p) * s + n * (n.dot(p) * (1. - c));
    R(of(v(1., 0., 0.)), of(v(0., 1., 0.)), of(v(0., 0., 1.)))
}

/// The weight in one part: how much, its middle, and how far that is spread about it.
#[derive(Clone, Copy, Default)]
struct Lump { mass: f32, sum: V, spread: f32, firm: f32 }
impl Lump {
    fn add(&mut self, s: Stuff, at: V) {
        let m = s.heft();
        (self.mass, self.sum, self.spread, self.firm) = (self.mass + m, self.sum + at * m, self.spread + at.dot(at) * m, self.firm + firm(s) * m);
    }
}
/// How little a stuff gives, 0 for what runs and 1 for iron: by what it bears before it is crushed.
fn firm(s: Stuff) -> f32 { (s.bears().pressed.larger(1.).logarithm2() / 12.).smaller(1.) }

/// What is the same of everybody of one figure.
struct Build {
    /// The weight in each part of a whole one.
    whole: Vec<Lump>,
    /// Places here and there on each bone, by which the one that was met is found, and those that stick out furthest: whether that is a thing it holds.
    spots: Vec<(u8, u16)>, hull: Vec<(u8, u16, bool)>,
    /// The place each bone turns about: its joint, and of the first its middle.
    pivot: Vec<u16>,
    /// How many places each zone has.
    zones: [u32; Zone::COUNT],
}
/// A part with what is taken off it, in a bone that is turned like this.
fn mended(q: Part, m: &(V, V), bone: R, mid: V) -> Part {
    if m.0.len() + m.1.len() < 1e-4 { return q; }
    let to = q.put(mid) + bone.go(m.0);
    let turn = by(bone.go(m.1)).then(q.turn);
    Part { at: to - turn.go(mid), turn }
}
/// The middle of what is in a part, in the part.
fn mid(made: &Build, i: usize) -> V { let l = &made.whole[i]; l.sum * (1. / l.mass.larger(1e-6)) }
/// How a part lies in its bone: its middle and its turn, as the bone's first part has them.
fn lies(parts: &[Part], i: usize, f: &crate::bones::Frame, to: R, made: &Build) -> (V, R) {
    let lead = &parts[f.bones[f.of[i] as usize].lead as usize];
    (to.back(parts[i].put(mid(made, i)) - lead.at), within(to, square(parts[i].turn)))
}
/// Works out what is the same of everybody of this figure. That takes a few milliseconds, once: do it when they come in, and not when they are struck.
pub fn ready(f: Figure) { build(f); }
/// So many places of each bone say which one was met.
const SPOTS: usize = 48;
/// And so many of all of it say how heavy whoever has lost some of it still is.
const ENOUGH: usize = 3000;
/// Room for the weight in every part.
const LUMPS: usize = 256;
/// Room for the corners of every bone, and of what each may hold.
const CORNERS: usize = 32 * MOST;

fn build(f: Figure) -> &'static Build {
    static ALL: [OnceLock<Build>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let (p, b) = (plan(f), frame(f));
        let mut parts = vec![];
        crate::pose(f, crate::Act::Idle, 0., &mut parts);
        let put = |i: u16| { let s = &p.slots[i as usize]; parts[s.part as usize].put(s.at) };
        let mut whole = vec![Lump::default(); p.parts];
        let mut zones = [0; Zone::COUNT];
        let mut of: Vec<Vec<u16>> = vec![vec![]; b.bones.len()];
        for (i, s) in p.slots.iter().enumerate() {
            whole[s.part as usize].add(s.stuff, s.at);
            zones[s.zone as usize] += 1;
            of[b.of[s.part as usize] as usize].push(i as u16);
        }
        let (mut spots, mut hull, mut pivot) = (vec![], vec![], vec![]);
        for (k, all) in of.iter().enumerate() {
            spots.extend(all.iter().step_by(all.len().div_ceil(SPOTS).larger(1)).map(|i| (k as u8, *i)));
            for held in [false, true] {
                let mine: Vec<u16> = all.iter().copied().filter(|i| (p.slots[*i as usize].zone == Zone::Held) == held).collect();
                let at: Vec<V> = mine.iter().map(|i| put(*i)).collect();
                let mut out = vec![];
                corners(&at, &mut out);
                hull.extend(out.iter().filter_map(|c| at.iter().position(|q| q == c)).map(|j| (k as u8, mine[j], held)));
            }
            let own: Vec<u16> = b.bones[k].joint.iter().map(|j| j.1).collect();
            let near = if own.is_empty() { all } else { &own };
            let mid = near.iter().fold(V::default(), |a, i| a + put(*i)) * (1. / near.len().larger(1) as f32);
            pivot.push(near.iter().copied().min_by(|x, y| (put(*x) - mid).len().against(&(put(*y) - mid).len())).unwrap_or(0));
        }
        Build { whole, spots, hull, pivot, zones }
    };
    match crate::sheet::of(f) { Some(s) => s.keep(16, make), None => ALL[f as usize].get_or_init(make) }
}

/// A turn that begins as none.
#[derive(Clone, Copy)]
struct Faced(R);
impl Default for Faced { fn default() -> Faced { Faced(R::ID) } }
/// One bone: how it stood when it was last struck, and how far it is from there.
#[derive(Clone, Copy, Default)]
struct Limb {
    /// Its middle, its weight, and how hard it is to turn. Nothing is left of one that weighs nothing.
    at: V, mass: f32, turns: f32,
    /// What it hangs on, and where the joint is from the middle of that one and of this.
    on: Option<u8>, there: V, here: V,
    /// What hangs on its joint, as hard as that is to turn there, and how fast and how smoothly muscles bring it back.
    load: f32, firm: f32, pulls: f32, swallows: f32, leg: bool,
    /// About which way it bends, and how far it may yet go back and on.
    axis: V, less: f32, more: f32,
    /// Where it stands on the floor, from its middle, and the weight on that.
    foot: Option<V>, bears: f32,
    /// How much of its strength has been knocked out of its joint.
    numb: f32,
    off: V, tilt: V, v: V, spin: V,
    /// Where the rules had the place it turns about, and how it was turned, in the last step, and how fast that went.
    stood: V, faced: Faced, goes: V, turning: V,
    /// How it shakes, as a turn, at the most.
    shakes: V,
}
impl Limb {
    fn gives(&self, arm: V, n: V) -> f32 { let c = arm.cross(n); 1. / self.mass + c.dot(c) / self.turns }
    fn speed(&self, arm: V) -> V { self.v + self.spin.cross(arm) }
    fn stray(&self, arm: V) -> V { self.off + self.tilt.cross(arm) }
}
/// Three rows of three.
#[derive(Clone, Copy, Default)]
struct M(V, V, V);
impl M {
    fn all(k: f32) -> M { M(v(k, 0., 0.), v(0., k, 0.), v(0., 0., k)) }
    /// `a` crossed with what it is given.
    fn cross(a: V) -> M { M(v(0., -a.2, a.1), v(a.2, 0., -a.0), v(-a.1, a.0, 0.)) }
    /// So much of what goes along `n`, and only of that.
    fn along(n: V, k: f32) -> M { M(n * (n.0 * k), n * (n.1 * k), n * (n.2 * k)) }
    fn go(self, p: V) -> V { v(self.0.dot(p), self.1.dot(p), self.2.dot(p)) }
    fn turned(self) -> M { M(v(self.0.0, self.1.0, self.2.0), v(self.0.1, self.1.1, self.2.1), v(self.0.2, self.1.2, self.2.2)) }
    fn of(self, o: M) -> M { let row = |r: V| o.0 * r.0 + o.1 * r.1 + o.2 * r.2; M(row(self.0), row(self.1), row(self.2)) }
    fn and(self, o: M) -> M { M(self.0 + o.0, self.1 + o.1, self.2 + o.2) }
    fn less(self, o: M) -> M { M(self.0 - o.0, self.1 - o.1, self.2 - o.2) }
    /// What undoes it. Whatever weighs something can be undone.
    fn undone(self) -> M {
        let (a, b, c) = (self.1.cross(self.2), self.2.cross(self.0), self.0.cross(self.1));
        let k = 1. / self.0.dot(a);
        M(a * k, b * k, c * k).turned()
    }
}
/// What it costs a bone, with all that hangs on it, to go at some speed and turn at some other: by the squares of both and by both together, and
/// how much of each it wants.
#[derive(Clone, Copy, Default)]
struct Cost { go: M, both: M, turn: M, goes: V, turns: V }
impl Cost {
    /// The same for another place of it, `arm` on from the one it was for.
    fn at(self, arm: V) -> Cost {
        let h = M::cross(arm);
        let on = self.go.of(h);
        let half = h.turned().of(self.both);
        Cost { go: self.go, both: self.both.and(on), turn: self.turn.and(half).and(half.turned()).and(h.turned().of(on)), goes: self.goes, turns: self.turns - arm.cross(self.goes) }
    }
    fn add(&mut self, o: Cost) { *self = Cost { go: self.go.and(o.go), both: self.both.and(o.both), turn: self.turn.and(o.turn), goes: self.goes + o.goes, turns: self.turns + o.turns }; }
}

/// How it is seen: how far the place the first bone turns about has gone, and how each of them is turned.
#[derive(Clone, Copy, Default, PartialEq)]
struct Seen { off: V, tilt: [V; MOST] }

/// Somebody who was struck.
#[derive(Clone)]
pub struct Struck {
    f: Figure, n: usize, limbs: [Limb; MOST],
    /// Where the floor was.
    floor: f32,
    /// What of the push is still to come: which bone has it, where, how much of it in a second and for how long.
    met: usize, arm: V, push: V, left: f32,
    now: Seen, still: bool,
    /// Its parts as they were seen after the last tick, and after the one before.
    was: Vec<Part>, is: Vec<Part>,
    /// How each part lay in its bone in the last step, its middle and its turn, and how far it is seen from there, in the bone and as a turn.
    lay: Vec<(V, R)>, mends: Vec<(V, V)>,
    /// How much of what the rules do at once is taken off, how long ago it was struck, how the whole of it shakes, and how high it is off the floor and
    /// how fast it goes up.
    fresh: f32, age: f32, shakes: V, up: f32, rises: f32,
    /// Whether the rules send it. Then its feet go along with that, and do not hold it back. And how far it has to be lifted for none of it to be in the floor.
    sent: bool, lifts: f32,
    /// For how much of what it hops and shakes there is room.
    besides: f32,
    /// How it slows while it is held still, a second.
    slows: f32,
}

impl Struck {
    pub fn new(f: Figure) -> Struck {
        Struck { f, n: 0, limbs: [Limb::default(); MOST], floor: 0., met: 0, arm: V::default(), push: V::default(), left: 0., now: Seen::default(), still: true, was: Vec::with_capacity(LUMPS), is: Vec::with_capacity(LUMPS), lay: Vec::with_capacity(LUMPS), mends: Vec::with_capacity(LUMPS), fresh: 0., age: 0., shakes: V::default(), up: 0., rises: 0., sent: false, lifts: 0., besides: 1., slows: 0. }
    }
    /// It is back in its pose, and there is nothing to add to that.
    pub fn rests(&self) -> bool { self.still }
    /// How much of a speed is left in it.
    fn stir(&self) -> f32 { self.push.len() * self.left.larger(0.) + self.limbs[..self.n].iter().map(|l| l.v.len() * l.mass).sum::<f32>() }
    /// The bone that has the last push.
    pub fn met(&self) -> usize { self.met }

    /// Struck. `parts`: where its parts are in the world. `held`: what is in each place of it, if anything still is; `None` for all of it if nobody
    /// has touched it yet. `floor`: how high what it stands on is, unless it is in the air. `sent`: what the rules do with it. If they
    /// hold it still first, it goes on by itself meanwhile, as fast as brings it about as far as it may be by then, and slower towards the end.
    pub fn meets(&mut self, parts: &[Part], held: Option<&dyn Fn(usize) -> Option<Stuff>>, floor: Option<f32>, c: &Contact, sent: &Sent) {
        let heavy = sent.heavy;
        let (p, b, made) = (plan(self.f), frame(self.f), build(self.f));
        if parts.len() < p.parts || !(c.push > 0.) || !(c.way.len() > 0.5) { return; }
        self.n = b.bones.len().smaller(MOST);
        let put = |i: u16| { let s = &p.slots[i as usize]; parts[s.part as usize].put(s.at) };
        let walks = self.weighs(parts, held, b.of.as_slice(), made);
        self.hangs(&b.bones, parts, made, &put);
        self.stands(made, floor, &put);
        self.joins();
        self.pulls(walks);
        // The nearest place that is still there.
        let near = made.spots.iter().filter(|(k, i)| self.limbs[*k as usize].mass > 0. && held.is_none_or(|h| h(*i as usize).is_some()))
            .map(|(k, i)| (*k, put(*i))).min_by(|x, y| (x.1 - c.at).len().against(&(y.1 - c.at).len()));
        let Some((k, at)) = near else { return };
        self.met = k as usize;
        let all: f32 = self.limbs[..self.n].iter().map(|l| l.mass).sum();
        let way = c.way.norm();
        let l = &mut self.limbs[k as usize];
        // A blow that is said to land beside it lands on it.
        self.arm = at.lerp(c.at, ((3. * GRAIN) / (c.at - at).len().larger(1e-6)).smaller(1.)) - l.at;
        self.left = c.drags.larger(H);
        // The edge does not get past what it pushes: both go on together, as fast as they are heavy. What is light goes as fast as the edge, and
        // what is heavy takes the whole push and hardly goes.
        let push = c.push / METRES * (all / (all + heavy));
        self.push = way * (push / self.left);
        let hard = push * l.gives(self.arm, way);
        let firm = l.firm;
        let numb = hard / (hard + NUMBS);
        l.numb = l.numb.larger(numb);
        for q in &mut self.limbs[..self.n] { if q.on == Some(k) { q.numb = q.numb.larger(numb); } }
        // A leg gives from the foot up, wherever on it the blow was.
        for foot in 1..self.n {
            if self.limbs[foot].foot.is_none() || self.limbs[foot].mass <= 0. { continue; }
            let up = |j: usize| self.limbs[j].on.map(|j| j as usize).filter(|j| *j > 0);
            let (mut j, mut on) = (Some(foot), [false; MOST]);
            while let Some(i) = j { on[i] = true; j = up(i); }
            if on[k as usize] { for (q, on) in self.limbs.iter_mut().zip(on) { if on { q.numb = q.numb.larger(numb); } } }
        }
        self.shakes(k as usize, way, c.at, push, firm * firm * (all / (all + heavy * TAKES)));
        // What goes off as a whole leaves the floor, and turns over the more the further from its middle it was met.
        let off = push / all;
        let mid = self.limbs[..self.n].iter().fold(V::default(), |a, l| a + l.at * l.mass) * (1. / all);
        let round = self.limbs[..self.n].iter().map(|l| { let d = l.at - mid; l.turns + d.dot(d) * l.mass }).sum::<f32>() / all;
        let over = if off * LIFTS < LEAST_HOP { V::default() } else { (at - mid + v(0., 0., OVER)).cross(way) * (off.smaller(FASTEST) / round) };
        let over = over * (TUMBLES / over.len().larger(1e-6)).smaller(1.);
        if floor.is_some() { self.rises = self.rises.larger(LIFTS * off.smaller(FASTEST)); if off * LIFTS < LEAST_HOP { self.rises = 0.; } }
        for (k, (l, b)) in self.limbs[..self.n].iter_mut().zip(&b.bones).enumerate() {
            let (stood, faced) = (put(made.pivot[k]), square(parts[b.lead as usize].turn));
            // Whoever is struck again goes on as they went.
            if self.still { (l.goes, l.turning) = Default::default(); }
            (l.stood, l.faced) = (stood, Faced(faced));
            if let Some(goes) = sent.goes { let (v, w) = goes(k); (l.v, l.spin) = (v - l.goes, w - l.turning + over); }
        }
        self.slows = if sent.still > 0. { EASES.1 / sent.still } else { 0. };
        // What the rules send is the push, and it is not given twice.
        self.sent = sent.goes.is_some();
        if self.sent {
            self.left = 0.;
            self.joins();
            // As much of it as has room in the time it is held still.
            let far = made.hull.iter().filter(|h| !h.2 && self.limbs[h.0 as usize].mass > 0.).map(|&(k, i, _)| { let l = &self.limbs[k as usize]; l.speed(put(i) - l.at).len() / if k == 0 { ASTRAY.0 } else { ASTRAY.1 } }).fold(1e-6, Alike::larger) * sent.still;
            let share = if sent.still <= 0. { 1. } else if sent.dead { LEADS } else { LEADS.smaller(EASES.0 / far) } * if sent.slides { heavy * TAKES / (heavy * TAKES + all) } else { 1. };
            for l in &mut self.limbs[..self.n] { (l.v, l.spin) = (l.v * share, l.spin * share); }
        }
        if self.still || self.is.len() != p.parts {
            self.is.clear();
            self.is.extend_from_slice(&parts[..p.parts]);
            self.mends.clear();
            self.mends.resize(p.parts, Default::default());
            self.lay.clear();
            self.lay.extend((0..p.parts).map(|i| lies(parts, i, b, square(parts[b.bones[b.of[i] as usize].lead as usize].turn), made)));
        }
        (self.still, self.fresh, self.age) = (false, 1., 0.);
    }

    /// What shakes about it, and how: the bone that was met most, and less over every joint.
    fn shakes(&mut self, met: usize, way: V, at: V, push: f32, hard: f32) {
        let most = SHAKES * hard * (push / (push + 6.));
        self.shakes = way * (most * 0.35);
        let up = |mut j: usize| { let mut on = [false; MOST]; on[j] = true; while let Some(i) = self.limbs[j].on { j = i as usize; on[j] = true; } on };
        let own = up(met);
        let mut turns = [V(0., 0., 0.); MOST];
        for (k, t) in turns.iter_mut().enumerate().take(self.n) {
            let (l, its) = (&self.limbs[k], up(k));
            if l.mass <= 0. { continue; }
            let apart = own.iter().zip(&its).filter(|(a, b)| a != b).count();
            let lever = (l.turns / l.mass).sqrt() * 1.5;
            let arm = if k == met { at - l.at - l.here } else { v(0., 0., 1.) };
            *t = arm.cross(way).norm() * (most * (0..apart).fold(1., |a, _| a * PASSES) / lever.larger(0.12));
        }
        for (l, t) in self.limbs.iter_mut().zip(turns) { l.shakes = t; }
    }

    /// The weight of each bone and where its middle is. How far it still gets about.
    fn weighs(&mut self, parts: &[Part], held: Option<&dyn Fn(usize) -> Option<Stuff>>, of: &[u8], made: &Build) -> f32 {
        let p = plan(self.f);
        let mut sum = [(0f32, V(0., 0., 0.), 0f32); MOST];
        let mut has = made.zones;
        let mut own = [Lump::default(); LUMPS];
        // Whoever has more parts than there is room for is weighed as if whole. Nobody has.
        let lumps = if let Some(held) = held.filter(|_| p.parts <= LUMPS) {
            has = [0; Zone::COUNT];
            // Of the largest every so many places will do.
            let each = p.slots.len().div_ceil(ENOUGH);
            for (i, s) in p.slots.iter().enumerate().step_by(each) { if let Some(of) = held(i) { own[s.part as usize].add(of, s.at); has[s.zone as usize] += each as u32; } }
            for l in &mut own { (l.mass, l.sum, l.spread, l.firm) = (l.mass * each as f32, l.sum * each as f32, l.spread * each as f32, l.firm * each as f32); }
            &own[..p.parts]
        } else { &made.whole[..] };
        for (l, (part, k)) in lumps.iter().zip(parts.iter().zip(of)).filter(|(l, _)| l.mass > 0.) {
            let s = &mut sum[*k as usize];
            *s = (s.0 + l.mass, s.1 + part.put(l.sum * (1. / l.mass)) * l.mass, s.2 + l.firm);
        }
        for (l, s) in self.limbs.iter_mut().zip(&sum) { (l.mass, l.at, l.firm, l.turns) = (s.0, s.1 * (1. / s.0.larger(1e-6)), (s.2 / s.0.larger(1e-6)).clamp(0., 1.), 0.); }
        for (l, (part, k)) in lumps.iter().zip(parts.iter().zip(of)).filter(|(l, _)| l.mass > 0.) {
            let mid = l.sum * (1. / l.mass);
            let to = part.put(mid) - self.limbs[*k as usize].at;
            self.limbs[*k as usize].turns += (l.spread - mid.dot(mid) * l.mass).larger(0.) + to.dot(to) * l.mass;
        }
        // In kilograms.
        let all: f32 = sum.iter().map(|s| s.0).sum();
        let least = all * KILOS * LEAST;
        for l in self.limbs.iter_mut().filter(|l| l.mass > 0.) {
            let round = (l.turns / l.mass * 0.67).larger(LEAST_ROUND);
            l.mass = (l.mass * KILOS).larger(least);
            l.turns = l.mass * round;
        }
        able(self.f, Can::Walk, |z| if made.zones[z as usize] == 0 { 1. } else { (has[z as usize] as f32 / made.zones[z as usize] as f32).smaller(1.) })
    }

    /// The joints, where they are and how far each goes from here.
    fn hangs(&mut self, bones: &[Bone], parts: &[Part], made: &Build, put: &impl Fn(u16) -> V) {
        for (k, b) in bones.iter().enumerate().take(self.n) {
            let mut on = b.on;
            while let Some(j) = on && self.limbs[j].mass <= 0. { on = bones[j].on; }
            let at = put(made.pivot[k]);
            self.limbs[k].on = on.map(|j| j as u8);
            self.limbs[k].here = at - self.limbs[k].at;
            self.limbs[k].there = on.map_or(V::default(), |j| at - self.limbs[j].at);
            let (axis, less, more) = match b.on.filter(|j| on == Some(*j)) {
                None => (V::default(), 0., 0.),
                Some(j) => {
                    let (from, to) = (square(parts[bones[j].lead as usize].turn), square(parts[b.lead as usize].turn));
                    let (far, n) = match (b.runs, bones[j].runs) {
                        (Some(r), Some(q)) => between(from.go(q), to.go(r)),
                        (Some(r), None) => between(from.go(b.points), to.go(r)),
                        _ => { let mid = from.then(b.mid); let (far, n) = angle(within(mid, to)); (far, mid.go(n)) }
                    };
                    (n, (b.least - far).smaller(0.), (b.most - far).larger(0.))
                }
            };
            let l = &mut self.limbs[k];
            (l.axis, l.less, l.more) = (axis, less, more);
        }
    }

    /// What stands on the floor, and what of the weight is on each.
    fn stands(&mut self, made: &Build, floor: Option<f32>, put: &impl Fn(u16) -> V) {
        self.floor = floor.unwrap_or(f32::MIN);
        let mut feet = [(V(0., 0., 0.), 0f32); MOST];
        for &(k, i, holds) in made.hull.iter().filter(|h| self.limbs[h.0 as usize].mass > 0.) {
            let at = put(i);
            if at.2 - self.floor < TOUCHES && !holds { let s = &mut feet[k as usize]; *s = (s.0 + at, s.1 + 1.); }
        }
        let many = feet.iter().filter(|s| s.1 > 0.).count().larger(1) as f32;
        let all: f32 = self.limbs[..self.n].iter().map(|l| l.mass).sum();
        for (l, s) in self.limbs.iter_mut().zip(&feet) { (l.foot, l.bears) = ((s.1 > 0.).then(|| s.0 * (1. / s.1) - l.at), all / many); }
    }

    /// What each joint has to hold, and how well it does.
    fn pulls(&mut self, walks: f32) {
        let l = &self.limbs;
        let feet = l[..self.n].iter().filter(|l| l.foot.is_some()).count().larger(1) as f32;
        let (mut load, mut leg) = ([0f32; MOST], [false; MOST]);
        for k in 0..self.n {
            if l[k].mass <= 0. { continue; }
            let joint = l[k].at + l[k].here;
            let (mut mine, mut all, mut stands) = (0., 0., false);
            for (j, q) in l[..self.n].iter().enumerate().filter(|(_, q)| q.mass > 0.) {
                let d = q.at - joint;
                let turns = q.turns + q.mass * d.dot(d);
                all += turns;
                let mut up = j;
                while up > k && let Some(o) = l[up].on { up = o as usize; }
                if up == k { mine += turns; stands |= q.foot.is_some(); }
            }
            leg[k] = stands && k > 0;
            load[k] = if leg[k] { mine.larger(all / feet) } else { mine };
        }
        for (l, (load, leg)) in self.limbs[..self.n].iter_mut().zip(load.into_iter().zip(leg)) {
            let firm = l.firm;
            (l.load, l.leg) = (load, leg);
            l.pulls = (PULLS.0 + (PULLS.1 - PULLS.0) * firm) * if l.foot.is_some() { 0.5 + 0.5 * walks } else { 1. };
            // What runs sloshes, flesh swallows a push, and what is hard throws it back.
            l.swallows = 0.3 + 0.6 * (1. - (2. * firm - 1.).abs());
        }
    }

    /// One step of the rules, or one beat of their clock while a hit holds them still.
    pub fn tick(&mut self, b: &Beat) {
        if self.still || b.parts.len() < plan(self.f).parts { return; }
        std::mem::swap(&mut self.was, &mut self.is);
        self.age += DT;
        self.follows(b);
        if self.still { return; }
        for _ in 0..PARTS { self.step(b); }
        let made = build(self.f);
        let mut ends = [(0u8, 0u16, false, V(0., 0., 0.)); CORNERS];
        let p = plan(self.f);
        for (e, &(k, i, holds)) in ends.iter_mut().zip(&made.hull) { let s = &p.slots[i as usize]; *e = (k, i, holds, b.parts[s.part as usize].put(s.at)); }
        self.bounds(b, &ends[..made.hull.len().smaller(CORNERS)]);
        self.now = self.seen(b.soon, self.besides);
        self.is.clear();
        self.is.extend_from_slice(&b.parts[..p.parts]);
        self.bends();
        let l = &self.limbs[..self.n];
        self.still = !b.held && b.has != Has::Sways && self.mends.iter().all(|m| m.0.len() + m.1.len() * 0.3 < STILL.1) && self.left <= 0. && self.fresh <= 0. && self.up <= 0. && self.age > 4. * DIES && l.iter().filter(|l| l.mass > 0.).all(|l| { let r = (l.turns / l.mass).sqrt(); l.v.len() + l.spin.len() * r < STILL.0 && l.off.len() + l.tilt.len() * r < STILL.1 });
        if self.still { self.rest(); }
    }
    fn rest(&mut self) {
        for l in &mut self.limbs { (l.off, l.tilt, l.v, l.spin, l.numb, l.shakes) = Default::default(); }
        for m in &mut self.mends { *m = Default::default(); }
        (self.now, self.up, self.rises, self.shakes, self.left, self.still) = (Seen::default(), 0., 0., V::default(), 0., true);
    }

    /// What the rules have done with it since the last step. What went on as it went is theirs. What they did at once is taken off what is
    /// seen, way and speed, and so nobody sees it: the bones go on as they were seen to go.
    fn follows(&mut self, b: &Beat) {
        let (p, bones, made) = (plan(self.f), &frame(self.f).bones, build(self.f));
        let takes = self.fresh.smaller(1.);
        if b.held { self.fresh = 1. + FRESH * DT / FADES; } else { self.fresh = (self.fresh - DT / FADES).larger(0.); }
        for k in 0..self.n {
            let l = &mut self.limbs[k];
            let s = &p.slots[made.pivot[k] as usize];
            let (stands, faces) = (b.parts[s.part as usize].put(s.at), square(b.parts[bones[k].lead as usize].turn));
            let leap = stands - l.stood - l.goes * DT;
            if k == 0 && leap.len() > ELSEWHERE { return self.rest(); }
            let on = by(l.turning * DT).then(l.faced.0);
            let (far, n) = angle(faces.then(back(on)));
            let (goes, (turned, about)) = ((stands - l.stood) * (1. / DT), angle(faces.then(back(l.faced.0))));
            if takes > 0. {
                // It is the speed that is taken off, and the way follows from that within this step.
                l.v = l.v - leap * (takes / DT);
                l.spin = l.spin - n * (far * takes / DT);
            }
            (l.stood, l.faced, l.goes, l.turning) = (stands, Faced(faces), goes, about * (turned / DT));
        }
        let f = frame(self.f);
        for i in 0..p.parts {
            let (now, was, m) = (lies(b.parts, i, f, self.limbs[f.of[i] as usize].faced.0, made), self.lay[i], &mut self.mends[i]);
            *m = (m.0 * (1. - MENDS * DT), m.1 * (1. - MENDS * DT));
            if m.0.len() + m.1.len() < 1e-3 { *m = Default::default(); }
            // Most of them lie as they did, and nothing has to be asked about those.
            let apart = |a: V, b: V| (a - b).dot(a - b);
            if apart(now.0, was.0) + apart(now.1.0, was.1.0) + apart(now.1.1, was.1.1) < 1e-6 { continue; }
            let (far, n) = angle(was.1.then(back(now.1)));
            let l = &made.whole[i];
            let round = (l.spread / l.mass.larger(1e-6) - mid(made, i).dot(mid(made, i))).larger(0.).sqrt();
            if (now.0 - was.0).len() + far * round > LEAPS { *m = (m.0 + was.0 - now.0, m.1 + n * far); }
            self.lay[i] = now;
        }
        self.joins();
    }

    /// Nobody goes further from where the rules have them than they may, nor into the floor, nor into a wall. All of it gives by the same share, so
    /// that it stays in one piece.
    fn bounds(&mut self, b: &Beat, ends: &[(u8, u16, bool, V)]) {
        let dead = b.has == Has::Dead;
        let most = |trunk: bool, holds: bool| if dead { LET_GO } else { (if trunk { ASTRAY.0 } else { ASTRAY.1 }).smaller(CLOSES * b.soon) * SURE * if holds { HOLDS } else { 1. } };
        let may = [false, true].map(|trunk| [false, true].map(|holds| { let m = most(trunk, holds).larger(1e-4); 1. / (m * m) }));
        let mut pivot = [V(0., 0., 0.); MOST];
        for (at, l) in pivot.iter_mut().zip(&self.limbs) { *at = l.stood; }
        let floor = self.floor;
        // How many times as far as it may be the farthest is, and how deep any goes into the floor that was not in it.
        let (plan, made) = (plan(self.f), build(self.f));
        let mut faced = [R::ID; MOST];
        for (r, l) in faced.iter_mut().zip(&self.limbs) { *r = l.faced.0; }
        let whole = self.mends.iter().all(|m| *m == Default::default());
        let lies = |k: u8, i: u16, p: V, mends: &[(V, V)]| if whole { p } else { let s = &plan.slots[i as usize]; let j = s.part as usize; mended(b.parts[j], &mends[j], faced[k as usize], mid(made, j)).put(s.at) };
        let over = |at: &[(V, V, R); MOST], held: Option<usize>, mends: &[(V, V)]| {
            let (mut far, mut sunk) = (0f32, 0f32);
            for &(k, i, holds, p) in ends {
                if held.map_or(holds, |h| !holds || h != k as usize) { continue; }
                let (from, to, r) = at[k as usize];
                let q = to + r.go(lies(k, i, p, mends) - from);
                (far, sunk) = (far.larger((q - p).dot(q - p) * may[(k == 0) as usize][holds as usize]), sunk.larger(floor.smaller(p.2) - q.2));
            }
            (far.sqrt(), sunk)
        };
        let turns = self.limbs[..self.n].iter().map(|l| l.tilt.len() / 1.4).fold(1f32, Alike::larger);
        if turns > 1. { self.less(1. / turns); }
        let mut at = self.placed(&self.seen_plain(), &pivot);
        // It stands on the floor instead of going through it, and is as far away then as that makes it.
        for _ in 0..5 {
            let (m, sunk) = over(&at, None, &self.mends);
            self.lifts = if floor > f32::MIN { sunk } else { 0. };
            let up = v(0., 0., self.lifts);
            let mut on = at;
            for q in &mut on { q.1 = q.1 + up; }
            let m = if self.lifts > 0. { m.larger(over(&on, None, &self.mends).0) } else { m };
            if m <= 1. { break; }
            self.less(0.97 / m);
            at = self.placed(&self.seen_plain(), &pivot);
        }
        for k in 0..self.n {
            if !ends.iter().any(|e| e.2 && e.0 as usize == k) { continue; }
            let on = self.limbs[k].on.map_or(V::default(), |j| self.limbs[j as usize].tilt);
            for _ in 0..4 { let m = over(&at, Some(k), &self.mends).0; if m <= 1. { break; } self.limbs[k].tilt = on.lerp(self.limbs[k].tilt, 0.9 / m); self.joins(); at = self.placed(&self.seen_plain(), &pivot); }
        }
        // What it hops and shakes comes on top of that, as far as there is room for it.
        let fits = |k: f32| over(&self.placed(&self.seen(b.soon, k), &pivot), None, &self.mends).0 <= 1.;
        let besides = if self.up <= 0. && self.age > 4. * DIES || fits(1.) { 1. } else { let (mut yes, mut no) = (0f32, 1f32); for _ in 0..5 { let k = (yes + no) * 0.5; if fits(k) { yes = k; } else { no = k; } } yes };
        self.besides = besides;
        let Some(free) = b.free else { return };
        let stands = |at: &[(V, V, R); MOST]| ends.iter().all(|&(k, _, _, p)| { let (from, to, r) = at[k as usize]; let q = to + r.go(p - from); (q - p).len() < GRAIN * 0.5 || free(q) || !free(p) });
        if stands(&at) { return; }
        let (mut fits, mut not) = (0f32, 1f32);
        for _ in 0..5 {
            let k = (fits + not) * 0.5;
            let mut s = self.seen_plain();
            s.off = s.off * k;
            for t in &mut s.tilt { *t = *t * k; }
            if stands(&self.placed(&s, &pivot)) { fits = k; } else { not = k; }
        }
        self.less(fits);
    }
    /// All of it so much less far away, and as much slower.
    fn less(&mut self, k: f32) { for l in &mut self.limbs[..self.n] { (l.off, l.tilt, l.v, l.spin) = (l.off * k, l.tilt * k, l.v * k, l.spin * k); } for m in &mut self.mends { *m = (m.0 * k, m.1 * k); } }

    fn step(&mut self, b: &Beat) {
        let (n, has) = (self.n, b.has);
        let (mut strength, mut keeps) = has.holds();
        if b.held {
            (strength, keeps) = (strength.smaller(UNAWARES.0), UNAWARES.1);
            let k = 1. / (1. + self.slows * H);
            for l in &mut self.limbs[..n] { (l.v, l.spin) = (l.v * k, l.spin * k); }
        }
        // The sooner a blow could find it, the harder it goes back.
        if has != Has::Dead && (!b.held || b.soon < 0.15) { keeps = keeps.larger(CLOSED / b.soon.larger(DT)); }
        if self.up > 0. || self.rises > 0. {
            self.rises -= DROPS * H;
            self.up += self.rises * H;
            if self.up <= 0. { (self.up, self.rises) = (0., 0.); }
        }
        // A leg that gives lets the weight down that it had.
        let feet = self.limbs[..n].iter().filter(|l| l.foot.is_some()).count().larger(1) as f32;
        let mut lost = 0.;
        for k in 0..n {
            if self.limbs[k].foot.is_none() { continue; }
            let (mut up, mut numb) = (k, self.limbs[k].numb);
            while let Some(j) = self.limbs[up].on && j > 0 { up = j as usize; numb = numb.larger(self.limbs[up].numb); }
            lost += numb / feet;
        }
        // And those beside it bend with it, or they would hold all of it up.
        let falls = matches!(has, Has::Stands | Has::Staggers);
        let yields = if falls { (1. - lost) * (1. - lost) } else { 1. };
        let sinks = if falls { WEIGHT * lost * H } else { 0. };
        let mut cost = [Cost::default(); MOST];
        for (k, l) in self.limbs[..n].iter_mut().enumerate().filter(|(_, l)| l.mass > 0.) {
            l.numb = (l.numb - H / WAKES).larger(0.);
            // Every spring pulls as it will at the end of the step, not as it did at the beginning: so it can take away and never add.
            let stays = 1. + 2. * keeps * H + keeps * keeps * H * H;
            let mut c = Cost { go: M::all(l.mass * stays), both: M::default(), turn: M::all(l.turns * stays), goes: (l.v - l.off * (keeps * keeps * H)) * l.mass, turns: (l.spin - l.tilt * (keeps * keeps * H)) * l.turns };
            if l.foot.is_none() { c.goes.2 -= l.mass * sinks; }
            // The edge pushes, and the less the faster it goes already: nothing is sent off faster than what sends it.
            if k == self.met && self.left > 0. {
                let (push, x) = (self.push * self.left.smaller(H), M::cross(self.arm));
                let slows = M::along(self.push.norm(), push.len() / FASTEST);
                c.go = c.go.and(slows);
                c.both = c.both.less(slows.of(x));
                c.turn = c.turn.and(x.turned().of(slows).of(x)).and(M::all(push.len() * self.arm.len() / WHIRLS));
                c.goes = c.goes + push;
                c.turns = c.turns + self.arm.cross(push);
            }
            // It keeps its place on the floor as far as the weight on it does, and slides beyond that.
            if let Some(arm) = l.foot.filter(|_| !self.sent) {
                let (far, fast, grip) = (l.stray(arm), l.speed(arm), l.bears * WEIGHT * GRIPS);
                let stiff = (l.bears * STEADY * STEADY).smaller(grip / far.len().larger(1e-6));
                let drag = (l.bears * 2. * STEADY).smaller(grip / fast.len().larger(1e-6));
                let (holds, back, x) = (H * (drag + H * stiff), far * (H * stiff), M::cross(arm));
                c.go = c.go.and(M::all(holds));
                c.both = c.both.less(M::all(holds).of(x));
                c.turn = c.turn.and(x.turned().of(x).of(M::all(holds)));
                c.goes = c.goes - back;
                c.turns = c.turns - arm.cross(back);
            }
            cost[k] = c;
        }
        self.left -= H;
        // In from the ends of the limbs: what each of them costs whatever it hangs on, if it does the best it can itself.
        let mut kept = [(M::default(), M::default(), V(0., 0., 0.), M::default()); MOST];
        for k in (0..n).rev() {
            let l = &self.limbs[k];
            if l.mass <= 0. { continue; }
            let c = cost[k].at(l.here);
            let (holds, back) = match l.on {
                None => (M::default(), V::default()),
                Some(j) => {
                    let a = &self.limbs[j as usize];
                    let (pulls, bent) = (l.pulls * strength * (1. - l.numb) * if l.leg { yields } else { 1. }, l.tilt - a.tilt);
                    let (mut holds, back) = (M::all(H * (l.turns.smaller(a.turns) * DRAGS + l.load * (2. * l.swallows * pulls + H * pulls * pulls))), bent * (H * l.load * pulls * pulls));
                    // As far as it goes, and no further: it only brakes there, and the muscles bring it back.
                    let (gone, goes) = (bent.dot(l.axis), (l.spin - a.spin).dot(l.axis));
                    if goes > 0. && gone + goes * H > l.more || goes < 0. && gone + goes * H < l.less { holds = holds.and(M::along(l.axis, H * l.load * ENDS)); }
                    (holds, back)
                }
            };
            let (undo, wants) = (c.turn.and(holds).undone(), c.turns - back);
            kept[k] = (undo, holds, wants, c.both.turned());
            let by = c.both.of(undo);
            let mut rest = Cost { go: c.go.less(by.of(c.both.turned())), both: by.of(holds), turn: holds.of(undo).of(c.turn), goes: c.goes - by.go(wants), turns: c.turn.go(undo.go(back)) + holds.go(undo.go(c.turns)) };
            match l.on { Some(j) => { rest = rest.at(-l.there); cost[j as usize].add(rest); } None => cost[k] = rest }
        }
        // And out again, now that it is known how fast that goes.
        for k in 0..n {
            if self.limbs[k].mass <= 0. { continue; }
            let (undo, holds, wants, both) = kept[k];
            let l = self.limbs[k];
            let (joint, spin) = match l.on { Some(j) => { let a = &self.limbs[j as usize]; (a.speed(l.there), a.spin) } None => (cost[k].go.undone().go(cost[k].goes), V::default()) };
            let l = &mut self.limbs[k];
            l.spin = undo.go(wants + holds.go(spin) - both.go(joint));
            l.v = joint - l.spin.cross(l.here);
        }
        for l in &mut self.limbs[..n] { l.off = l.off + l.v * H; l.tilt = l.tilt + l.spin * H; }
    }
    /// Its bones hang together as they did, now that they are somewhere else.
    fn joins(&mut self) {
        for k in 0..self.n {
            let l = self.limbs[k];
            let Some(a) = l.on.map(|j| self.limbs[j as usize]) else { continue };
            self.limbs[k].off = a.stray(l.there) - l.tilt.cross(l.here);
            self.limbs[k].v = a.speed(l.there) - l.spin.cross(l.here);
        }
    }

    /// How far it is from where the rules have it, and nothing besides.
    fn seen_plain(&self) -> Seen {
        let mut s = Seen { off: self.limbs[0].stray(self.limbs[0].here), tilt: [V(0., 0., 0.); MOST] };
        for (t, l) in s.tilt.iter_mut().zip(&self.limbs[..self.n]) { *t = l.tilt; }
        s
    }
    /// How it is seen now: in the air as well, and shaking.
    fn seen(&self, soon: f32, besides: f32) -> Seen {
        let mut s = self.seen_plain();
        let near = (CLOSES * soon / ASTRAY.0).smaller(1.) * besides;
        s.off.2 += (self.up * near).larger(self.lifts);
        let k = (std::f32::consts::TAU * OFTEN * self.age).sine() * (-self.age / DIES).exponential() * near;
        s.off = s.off + self.shakes * k;
        for (t, l) in s.tilt.iter_mut().zip(&self.limbs[..self.n]) { *t = *t + l.shakes * k; }
        s
    }
    /// Where each bone turns about, where that is seen, and how it is turned. The first goes with the place it turns about; what hangs on another goes
    /// with its joint.
    fn placed(&self, s: &Seen, pivot: &[V; MOST]) -> [(V, V, R); MOST] {
        let mut out = [(V(0., 0., 0.), V(0., 0., 0.), R::ID); MOST];
        for k in 0..self.n {
            let l = &self.limbs[k];
            // What is too little to weigh goes with what it hangs on.
            if l.mass <= 0. { if let Some(j) = l.on { out[k] = out[j as usize]; } continue; }
            let to = match l.on { Some(j) => { let (from, to, r) = out[j as usize]; to + r.go(pivot[k] - from) } None if k == 0 => pivot[k] + s.off, None => pivot[k] + l.stray(l.here) };
            out[k] = (pivot[k], to, by(s.tilt[k]));
        }
        out
    }

    /// Its parts as the rules have them now go where they are seen.
    fn bends(&mut self) {
        let mut pivot = [V(0., 0., 0.); MOST];
        for (at, l) in pivot.iter_mut().zip(&self.limbs) { *at = l.stood; }
        let at = self.placed(&self.now, &pivot);
        let made = build(self.f);
        for (i, (q, k)) in self.is.iter_mut().zip(&frame(self.f).of).enumerate() {
            let k = *k as usize;
            if k >= self.n { continue; }
            let (from, to, r) = at[k];
            *q = mended(*q, &self.mends[i], self.limbs[k].faced.0, mid(made, i));
            *q = Part { at: to + r.go(q.at - from), turn: r.then(q.turn) };
        }
    }
    /// Its parts, `ahead` of the way from the last tick but one to the last. Whatever anybody else makes of that time in between is not asked: a pose
    /// that changes in it, and bones that have a speed and are held still, are drawn where nobody ever was.
    pub fn drawn(&self, ahead: f32, out: &mut Vec<Part>) {
        if self.was.len() != self.is.len() { return; }
        out.clear();
        // A part may be longer one way than another, and stays so. One that has turned about in one step is where it is now.
        out.extend(self.was.iter().zip(&self.is).map(|(a, b)| {
            let (p, q) = (a.turn, b.turn);
            let turn = if p.0.dot(q.0) < 0. || p.1.dot(q.1) < 0. || p.2.dot(q.2) < 0. { q } else { R(p.0.lerp(q.0, ahead), p.1.lerp(q.1, ahead), p.2.lerp(q.2, ahead)) };
            Part { at: a.at.lerp(b.at, ahead), turn }
        }));
    }
}

/// Everybody who was struck of late. Whoever is still makes room for the next, or else whoever is nearest to it.
#[derive(Clone, Default)]
pub struct Shaken { of: Vec<(u32, Struck)> }
/// So many at once.
const AT_ONCE: usize = 12;
impl Shaken {
    /// Room for all of them, once.
    pub fn new() -> Shaken { Shaken { of: Vec::with_capacity(AT_ONCE) } }
    pub fn forget(&mut self) { self.of.clear(); }
    /// Everybody there is something to see of.
    pub fn who(&self) -> impl Iterator<Item = u32> + '_ { self.of.iter().filter(|s| !s.1.rests()).map(|s| s.0) }
    pub fn of(&self, who: u32) -> Option<&Struck> { self.of.iter().find(|s| s.0 == who && !s.1.rests()).map(|s| &s.1) }
    pub fn meets(&mut self, who: u32, f: Figure, parts: &[Part], held: Option<&dyn Fn(usize) -> Option<Stuff>>, floor: Option<f32>, c: &Contact, sent: &Sent) {
        let i = self.of.iter().position(|s| s.0 == who).or_else(|| self.of.iter().position(|s| s.1.rests()));
        let i = i.unwrap_or_else(|| if self.of.len() < AT_ONCE { self.of.push((who, Struck::new(f))); self.of.len() - 1 } else { (0..AT_ONCE).min_by(|a, b| self.of[*a].1.stir().against(&self.of[*b].1.stir())).unwrap_or(0) });
        let s = &mut self.of[i];
        if s.0 != who || s.1.f != f { *s = (who, Struck::new(f)); }
        s.1.meets(parts, held, floor, c, sent);
    }
    /// Whom it is about, for one step. `beat` is asked for how the rules have each of them, and gives it on, or says that they are gone.
    pub fn tick(&mut self, mut beat: impl FnMut(u32, &mut dyn FnMut(&Beat)) -> bool) {
        for (who, s) in &mut self.of { if s.rests() { continue; } if !beat(*who, &mut |b| s.tick(b)) { *s = Struck::new(s.f); } }
    }
    /// Whether `out` is now somebody as they are seen, `ahead` of the way through this step. Otherwise there is nothing to add to how the rules have them.
    pub fn drawn(&self, who: u32, ahead: f32, out: &mut Vec<Part>) -> bool { self.of(who).map(|s| s.drawn(ahead, out)).is_some() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Act, pose};

    impl Struck {
        /// How much there is in it, going and pulled out of place.
        fn energy(&self, strength: f32, keeps: f32) -> f32 {
            let mut all = 0.;
            for l in self.limbs[..self.n].iter().filter(|l| l.mass > 0.) {
                all += l.v.dot(l.v) * l.mass + l.spin.dot(l.spin) * l.turns + (l.off.dot(l.off) * l.mass + l.tilt.dot(l.tilt) * l.turns) * keeps * keeps;
                if let Some(a) = l.on.map(|j| &self.limbs[j as usize]).filter(|a| a.mass > 0.) { let (d, w) = (l.tilt - a.tilt, l.pulls * strength * (1. - l.numb)); all += d.dot(d) * l.load * w * w; }
                // A foot that slides is pulled no harder than its weight does it.
                if let Some(arm) = l.foot { let (x, k, most) = (l.stray(arm).len(), l.bears * STEADY * STEADY, l.bears * WEIGHT * GRIPS); all += if x * k > most { 2. * most * x - most * most / k } else { k * x * x }; }
            }
            all * 0.5
        }
    }
    /// Whatever holds a body back takes something of the push away, in every single step, or a creature would shake itself apart one day.
    #[test]
    fn nothing_is_added_to_a_push_once_it_is_over() {
        for &f in Figure::ALL.iter().filter(|f| crate::anatomy(**f).apart) { for has in [Has::Stands, Has::Staggers, Has::Sways, Has::Dead] { for high in [0.1, 0.5, 0.95] { for push in [6., 60.] { for floor in [Some(0.), None] {
            let mut parts = vec![];
            pose(f, Act::Idle, 0.3, &mut parts);
            let at = |s: &crate::Slot| parts[s.part as usize].put(s.at);
            let top = plan(f).slots.iter().map(|s| at(s).2).fold(0f32, Alike::larger);
            let far = |q: &V| (q.2 - high * top).abs() * 4. - q.0;
            let met = plan(f).slots.iter().filter(|s| s.zone != Zone::Held).map(at).min_by(|a, b| far(a).against(&far(b))).unwrap();
            let mut s = Struck::new(f);
            s.meets(&parts, None, floor, &Contact { at: met, way: v(-1., -0.3, 0.1).norm(), push, drags: 0.03, on: Stuff::Flesh, by: Stuff::Iron }, &Sent { heavy: 3., ..Default::default() });
            let b = Beat { parts: &parts, has, held: false, soon: 9., free: None };
            while s.left > 0. { s.step(&b); }
            // Muscles that wake pull, and a leg that gives lets weight down. That is work done, and not part of this.
            for l in &mut s.limbs { l.numb = 0.; }
            let all = |s: &Struck| { let (strength, keeps) = has.holds(); s.energy(strength, keeps) };
            let began = all(&s);
            let mut had = began;
            for n in 0..400 {
                s.step(&b);
                let now = all(&s);
                assert!(now <= had + began * 1e-4, "{f:?} {has:?} at {high}, {push}, floor {floor:?}, step {n}: {now} after {had}, and it began with {began}");
                had = now;
            }
            assert!(had < began * 1e-3, "{f:?} {has:?} at {high}: {had} of {began} is left");
        } } } } }
    }
    #[test]
    fn there_is_room_for_everybody() {
        for f in Figure::ALL { assert!(plan(*f).parts <= LUMPS && frame(*f).bones.len() <= MOST, "{f:?}: {} parts, {} bones", plan(*f).parts, frame(*f).bones.len()); }
        for f in Figure::ALL.iter().filter(|f| crate::anatomy(**f).apart) { let n = build(*f).hull.len(); assert!(n <= CORNERS, "{f:?}: {n} corners"); }
    }
}
