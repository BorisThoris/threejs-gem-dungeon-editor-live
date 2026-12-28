//! What has no words has a throat all the same: growls, shrieks, squeaks and the last breath, each a few movements of the mouth
//! and a tune, sung by whatever body it is that cries. Which of them an event is stands here, and nowhere what it sounds like.

use crate::dsp::{BLOCK, Buf, Dice, Pass, Svf};
use crate::throat::Throat;
use crate::tube::{Pose, REST, Track, Tube};
use crate::voice::{Bus, HERE, Past, Place};
use gem_core::map::MobKind;
use gem_core::{Ev, Event, World};
use gem_matter::Figure;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sung { Growl, Roar, Shriek, Stoop, Squeak, Giggle, Yelp, Croak, Hurt, Dying, Cough, Moan, Wail, Bark, Call }
impl Sung { pub const ALL: [Sung; 15] = [Sung::Growl, Sung::Roar, Sung::Shriek, Sung::Stoop, Sung::Squeak, Sung::Giggle, Sung::Yelp, Sung::Croak, Sung::Hurt, Sung::Dying, Sung::Cough, Sung::Moan, Sung::Wail, Sung::Bark, Sung::Call]; }

/// What somebody cries at an event, how loud, and whose body it is if nobody is found there.
pub fn of(ev: Ev, n: f32) -> Option<(Sung, f32, Figure)> {
    use Ev::*;
    // Those that are only rows have one voice with a number: it wakes, strikes, falls, or does what only it does.
    let row = |f: Figure, own: Option<Sung>| match n as i32 { 0 => Some((Sung::Call, 0.6, f)), 1 => Some((Sung::Bark, 0.7, f)), 2 => Some((Sung::Dying, 0.75, f)), 3 => own.map(|c| (c, 0.6, f)), _ => None };
    match ev {
        Hurt => Some((Sung::Hurt, 0.95, Figure::Vagrant)), Die => Some((Sung::Dying, 1., Figure::Vagrant)), Cough => Some((Sung::Cough, 0.7, Figure::Smith)),
        WardenSpots => Some((Sung::Roar, 1., Figure::Warden)), WardenLoses | WardenStagger => Some((Sung::Growl, 0.8, Figure::Warden)), WardenSwing => Some((Sung::Bark, 0.7, Figure::Warden)), WardenRout => Some((Sung::Dying, 1., Figure::Warden)),
        CrownReels => Some((Sung::Growl, 0.9, Figure::Crown)), BossDead => Some((Sung::Dying, 1., Figure::Crown)), KeeperKneels => Some((Sung::Dying, 0.7, Figure::Keeper)), KeeperRises => Some((Sung::Growl, 0.8, Figure::Keeper)),
        HarrierCome => Some((Sung::Shriek, 0.7, Figure::Harrier)), HarrierDive => Some((Sung::Stoop, 0.8, Figure::Harrier)), HarrierDown => Some((Sung::Dying, 0.7, Figure::Harrier)),
        ThiefCome | ThiefTakes | ThiefAway => Some((Sung::Giggle, 0.6, Figure::Cutpurse)), ThiefCaught => Some((Sung::Yelp, 0.7, Figure::Cutpurse)),
        RatSqueak => Some((Sung::Squeak, 0.4, Figure::Rat)), BatsStir => Some((Sung::Squeak, 0.25, Figure::Bat)), BatsBurst => Some((Sung::Giggle, 0.35, Figure::Bat)), ToadCroak => Some((Sung::Croak, 0.8, Figure::Toad)), Ev::Cry => Some((Sung::Yelp, 0.5, Figure::Stoat)),
        HuskRise => Some((Sung::Moan, 0.7, Figure::Husk)), ReaperComes => Some((Sung::Wail, 0.9, Figure::Reaper)), ReaperStrikes => Some((Sung::Shriek, 0.8, Figure::Reaper)),
        Grind => row(Figure::Golem, None), Ratchet => row(Figure::Clockwork, None), Slosh => row(Figure::Slime, Some(Sung::Call)), Seethe => row(Figure::Cinder, None), Shiver => row(Figure::Prism, Some(Sung::Hurt)), Rustle => row(Figure::Briar, Some(Sung::Growl)), Clatter => row(Figure::Mimic, Some(Sung::Yelp)),
        _ => None,
    }
}
/// The throat an event comes out of if nobody is there to be asked: as such a one was made.
pub fn made(ev: Ev, n: f32) -> Option<Throat> { of(ev, n).map(|c| Throat::of(c.2, None, 0)) }
/// The throat an event comes out of: that of whoever stands there, as they are now.
pub fn whose(w: &World, e: &Event, f: Figure) -> Throat {
    if matches!(e.kind, Ev::Hurt | Ev::Die) || e.kind == Ev::Cough && e.mob.is_none() { return Throat::player(w, &w.player); }
    let near = |m: &&gem_core::Mob| (m.x - e.x).hypot(m.y - e.y) < 0.8 && e.mob.map_or_else(|| m.figure() == f || gem_matter::sheet::like(m.figure()) == f, |k| m.kind == k);
    w.mobs.iter().filter(near).min_by(|a, b| (a.x - e.x).hypot(a.y - e.y).total_cmp(&(b.x - e.x).hypot(b.y - e.y))).map_or_else(|| Throat::of(e.mob.map_or(f, gem_core::ether::figure), None, (e.x * 7. + e.y * 131.) as u32), |m| Throat::mob(m, None))
}
/// A blow that did harm is heard from whoever took it, if there is a head left to cry with.
pub fn struck(w: &World, e: &Event) -> Option<(Sung, f32, Throat)> {
    if e.kind != Ev::Hit || e.n <= 0. { return None; }
    let far = |m: &gem_core::Mob| (m.x - e.x).hypot(m.y - e.y);
    let m = w.mobs.iter().filter(|m| far(m) < 0.6).min_by(|a, b| far(a).total_cmp(&far(b)))?;
    // These say it themselves, each in its own way.
    if gem_core::beings::made(m.kind) && m.mode == gem_core::Mode::Dead || matches!(m.kind, MobKind::Warden | MobKind::Crown | MobKind::Keeper | MobKind::Reaper | MobKind::Sentry | MobKind::Moth | MobKind::Wisp | MobKind::Bats) { return None; }
    if !m.body.skin.is_empty() && m.body.share(gem_matter::Zone::Head) < 0.3 { return None; }
    let dead = m.mode == gem_core::Mode::Dead;
    if dead && m.kind == MobKind::Harrier { return None; }
    Some((if dead { Sung::Dying } else { Sung::Hurt }, if dead { 0.7 } else { 0.55 }, Throat::mob(m, gem_core::folk::person(m.kind).map(|p| p.name))))
}

