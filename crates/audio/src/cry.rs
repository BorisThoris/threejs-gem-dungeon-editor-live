//! What has no words has a throat all the same: growls, shrieks, squeaks and the last breath, each a few movements of the mouth
//! and a tune, sung by whatever body it is that cries. Which of them an event is stands here, and nowhere what it sounds like.

use crate::dsp::{BLOCK, Buf, Dice, Pass, Svf};
use crate::say::{REST, Score, Seg};
use crate::throat::Throat;
use crate::tract::Tract;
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
    let m = w.mobs.iter().find(|m| m.x == e.x && m.y == e.y)?;
    // These say it themselves, each in its own way.
    if gem_core::beings::made(m.kind) && m.mode == gem_core::Mode::Dead || matches!(m.kind, MobKind::Warden | MobKind::Crown | MobKind::Keeper | MobKind::Reaper | MobKind::Sentry | MobKind::Moth | MobKind::Wisp | MobKind::Bats) { return None; }
    if !m.body.skin.is_empty() && m.body.share(gem_matter::Zone::Head) < 0.3 { return None; }
    let dead = m.mode == gem_core::Mode::Dead;
    if dead && m.kind == MobKind::Harrier { return None; }
    Some((if dead { Sung::Dying } else { Sung::Hurt }, if dead { 0.7 } else { 0.55 }, Throat::mob(m, gem_core::folk::person(m.kind).map(|p| p.name))))
}

/// Mouths, by the vowel they are nearest to.
const AH: [f32; 3] = [760., 1230., 2550.];
const UH: [f32; 3] = [600., 1150., 2400.];
const OO: [f32; 3] = [340., 850., 2250.];
const OH: [f32; 3] = [500., 900., 2350.];
const EE: [f32; 3] = [320., 2250., 3000.];
const EH: [f32; 3] = [640., 1700., 2500.];

impl Sung {
    /// Writes it down for a throat, and says what becomes of the throat in crying so.
    fn write(self, s: &mut Score, t: Throat, d: &mut Dice) -> Throat {
        s.clear();
        // What is small is quick.
        let k = t.size.clamp(0.25, 2.2).powf(0.45) * d.jit(0.12);
        let seg = |long: f32, f: [f32; 3], g: [f32; 3], voice: f32, air: f32| Seg { mark: b'V', long: long * k, f, g, from: f, to: g, voice, air, leant: 0.5, ..REST };
        let up = d.bi() * 0.8;
        let tune = |s: &mut Score, notes: &[(f32, f32)]| for (at, n) in notes { let at = at * s.long; s.note(at, n + up); };
        let breathes = if t.breath > 0. { 1. } else { 0. };
        match self {
            Sung::Growl => { s.put(seg(0.16, OO, UH, 0.8, 0.2)); s.put(seg(0.55, UH, OH, 1.1, 0.25)); s.put(seg(0.2, OH, OO, 0.5, 0.2)); tune(s, &[(0., -1.), (0.3, 1.), (1., -6.)]); Throat { rough: 0.8, push: 0.75, shakes: t.shakes.max(0.25), ..t } }
            Sung::Roar => { s.put(seg(0.1, OO, AH, 0.7, 0.4)); s.put(seg(0.75, AH, AH, 1.35, 0.5)); s.put(seg(0.45, AH, OH, 0.9, 0.5)); tune(s, &[(0., -3.), (0.14, 7.), (0.55, 5.), (1., -5.)]); Throat { rough: 0.55, push: 1., shakes: 0.3, ..t } }
            Sung::Shriek => { s.put(seg(0.06, EH, AH, 0.8, 0.4)); s.put(seg(0.42, AH, EH, 1.2, 0.5)); tune(s, &[(0., 6.), (0.3, 13.), (0.7, 12.), (1., 5.)]); Throat { rough: 0.3, push: 1., shakes: 0.6, ..t } }
            Sung::Stoop => { s.put(seg(0.5, EE, AH, 1.25, 0.5)); tune(s, &[(0., 17.), (0.25, 16.), (1., -2.)]); Throat { rough: 0.25, push: 1., shakes: 0.4, ..t } }
            Sung::Squeak => { for i in 0..2 + d.below(2) { s.put(seg(0.09, EE, EH, 0.9, 0.1)); let to = s.long; s.note(to - 0.09 * k, 2. + i as f32); s.note(to - 0.04 * k, 8. - i as f32); s.put(Seg { long: 0.05 * k, ..REST }); } Throat { push: 0.7, ..t } }
            Sung::Giggle => { let n = 4 + d.below(3); for i in 0..n { let at = s.long; s.put(seg(0.045, EH, EH, 0., 0.7 * breathes)); s.put(seg(0.075, EH, UH, 0.95, 0.15)); let fell = 9. - 1.4 * i as f32 + d.bi(); s.note(at, fell); s.note(s.long - 0.01, fell - 3.); } Throat { push: 0.6, breath: t.breath.max(0.2 * breathes), ..t } }
            Sung::Yelp => { s.put(seg(0.05, EH, AH, 0.9, 0.2)); s.put(seg(0.16, AH, UH, 1.1, 0.3)); tune(s, &[(0., 5.), (0.3, 12.), (1., 1.)]); Throat { push: 0.9, ..t } }
            Sung::Croak => { for i in 0..2 { s.put(seg(0.17, OH, UH, 1.2, 0.)); s.put(Seg { long: 0.07 * k, ..REST }); s.note(0.24 * k * i as f32, -14.); s.note((0.24 * i as f32 + 0.16) * k, -12.); } Throat { push: 0.9, rough: 0.35, ..t } }
            Sung::Hurt => { let mouth = if d.chance(0.5) { AH } else { UH }; s.put(Seg { sudden: true, ..seg(0.05, UH, mouth, 0.9, 0.5 * breathes) }); s.put(seg(0.2, mouth, UH, 1.1, 0.3 * breathes)); s.put(seg(0.1, UH, UH, 0.25, 0.5 * breathes)); tune(s, &[(0., 4.), (0.2, 8.), (1., -3.)]); Throat { push: 0.9, rough: t.rough.max(0.25), ..t } }
            Sung::Dying => { s.put(seg(0.08, UH, AH, 1., 0.4)); s.put(seg(0.45, AH, UH, 1.1, 0.4 * breathes)); s.put(seg(0.5, UH, OO, 0.55, 0.7 * breathes)); s.put(seg(0.5, UH, UH, 0.06, 0.5 * breathes)); tune(s, &[(0., 5.), (0.1, 7.), (0.5, -2.), (1., -12.)]); Throat { push: 0.7, rough: 0.45, shakes: t.shakes.max(0.5), ..t } }
            Sung::Cough => { for i in 0..2 + d.below(2) { s.put(Seg { sudden: true, ..seg(0.09, UH, UH, 0.35, 1.3) }); s.put(Seg { long: (0.07 + 0.03 * i as f32) * k, ..REST }); s.note(s.long - 0.1 * k, 1. - i as f32); } Throat { rough: 0.6, push: 0.7, breath: 1., ..t } }
            Sung::Moan => { s.put(seg(0.4, OO, OH, 0.8, 0.3)); s.put(seg(0.7, OH, AH, 1., 0.4)); s.put(seg(0.4, AH, OO, 0.6, 0.4)); tune(s, &[(0., -6.), (0.45, 3.), (0.7, 2.), (1., -5.)]); Throat { rough: 0.35, shakes: 0.5, ..t } }
            Sung::Wail => { s.put(seg(0.7, OO, OH, 0.8, 0.6)); s.put(seg(0.8, OH, AH, 1., 0.7)); s.put(seg(0.7, AH, OO, 0.7, 0.8)); tune(s, &[(0., 0.), (0.4, 9.), (0.6, 8.), (1., 1.)]); Throat { shakes: 0.7, breath: t.breath.max(0.6), ..t } }
            Sung::Bark => { s.put(Seg { sudden: true, ..seg(0.04, OO, UH, 0.9, 0.3) }); s.put(seg(0.15, UH, OH, 1.15, 0.25)); tune(s, &[(0., 0.), (0.3, 4.), (1., -4.)]); Throat { push: 0.95, rough: 0.4, ..t } }
            Sung::Call => { s.put(seg(0.12, OO, OH, 0.7, 0.2)); s.put(seg(0.36, OH, UH, 1., 0.2)); tune(s, &[(0., -4.), (0.6, 3.), (1., 1.)]); Throat { rough: 0.3, ..t } }
        }
    }
}

