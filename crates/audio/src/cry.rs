//! What has no words has a throat all the same: growls, shrieks, squeaks and the last breath, each a note or a few,
//! cried out of the pieces of whoever it is that cries. Which of them an event is stands here, and nowhere what it sounds like.

use crate::dsp::{BLOCK, Buf, Dice, Pass, Svf};
use crate::throat::Throat;
use crate::cast::Role;
use crate::mouth::{Mouth, Note, Score};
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

impl Sung {
    /// Writes down what a mouth does to cry so: hard or softly, once or again and again, up or down.
    fn write(self, s: &mut Score, t: &Throat, d: &mut Dice) {
        s.clear();
        // What is small is quick, and no two cries are one.
        let k = t.size.clamp(0.25, 2.6).powf(0.35);
        let up = d.bi() * 0.9;
        let mut go = |at: f32, long: f32, force: f32, loud: f32, tune: [f32; 3], tap: f32| {
            let key = d.next();
            s.add(Note { at: at * k, long: long * k * d.jit(0.12), tune: tune.map(|x| x + up + d.bi() * 0.4), loud, force, key, role: if self == Sung::Cough { Role::Cough } else { Role::Cry }, shut: 0., tap });
        };
        match self {
            Sung::Growl => go(0., 1.1, 0.35, 0.8, [-3., -2., -4.], 0.5),
            Sung::Roar => { go(0., 1.8, 1., 1.25, [-2., 1.5, -4.], 1.); }
            Sung::Shriek => go(0., 0.8, 1., 1.15, [1., 4., 1.], 0.4),
            Sung::Stoop => go(0., 0.8, 0.9, 1.15, [5., 4., -5.], 0.3),
            Sung::Squeak => { let n = 1 + (up > -0.3) as usize + (up > 0.5) as usize; for i in 0..n { go(0.17 * i as f32, 0.15, 0.6 - 0.1 * i as f32, 0.9, [0., 2., -1.], 0.); } }
            Sung::Giggle => go(0., 1.1, 0.5, 0.95, [1., 1., 0.], 0.2),
            Sung::Yelp => go(0., 0.32, 0.9, 1.1, [2., 5., 0.], 0.3),
            Sung::Croak => { for i in 0..2 { go(0.45 * i as f32, 0.4, 0.6, 1.1, [-1., 0., -2.], 0.); } }
            Sung::Hurt => go(0., 0.42, 0.8, 1.05, [2., 2.5, -1.5], 0.6),
            Sung::Dying => { go(0., 0.55, 1., 1.1, [2., 2., -1.], 0.8); go(0.5, 1.3, 0.3, 0.8, [0., -2., -8.], 0.9); }
            Sung::Cough => { let n = 2 + (up > 0.3) as usize; for i in 0..n { go(0.24 * i as f32, 0.2, 0.7 - 0.15 * i as f32, 0.9, [0., 0., -1.], 0.); } }
            Sung::Moan => go(0., 1.6, 0.3, 0.9, [-1., 0.5, -4.], 0.4),
            Sung::Wail => go(0., 2.2, 0.6, 1., [-1., 3., -2.], 0.3),
            Sung::Bark => go(0., 0.4, 0.8, 1.05, [0., 1., -2.], 0.7),
            Sung::Call => go(0., 0.8, 0.4, 0.85, [-1., 1., 0.], 0.5),
        }
    }
    /// What becomes of a throat that cries so.
    fn throat(self, t: Throat) -> Throat { Throat { push: t.push.max(0.65), rough: if matches!(self, Sung::Growl) { t.rough.max(0.3) } else { t.rough }, ..t } }
}

struct Voice { score: Box<Score>, mouth: Mouth, throat: Throat, place: Place, gain: f32, on: bool, filter: Svf, past: Past, side: f32 }
/// So many cry at once at the most. All that they need is there from the start.
const THROATS: usize = 4;
pub(crate) struct Cries { of: Vec<Voice>, dice: Dice, /// The throat the next cry comes out of, if it has been told.
    pub next: Option<Throat> }
impl Cries {
    pub fn new(sr: f32, seed: u32) -> Cries { Cries { of: (0..THROATS).map(|_| Voice { score: Default::default(), mouth: Mouth::new(sr), throat: Throat::MAN, place: HERE, gain: 0., on: false, filter: Svf::default(), past: [0.; 128], side: 0. }).collect(), dice: Dice::new(seed), next: None } }
    /// The quietest gives way when all are taken.
    pub fn add(&mut self, cry: Sung, t: Throat, at: Place, gain: f32) {
        // A small mouth moves little air.
        let gain = gain * at.gain.min(1.) * t.size.min(1.).sqrt();
        if gain < 0.01 { return; }
        let i = self.of.iter().position(|v| !v.on).unwrap_or_else(|| (0..THROATS).min_by(|a, b| self.of[*a].gain.total_cmp(&self.of[*b].gain)).unwrap_or(0));
        let v = &mut self.of[i];
        if v.on && v.gain > gain { return; }
        v.throat = cry.throat(t);
        cry.write(&mut v.score, &t, &mut self.dice);
        v.mouth.begin(-at.late.max(0.), &v.throat, self.dice.next());
        (v.place, v.gain, v.on, v.past, v.side) = (at, gain, true, [0.; 128], 0.);
        v.filter.clear();
    }
    pub fn run(&mut self, bus: &mut Bus, sr: f32) {
        for v in self.of.iter_mut().filter(|v| v.on) {
            let mut b: Buf = [0.; BLOCK];
            v.mouth.run(&v.score, &v.throat, &mut b);
            v.filter.set(v.place.cut.min(HERE.cut), 0.7, sr);
            v.filter.run(Pass::Low, &mut b);
            bus.add(&b, &mut v.past, &mut v.side, v.gain * LOUD, v.place.pan, v.place.wet);
            if v.mouth.done(&v.score) { v.on = false; }
        }
    }
}
/// Against talk: whoever cries does not hold back.
const LOUD: f32 = 1.5;
/// One cry by itself, dry, for whoever wants to look at it.
pub fn alone(cry: Sung, t: &Throat, sr: f32, seed: u32) -> Vec<f32> {
    let (mut score, mut mouth, mut out) = (Box::new(Score::default()), Mouth::new(sr), vec![]);
    cry.write(&mut score, t, &mut Dice::new(seed));
    let t = cry.throat(*t);
    mouth.begin(0., &t, seed);
    while !mouth.done(&score) { let mut b: Buf = [0.; BLOCK]; mouth.run(&score, &t, &mut b); out.extend(b); }
    out
}