/// Mouths: where the tongue lies, how near the roof, and how wide the lips are.
const AH: ((f32, f32), f32) = ((0.10, 2.4), 1.5);
const UH: ((f32, f32), f32) = ((0.40, 2.9), 1.1);
const OO: ((f32, f32), f32) = ((0.50, 2.1), 0.45);
const OH: ((f32, f32), f32) = ((0.16, 2.2), 0.8);
const EE: ((f32, f32), f32) = ((0.74, 2.2), 1.1);
const EH: ((f32, f32), f32) = ((0.56, 3.0), 1.4);

impl Sung {
    /// Writes down what a throat does to cry so.
    fn write(self, s: &mut Track, t: &Throat, d: &mut Dice) {
        s.clear();
        // What is small is quick, and no two cries are one.
        let k = t.size.clamp(0.25, 2.6).powf(0.45) * d.jit(0.14);
        let up = d.bi() * 1.1;
        let lungs = if t.breath > 0. { 1. } else { 0.35 };
        // When, which mouth, the note, how loud, how hard pressed, how much breath, how rough.
        let mut go = |at: f32, m: ((f32, f32), f32), note: f32, loud: f32, tense: f32, air: f32, rough: f32| {
            let lean = d.bi() * 0.04;
            s.key(at * k, Pose { note: note + up + d.bi() * 0.5, loud, tense, air: air * lungs, rough, tongue: (m.0.0 + lean, m.0.1), lips: m.1, ..REST });
        };
        match self {
            Sung::Growl => { go(0., OO, -5., 0., 0.7, 0.1, 0.8); go(0.12, OO, -4., 0.6, 0.72, 0.15, 0.85); go(0.42, OH, -2., 1., 0.8, 0.25, 0.9); go(0.72, UH, -4., 0.9, 0.75, 0.25, 0.95); go(1.0, OO, -8., 0., 0.6, 0.2, 1.); }
            Sung::Roar => { go(0., OO, -5., 0., 0.6, 0.5, 0.6); go(0.10, OH, 0., 0.8, 0.8, 0.4, 0.6); go(0.30, AH, 6., 1.3, 0.92, 0.5, 0.6); go(0.80, AH, 4., 1.25, 0.9, 0.5, 0.75); go(1.15, OH, -3., 0.7, 0.75, 0.5, 0.9); go(1.5, UH, -8., 0., 0.5, 0.4, 1.); }
            Sung::Shriek => { go(0., EH, 5., 0., 0.8, 0.4, 0.2); go(0.05, EH, 10., 1., 0.9, 0.3, 0.25); go(0.17, AH, 15., 1.3, 0.95, 0.35, 0.3); go(0.42, EH, 13., 1.1, 0.92, 0.4, 0.45); go(0.62, EH, 5., 0., 0.7, 0.4, 0.5); }
            Sung::Stoop => { go(0., EE, 14., 0., 0.8, 0.3, 0.1); go(0.06, EE, 18., 1., 0.92, 0.3, 0.15); go(0.34, EH, 13., 1.2, 0.92, 0.4, 0.3); go(0.62, AH, -1., 0., 0.7, 0.4, 0.4); }
            Sung::Squeak => { let n = 2 + (up > 0.4) as u8; for i in 0..n { let (at, i) = (0.15 * i as f32, i as f32); go(at, EE, 1. + i, 0., 0.7, 0.05, 0.); go(at + 0.03, EH, 7. - i, 0.9, 0.8, 0.1, 0.1); go(at + 0.07, EE, 9. - 2. * i, 0.8, 0.8, 0.1, 0.); go(at + 0.11, EE, 3., 0., 0.7, 0.05, 0.); } }
            Sung::Giggle => { let n = 4 + (up > 0.) as u8 + (up > 0.6) as u8; for i in 0..n { let (at, i) = (0.135 * i as f32, i as f32); go(at, EH, 8. - 1.3 * i, 0., 0.6, 0.45, 0.); go(at + 0.05, EH, 10. - 1.4 * i, 0.95 - 0.08 * i, 0.75, 0.2, 0.1); go(at + 0.10, UH, 6. - 1.4 * i, 0.1, 0.6, 0.35, 0.1); } go(0.135 * n as f32, UH, 0., 0., 0.5, 0.1, 0.); }
            Sung::Yelp => { go(0., EH, 4., 0., 0.7, 0.3, 0.1); go(0.03, EH, 8., 1., 0.85, 0.2, 0.1); go(0.09, AH, 13., 1.15, 0.9, 0.2, 0.2); go(0.26, UH, 0., 0., 0.6, 0.3, 0.3); }
            Sung::Croak => { for i in 0..2 { let at = 0.27 * i as f32; go(at, OO, -13., 0., 0.8, 0., 0.5); go(at + 0.04, OH, -10., 1.2, 0.9, 0.05, 0.55); go(at + 0.14, AH, -11., 1.1, 0.9, 0.05, 0.6); go(at + 0.20, OO, -14., 0., 0.8, 0., 0.7); } }
            Sung::Hurt => { let m = if up > 0. { AH } else { UH }; go(0., UH, 0., 0., 0.7, 0.4, 0.2); go(0.025, m, 6., 1.15, 0.88, 0.35, 0.35); go(0.10, m, 7., 1., 0.85, 0.3, 0.3); go(0.24, UH, 0., 0.35, 0.6, 0.35, 0.3); go(0.36, UH, -4., 0., 0.4, 0.3, 0.2); }
            Sung::Dying => { go(0., UH, 2., 0., 0.7, 0.4, 0.2); go(0.05, AH, 7., 1.2, 0.9, 0.35, 0.35); go(0.35, AH, 5., 1., 0.8, 0.4, 0.5); go(0.75, UH, -1., 0.6, 0.6, 0.5, 0.7); go(1.15, OO, -7., 0.25, 0.4, 0.5, 0.8); go(1.6, OO, -9., 0., 0.2, 0., 0.8); }
            Sung::Cough => { let n = 2 + (up > 0.3) as u8; for i in 0..n { let (at, i) = (0.21 * i as f32, i as f32); go(at, UH, 0., 0., 0.8, 0., 0.5); go(at + 0.012, UH, 1. - i, 0.5, 0.8, 1.5, 0.7); go(at + 0.07, UH, -2. - i, 0.2, 0.5, 0.7, 0.7); go(at + 0.13, UH, -3., 0., 0.5, 0., 0.5); } }
            Sung::Moan => { go(0., OO, -5., 0., 0.4, 0.3, 0.2); go(0.25, OO, -2., 0.6, 0.55, 0.35, 0.25); go(0.65, OH, 3., 0.95, 0.65, 0.35, 0.3); go(1.0, UH, 1., 0.8, 0.6, 0.4, 0.4); go(1.5, OO, -6., 0., 0.35, 0.3, 0.6); }
            Sung::Wail => { go(0., OO, 0., 0., 0.4, 0.5, 0.); go(0.4, OO, 4., 0.6, 0.5, 0.5, 0.); go(0.9, OH, 10., 1., 0.65, 0.5, 0.1); go(1.4, AH, 8., 1., 0.65, 0.6, 0.15); go(1.8, OO, 3., 0.5, 0.5, 0.6, 0.1); go(2.2, OO, 0., 0., 0.3, 0.3, 0.); }
            Sung::Bark => { go(0., OO, -1., 0., 0.8, 0.2, 0.3); go(0.02, UH, 3., 1.2, 0.9, 0.25, 0.4); go(0.08, OH, 5., 1.15, 0.9, 0.2, 0.45); go(0.20, OO, -4., 0., 0.7, 0.2, 0.6); }
            Sung::Call => { go(0., OO, -4., 0., 0.5, 0.2, 0.2); go(0.12, OH, -1., 0.8, 0.65, 0.2, 0.3); go(0.34, UH, 3., 0.9, 0.7, 0.2, 0.3); go(0.52, OO, 0., 0., 0.5, 0.2, 0.3); }
        }
    }
    /// What becomes of a throat that cries so: it does not mind how loud it is.
    fn throat(self, t: Throat) -> Throat {
        match self {
            Sung::Roar | Sung::Shriek | Sung::Stoop => Throat { push: 0.9, shakes: t.shakes.max(0.25), ..t }, Sung::Wail | Sung::Moan => Throat { shakes: t.shakes.max(0.3), ether: (t.ether + 0.2).min(1.), ..t },
            Sung::Growl | Sung::Croak => Throat { shakes: t.shakes.max(0.12), ..t }, _ => Throat { push: t.push.max(0.65), ..t },
        }
    }
}

