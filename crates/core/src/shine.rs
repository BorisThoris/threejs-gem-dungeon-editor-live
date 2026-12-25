//! How much light matter gives off, and how much of a body is there to stand in the way of any. Both are only ever counted
//! from the grains a body still holds: one that glows by its blueprint or by its row in the bank, one hot enough to be seen
//! by, one that is alight. Cut them out, douse them or let them burn away, and the light is less by as much.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::map::MobKind;
use crate::props::Prop;
use crate::state::*;
use crate::tuning::{shine::*, wet::BARREL_HOLDS};
use gem_matter::bank::{ALIGHT, SHINES};
use gem_matter::{Figure, Part, Slot, Stuff, V, Zone, plan};
use std::sync::OnceLock;

/// How brightly a grain of this stuff shines by itself where the blueprint has a glow of `glow`, 0 to 1. Put something else
/// into the place and only what that is counts.
fn glows(s: &Slot, stuff: Stuff) -> f32 { let own = if stuff == s.stuff { s.glow } else { 0 }; light(own.larger(stuff.row().glow)) }
/// A colour's glow, 0 to 255, as light.
pub fn light(glow: u8) -> f32 { (glow as f32 / 255.).raised(2) }
/// How brightly it shines for being hot and not alight, 0 to 1.
pub fn heat(heat: u8) -> f32 { if (SHINES..=ALIGHT).contains(&heat) { (heat - SHINES) as f32 / (ALIGHT - SHINES) as f32 } else { 0. } }
fn linear(c: [u8; 3]) -> [f32; 3] { c.map(|c| (c as f32 / 255.).power_of(2.2)) }

/// So much light, by where it comes from, in grains that shine as hard as they can; and the colour of the first, times that.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Shine { pub glow: f32, pub heat: f32, pub fire: f32, pub rgb: [f32; 3] }
impl Shine {
    pub fn add(&mut self, o: &Shine) { self.glow += o.glow; self.heat += o.heat; self.fire += o.fire; for i in 0..3 { self.rgb[i] += o.rgb[i]; } }
    pub fn all(&self) -> f32 { self.glow + self.heat + self.fire }
    pub fn glowing(much: f32, rgb: [u8; 3]) -> Shine { Shine { glow: much, rgb: linear(rgb).map(|c| c * much), ..Shine::default() } }
    /// Of a grain nobody holds; `warm` as it has it, 0 to 1, and `t` its seconds.
    pub fn loose(stuff: Stuff, rgb: [u8; 3], warm: f32, t: f32) -> Shine {
        if warm > 0.8 { return Shine { fire: 1., ..Shine::default() }; }
        let r = stuff.row();
        let hot = if warm > 0. && r.warmth.takes > 0. { heat((warm * 255.) as u8) } else { 0. };
        let glow = r.gleam(t);
        if glow > 0 { Shine { heat: hot, ..Shine::glowing(light(glow), rgb) } } else { Shine { heat: hot, ..Shine::default() } }
    }
}

/// What is left of one part of a body: how many grains, the box they fill in the part's own space, the light they give and the
/// middle of that.
#[derive(Clone, Copy, Debug)]
pub struct Bit { part: u16, /// What it holds in its hand: that gives light, and makes nobody wider or taller.
    arms: bool, n: u32, lo: V, hi: V, shine: Shine, from: V }
/// What is left of a whole one, part by part. Worked out when the body changes, and put where it stands every frame.
#[derive(Clone, Default, Debug)]
pub struct Rest(Vec<Bit>);

/// A body as it stands somewhere, as whoever lights a room sees it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stood { /// Grains there are, and their middle.
    pub n: u32, pub mid: V, /// About how far from the middle they reach, and from which height to which, but for a stray splinter.
    pub r: f32, pub low: f32, pub top: f32,
    pub shine: Shine, /// Where its light comes from.
    pub from: V }