struct Voice { score: Box<Score>, tract: Tract, throat: Throat, place: Place, gain: f32, on: bool, filter: Svf, past: Past, side: f32 }
/// So many cry at once at the most. All that they need is there from the start.
const THROATS: usize = 4;
pub(crate) struct Cries { of: Vec<Voice>, dice: Dice, /// The throat the next cry comes out of, if it has been told.
    pub next: Option<Throat> }
impl Cries {
    pub fn new(sr: f32, seed: u32) -> Cries { Cries { of: (0..THROATS).map(|_| Voice { score: Default::default(), tract: Tract::new(sr), throat: Throat::MAN, place: HERE, gain: 0., on: false, filter: Svf::default(), past: [0.; 128], side: 0. }).collect(), dice: Dice::new(seed), next: None } }
    /// The quietest gives way when all are taken.
    pub fn add(&mut self, cry: Sung, t: Throat, at: Place, gain: f32) {
        // A small mouth moves little air.
        let gain = gain * at.gain.min(1.) * t.size.min(1.).sqrt();
        if gain < 0.01 { return; }
        let i = self.of.iter().position(|v| !v.on).unwrap_or_else(|| (0..THROATS).min_by(|a, b| self.of[*a].gain.total_cmp(&self.of[*b].gain)).unwrap_or(0));
        let v = &mut self.of[i];
        if v.on && v.gain > gain { return; }
        v.throat = cry.write(&mut v.score, t, &mut self.dice);
        v.tract.begin(-at.late.max(0.), &v.throat, self.dice.next());
        (v.place, v.gain, v.on, v.past, v.side) = (at, gain, true, [0.; 128], 0.);
        v.filter.clear();
    }
    pub fn run(&mut self, bus: &mut Bus, sr: f32) {
        for v in self.of.iter_mut().filter(|v| v.on) {
            let mut b: Buf = [0.; BLOCK];
            v.tract.run(&v.score, &v.throat, &mut b);
            v.filter.set(v.place.cut.min(HERE.cut), 0.7, sr);
            v.filter.run(Pass::Low, &mut b);
            bus.add(&b, &mut v.past, &mut v.side, v.gain * LOUD, v.place.pan, v.place.wet);
            if v.tract.done(&v.score) { v.on = false; }
        }
    }
}
/// Against talk: whoever cries does not hold back.
const LOUD: f32 = 1.5;
/// One cry by itself, dry, for whoever wants to look at it.
pub fn alone(cry: Sung, t: &Throat, sr: f32, seed: u32) -> Vec<f32> {
    let (mut score, mut tract, mut out) = (Box::new(Score::default()), Tract::new(sr), vec![]);
    let t = cry.write(&mut score, *t, &mut Dice::new(seed));
    tract.begin(0., &t, seed);
    while !tract.done(&score) { let mut b: Buf = [0.; BLOCK]; tract.run(&score, &t, &mut b); out.extend(b); }
    out
}