struct Voice { track: Box<Track>, tube: Tube, throat: Throat, place: Place, gain: f32, on: bool, filter: Svf, past: Past, side: f32 }
/// So many cry at once at the most. All that they need is there from the start.
const THROATS: usize = 4;
pub(crate) struct Cries { of: Vec<Voice>, dice: Dice, /// The throat the next cry comes out of, if it has been told.
    pub next: Option<Throat> }
impl Cries {
    pub fn new(sr: f32, seed: u32) -> Cries { Cries { of: (0..THROATS).map(|_| Voice { track: Default::default(), tube: Tube::new(sr), throat: Throat::MAN, place: HERE, gain: 0., on: false, filter: Svf::default(), past: [0.; 128], side: 0. }).collect(), dice: Dice::new(seed), next: None } }
    /// The quietest gives way when all are taken.
    pub fn add(&mut self, cry: Sung, t: Throat, at: Place, gain: f32) {
        // A small mouth moves little air.
        let gain = gain * at.gain.min(1.) * t.size.min(1.).sqrt();
        if gain < 0.01 { return; }
        let i = self.of.iter().position(|v| !v.on).unwrap_or_else(|| (0..THROATS).min_by(|a, b| self.of[*a].gain.total_cmp(&self.of[*b].gain)).unwrap_or(0));
        let v = &mut self.of[i];
        if v.on && v.gain > gain { return; }
        v.throat = cry.throat(t);
        cry.write(&mut v.track, &t, &mut self.dice);
        v.tube.begin(-at.late.max(0.), &v.throat, self.dice.next());
        (v.place, v.gain, v.on, v.past, v.side) = (at, gain, true, [0.; 128], 0.);
        v.filter.clear();
    }
    pub fn run(&mut self, bus: &mut Bus, sr: f32) {
        for v in self.of.iter_mut().filter(|v| v.on) {
            let mut b: Buf = [0.; BLOCK];
            v.tube.run(&v.track, &v.throat, &mut b);
            v.filter.set(v.place.cut.min(HERE.cut), 0.7, sr);
            v.filter.run(Pass::Low, &mut b);
            bus.add(&b, &mut v.past, &mut v.side, v.gain * LOUD, v.place.pan, v.place.wet);
            if v.tube.done(&v.track) { v.on = false; }
        }
    }
}
/// Against talk: whoever cries does not hold back.
const LOUD: f32 = 1.5;
/// One cry by itself, dry, for whoever wants to look at it.
pub fn alone(cry: Sung, t: &Throat, sr: f32, seed: u32) -> Vec<f32> {
    let (mut track, mut tube, mut out) = (Box::new(Track::default()), Tube::new(sr), vec![]);
    cry.write(&mut track, t, &mut Dice::new(seed));
    let t = cry.throat(*t);
    tube.begin(0., &t, seed);
    while !tube.done(&track) { let mut b: Buf = [0.; BLOCK]; tube.run(&track, &t, &mut b); out.extend(b); }
    out
}