impl Rest {
    /// Of a body; `whole` does for one that has never been touched.
    pub fn of(f: Figure, b: &Body) -> Rest { Rest::count(f, |i| b.skin.get(i).filter(|s| s.held).map(|s| (s.stuff, s.heat, s.rgb))) }
    pub fn whole(f: Figure) -> &'static Rest {
        static ALL: [OnceLock<Rest>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
        let make = || { let p = plan(f); Rest::count(f, |i| p.slots.get(i).map(|s| (s.stuff, 0, s.rgb))) };
        match gem_matter::sheet::of(f) { Some(s) => s.keep(7, make), None => ALL[f as usize].get_or_init(make) }
    }
    fn count(f: Figure, held: impl Fn(usize) -> Option<(Stuff, u8, [u8; 3])>) -> Rest {
        let p = plan(f);
        let far = V(f32::MAX, f32::MAX, f32::MAX);
        let mut all = vec![Bit { part: 0, arms: false, n: 0, lo: far, hi: -far, shine: Shine::default(), from: V::default() }; p.parts * 2];
        for (i, s) in p.slots.iter().enumerate() {
            let Some((stuff, warm, rgb)) = held(i) else { continue };
            let arms = s.zone == Zone::Held;
            let b = &mut all[s.part as usize * 2 + arms as usize];
            (b.part, b.arms, b.n) = (s.part, arms, b.n + 1);
            (b.lo, b.hi) = (V(b.lo.0.smaller(s.at.0), b.lo.1.smaller(s.at.1), b.lo.2.smaller(s.at.2)), V(b.hi.0.larger(s.at.0), b.hi.1.larger(s.at.1), b.hi.2.larger(s.at.2)));
            let k = glows(s, stuff);
            let mut one = if k > 0. { Shine::glowing(k, rgb) } else { Shine::default() };
            if warm > ALIGHT { one.fire = 1.; } else { one.heat = heat(warm); }
            if one.all() > 0. { b.from = b.from + s.at * one.all(); b.shine.add(&one); }
        }
        all.retain(|b| b.n > 0);
        for b in &mut all { if b.shine.all() > 0. { b.from = b.from * (1. / b.shine.all()); } }
        Rest(all)
    }

    /// All of its light.
    pub fn shines(&self) -> Shine { let mut s = Shine::default(); for b in &self.0 { s.add(&b.shine); } s }

    /// Where it all is, for a body whose parts are there. `scratch` is only room to work in.
    pub fn stood(&self, parts: &[Part], scratch: &mut Vec<(f32, u32)>) -> Stood {
        let mut o = Stood::default();
        let there = |b: &Bit| parts.get(b.part as usize).copied().unwrap_or_default();
        // A sword by itself is all there is to it.
        let bare = self.0.iter().all(|b| b.arms);
        let counts = |b: &Bit| bare || !b.arms;
        let mut m = 0;
        for b in &self.0 {
            let q = there(b);
            o.n += b.n;
            if counts(b) { m += b.n; o.mid = o.mid + q.put((b.lo + b.hi) * 0.5) * b.n as f32; }
            o.shine.add(&b.shine);
            o.from = o.from + q.put(b.from) * b.shine.all();
        }
        if o.n == 0 { return o; }
        o.mid = o.mid * (1. / m as f32);
        o.from = if o.shine.all() > 0. { o.from * (1. / o.shine.all()) } else { o.mid };
        // Half of the box, along an axis of the world.
        let half = |b: &Bit, q: &Part| { let h = (b.hi - b.lo) * 0.5; let t = q.turn; let w = |x: f32, y: f32, z: f32| (x * h.0).abs() + (y * h.1).abs() + (z * h.2).abs(); V(w(t.0.0, t.1.0, t.2.0), w(t.0.1, t.1.1, t.2.1), w(t.0.2, t.1.2, t.2.2)) };
        let mut wide = 0.;
        for b in self.0.iter().filter(|b| counts(b)) {
            let q = there(b);
            let (at, h) = (q.put((b.lo + b.hi) * 0.5) - o.mid, half(b, &q));
            wide += b.n as f32 * (at.0 * at.0 + at.1 * at.1 + (h.0 * h.0 + h.1 * h.1) / 3.);
        }
        o.r = (wide / m as f32).sqrt() * REACHES;
        let few = (m as f32 * STRAY) as u32;
        let mut edge = |up: f32| {
            scratch.clear();
            scratch.extend(self.0.iter().filter(|b| counts(b)).map(|b| { let q = there(b); (up * q.put((b.lo + b.hi) * 0.5).2 + half(b, &q).2, b.n) }));
            scratch.sort_by(|a, b| b.0.against(&a.0));
            let mut n = 0;
            up * scratch.iter().find(|e| { n += e.1; n > few }).map_or(0., |e| e.0)
        };
        (o.top, o.low) = (edge(1.), edge(-1.));
        o
    }
}

/// How much of the light it was made with a body still has, 0 to 1. Exactly 1 for one that has lost none of it.
pub fn share(f: Figure, b: &Body) -> f32 {
    if b.skin.is_empty() { return 1.; }
    static ALL: [OnceLock<(Vec<u32>, f32)>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let slots = &plan(f).slots;
    let make = || {
        let which: Vec<u32> = (0..slots.len() as u32).filter(|i| slots[*i as usize].glow > 0).collect();
        let whole = which.iter().map(|i| { let s = &slots[*i as usize]; glows(s, s.stuff) }).sum();
        (which, whole)
    };
    let (which, whole) = match gem_matter::sheet::of(f) { Some(s) => s.keep(8, make), None => ALL[f as usize].get_or_init(make) };
    if *whole <= 0. { return 1.; }
    let left: f32 = which.iter().map(|i| *i as usize).filter(|i| b.skin[*i].held).map(|i| glows(&slots[i], b.skin[i].stuff)).sum();
    (left / whole).smaller(1.)
}

/// How much smaller the circle of a light is for having lost some of what made it; None when that is not worth a light.
fn dwindled(share: f32) -> Option<f32> { (share > GOES_OUT).then(|| share.sqrt()) }

/// The light that the rules know a creature by: how high up, how far, and which. It dies with what gives it.
pub fn own_light(m: &Mob) -> Option<(f32, f32, LightKind)> {
    let (h, radius, kind) = match m.kind {
        MobKind::Warden => (1.9, WARDEN, LightKind::Warden), MobKind::Wisp => (1.2, 4.2, LightKind::Wisp), MobKind::Moth => (m.h, 1.6, LightKind::Moth),
        MobKind::Sentry => (1.7, 2., LightKind::Sentry), MobKind::Crown => (3., 8., LightKind::Boss), _ => return None,
    };
    Some((h, radius * dwindled(share(m.figure(), &m.body))?, kind))
}
/// The same for a sac, which shines by what is in it.
pub fn sac_light(p: Option<&Prop>) -> Option<f32> { Some(SAC * match p { Some(p) => dwindled(p.left / BARREL_HOLDS)?, None => 1. }) }
/// How bright a light still is beside a whole one of its kind, 0 to 1.
pub fn strength(l: &Light) -> f32 { match l.kind { LightKind::Warden => l.radius / WARDEN, LightKind::Sac => l.radius / SAC, _ => 1. } }

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, pose};

    fn warden(without: &[Zone]) -> Mob {
        let mut w = World::lab(5);
        w.lab_beast(MobKind::Warden, 9.5, 5.5);
        let mut m = w.mobs.pop().unwrap();
        m.strip(without);
        m
    }

    #[test]
    fn a_warden_gives_as_much_light_as_there_is_fire_in_it() {
        let mut w = World::lab(5);
        w.lab_beast(MobKind::Warden, 9.5, 5.5);
        let fresh = own_light(w.mobs.last().unwrap());
        assert_eq!(fresh, Some((1.9, 3.4, LightKind::Warden)));
        let whole = warden(&[]);
        assert!(!whole.body.skin.is_empty());
        assert_eq!(own_light(&whole), fresh, "to the bit");
        // What does not shine is no loss.
        assert_eq!(own_light(&warden(&[Zone::LegL, Zone::ArmR])), fresh);
        let no_head = own_light(&warden(&[Zone::Head])).unwrap().1;
        assert!(no_head < 3.2 && no_head > 0.5, "{no_head}");
        assert_eq!(own_light(&warden(&[Zone::Head, Zone::Heart])), None);
        // Something else in the place of the fire is no fire.
        let mut m = warden(&[]);
        for s in m.body.skin.iter_mut().filter(|s| s.stuff == Stuff::Ember) { s.stuff = Stuff::Stone; }
        assert_eq!(own_light(&m), None);
    }

    #[test]
    fn a_sac_goes_dark_as_it_runs_out() {
        assert_eq!(sac_light(None), Some(4.));
        let mut p = Prop::new(0, Figure::Sac, Some(Stuff::Bile));
        assert_eq!(sac_light(Some(&p)), Some(4.));
        p.left *= 0.3;
        assert!(sac_light(Some(&p)).unwrap() < 2.5);
        p.left = 0.;
        assert_eq!(sac_light(Some(&p)), None);
    }

    fn stood(f: Figure, act: Act, r: &Rest) -> Stood { let mut parts = vec![]; pose(f, act, 0., &mut parts); r.stood(&parts, &mut vec![]) }
    #[test]
    fn what_is_left_is_as_tall_and_as_wide_as_what_is_left() {
        for f in [Figure::Warden, Figure::Bonehand, Figure::Ironhand, Figure::Golem, Figure::Clockwork, Figure::Slime, Figure::Harrier, Figure::Cutpurse, Figure::Husk, Figure::Rat, Figure::Crown, Figure::Sentry, Figure::Reaper, Figure::Wisp, Figure::Moth, Figure::Sporecap, Figure::Mushroom0, Figure::Mushroom1, Figure::Mushroom2, Figure::Table] {
            let s = stood(f, Act::Idle, Rest::whole(f));
            println!("{f:?} n {} r {:.2} low {:.2} top {:.2} glow {:.1} {:?} at {:.2}", s.n, s.r, s.low, s.top, s.shine.glow, s.shine.rgb.map(|c| c / s.shine.glow.larger(1e-3)), s.from.2);
        }
        let whole = stood(Figure::Bonehand, Act::Idle, Rest::whole(Figure::Bonehand));
        assert!((0.15..0.4).contains(&whole.r) && (1.2..2.).contains(&whole.top) && whole.low < 0.15, "{whole:?}");
        let f = Figure::Bonehand;
        let without = |z: &[Zone]| { let mut b = Body::of(f, true, 0); for (i, s) in plan(f).slots.iter().enumerate() { if z.contains(&s.zone) { b.drop(s, i); } } stood(f, Act::Idle, &Rest::of(f, &b)) };
        assert_eq!(without(&[]).top, whole.top);
        assert!(without(&[Zone::Head]).top < whole.top - 0.15);
        let legless = without(&[Zone::LegL, Zone::LegR]);
        assert!(legless.low > 0.3 && legless.n < whole.n);
        // What it carries is no part of that, unless there is nothing else.
        let empty = without(&[Zone::Held]);
        assert!((empty.r, empty.low, empty.top) == (whole.r, whole.low, whole.top) && empty.n < whole.n);
        let blade = without(&Zone::ALL.into_iter().filter(|z| *z != Zone::Held).collect::<Vec<_>>());
        assert!(blade.n > 0 && blade.r > 0. && blade.top > blade.low, "{blade:?}");
        assert!(without(&[Zone::ArmL, Zone::ArmR]).r < whole.r);
        let dead = stood(f, Act::Dead, Rest::whole(f));
        println!("dead {dead:?}");
        assert!(dead.r.is_finite());
    }

    #[test]
    fn a_body_that_burns_or_glows_says_so() {
        let f = Figure::Bonehand;
        let mut b = Body::of(f, true, 0);
        let cold = Rest::of(f, &b);
        for i in 0..300 { b.light(i); }
        let s = stood(f, Act::Idle, &Rest::of(f, &b));
        assert!(s.shine.fire > 250. && stood(f, Act::Idle, &cold).shine.fire == 0.);
        b.douse();
        assert_eq!(stood(f, Act::Idle, &Rest::of(f, &b)).shine.fire, 0.);
        // Of whatever stuff: loose, only the bank says so.
        for s in Stuff::ALL { assert_eq!(Shine::loose(s, [90; 3], 0., 60.).glow > 0., s.row().glow > 0, "{s:?}"); }
        // A splinter of a gem still has some light in it, and less every second.
        let gem = |t| Shine::loose(Stuff::Gem, [90; 3], 0., t).glow;
        assert!(gem(0.) > gem(6.) && gem(6.) > 0. && gem(20.) == 0.);
        assert!(Shine::loose(Stuff::Wood, [90; 3], 1., 0.).fire == 1. && Shine::loose(Stuff::Iron, [90; 3], 0.7, 0.).heat > 0.5);
    }

    /// How well the delver can be seen beside one, with what is said cut out of it. Theirs is the only light but the lamp.
    fn seen_beside(kind: MobKind, without: &[Zone]) -> (f32, f32) {
        let mut w = World::lab(5);
        w.mobs.clear();
        (w.floor.things, w.floor.made) = Default::default();
        w.lab_beast(kind, 9.5, 5.5);
        (w.player.x, w.player.y, w.player.lamp_up) = (9.5, 7.5, false);
        w.mobs[0].strip(without);
        w.light_up();
        (w.player.exposure, w.lights.iter().filter(|l| l.kind != LightKind::Lamp).map(|l| l.radius).sum())
    }
    #[test]
    fn who_is_seen_by_the_light_of_whom() {
        // Nobody is by a Warden's, whole or not.
        let (a, b) = (seen_beside(MobKind::Warden, &[]), seen_beside(MobKind::Warden, &[Zone::Head, Zone::Heart]));
        assert!(a.0 == b.0 && a.1 > 0. && b.1 == 0., "{a:?} {b:?}");
        // By the Crown's they are, and less so once its fire has been cut down.
        let (a, b) = (seen_beside(MobKind::Crown, &[]), seen_beside(MobKind::Crown, &[Zone::Head, Zone::Heart]));
        println!("the Crown: {a:?}, and without its head and heart {b:?}");
        assert!(a.1 == 8. && a.0 > 0.3 && b.0 < a.0);
    }
}
