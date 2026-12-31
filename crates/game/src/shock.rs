//! Whoever is struck answers at once, and in one motion with what the rules make of it: see `gem_matter::struck`. Here is who was struck in a step,
//! by what and how hard, how the rules have them now, and how soon a blow could find them again. All of it is read from the `World`.

use gem_matter::struck::{Beat, Contact, Has, Sent, Shaken, ready};
use gem_core::map::MobKind;
use gem_core::doors::DoorPose;
use gem_core::{Act, Mob, Mode, Weapon, World};
use gem_core::tuning::{felt::{BOOT, DRAGS, EDGE}, kick, traversal::AIR_KICK_WINDUP, tumble::{BACKS, SLIDES}};
use gem_matter::hands::{BLOW_LANDS, LIVE_SPAN};
use gem_matter::{Figure, Part, Stuff, V, Zone, plan};

/// The kilograms behind whatever the rules do not tell of, and behind a pressure, which gives all it has. Estimated.
const FIST: f32 = 2.5;
const ALL_OF_IT: f32 = 1e5;
/// For how long a hit holds the world still, in seconds, about: `game.rs` has .035 to .09 of it.
const HOLDS: f32 = 0.05;
/// The shortest windup there is, of a quick blow with a knife, in seconds. An edge is live before that is over.
const QUICKEST: f32 = 0.05;
/// How much further than its reach an arm goes with whoever swings it, in tiles.
const STEPS_IN: f32 = 0.8;

struct Seen { id: u32, hurt: f32, slips: (f32, f32), flung: (f32, f32), fresh: bool }
#[derive(Default)]
pub struct Shock { pub of: Shaken, seen: Vec<Seen>, last: u32, /// Which floor it was, how often made anew, and when.
    there: Option<(gem_core::places::PlaceId, u32, u32, f32)>, parts: Vec<Part>, spare: [Vec<Part>; 2] }

impl Shock {
    pub fn new() -> Shock { Shock { of: Shaken::new(), seen: Vec::with_capacity(64), ..Default::default() } }
    /// A floor opens: nobody on it has been struck, and what is the same of everybody of a figure is worked out now.
    fn opens(&mut self, w: &World) {
        self.of.forget();
        self.seen.clear();
        self.last = w.lost.iter().map(|l| l.id).max().unwrap_or(0);
        for m in w.mobs.iter().filter(|m| gem_matter::anatomy(m.figure()).apart) { ready(m.figure()); }
    }

    /// After every step of the world, before its events are taken, and in every beat it stands still for a hit.
    pub fn beat(&mut self, w: &World, held: bool) {
        let (seed, time) = (w.floor.which().seed, w.time);
        // Another floor, another run, or a time that has been already.
        if !self.there.is_some_and(|t| (t.0, t.1, t.2) == (w.floor.place, w.floor.anew, seed) && t.3 <= time) { self.opens(w); }
        self.there = Some((w.floor.place, w.floor.anew, seed, time));
        for s in &mut self.seen { s.fresh = false; }
        for m in w.mobs.iter().filter(|m| !m.gone && gem_matter::anatomy(m.figure()).apart) {
            let now = Seen { id: m.id, hurt: m.hurt_until, slips: m.slips, flung: m.flung, fresh: true };
            let was = match self.seen.iter_mut().find(|s| s.id == m.id) { Some(s) => std::mem::replace(s, now), None => { self.seen.push(now); continue; } };
            // What only burns or bleeds pushes nobody.
            let pushed = was.hurt != m.hurt_until && (m.stuck > 0. || m.slips != was.slips || m.flung != was.flung) || w.felt().iter().any(|f| f.who == m.id);
            if pushed && m.mode != Mode::Dead { self.met(w, m, held); }
        }
        let newest = w.lost.iter().map(|l| l.id).max().unwrap_or(0).max(self.last);
        if newest > self.last {
            for s in 0..self.seen.len() { if !self.seen[s].fresh || w.mobs.iter().any(|m| m.id == self.seen[s].id && m.mode == Mode::Dead) { self.fallen(w, self.seen[s].id, held); } }
            self.last = newest;
        }
        self.seen.retain(|s| s.fresh);
        let Shock { of, parts, spare, .. } = self;
        of.tick(|id, tick| {
            if let Some(m) = w.mobs.iter().find(|m| m.id == id && !m.gone && m.mode != Mode::Dead) {
                stands(w, m, parts, spare);
                let has = if m.limp.is_some() { Has::Sways } else if m.mode == Mode::Stagger { Has::Staggers } else { Has::Stands };
                let free = |q: V| open(w, q.0, q.1);
                tick(&Beat { parts, has, held: held || m.stuck > 0., soon: soon(w, m), free: near_wall(w, m.x, m.y).then_some(&free) });
                return true;
            }
            let Some(l) = w.lost.iter().filter(|l| l.owner == id && l.limp.is_some()).max_by_key(|l| l.body.left) else { return false };
            let free = |q: V| open(w, q.0, q.1);
            tick(&Beat { parts: &l.parts, has: Has::Dead, held: held || l.limp.as_ref().is_some_and(|l| l.waits > 0.), soon: 9., free: near_wall(w, l.at.0, l.at.1).then_some(&free) });
            true
        });
    }

    /// Somebody alive was struck in this step.
    fn met(&mut self, w: &World, m: &Mob, still: bool) {
        let f = m.figure();
        stands(w, m, &mut self.parts, &mut self.spare);
        let whole = m.body.skin.is_empty();
        let held = |i: usize| if m.body.skin[i].held { Some(m.body.skin[i].stuff) } else { None };
        let bone = m.limp.as_ref().map(|l| l.met as usize);
        // One that has no bones of its own slides as a whole, and faster the further it has to go.
        let far = V(m.slips.0, m.slips.1, 0.);
        let slides = far.norm() * (far.len() * SLIDES).min(BACKS);
        let Some((c, heavy)) = told(w, m.id).or_else(|| contact(w, f, &self.parts, bone, if m.flung == (0., 0.) { m.slips } else { m.flung }, &|i| whole || m.body.skin[i].held)) else { return };
        let flung = V(m.flung.0, m.flung.1, m.vz);
        let sent = |k: usize| m.limp.as_ref().and_then(|l| l.limbs.get(k)).map_or((slides + flung, V::default()), |l| (l.v + flung, l.spin));
        // Whoever neither reels nor slides gets the push itself.
        let goes: Option<&dyn Fn(usize) -> (V, V)> = if m.limp.is_some() || far.len() > 1e-3 || flung.len() > 1e-3 { Some(&sent) } else { None };
        self.of.meets(m.id, f, &self.parts, if whole { None } else { Some(&held) }, (!flies(m)).then_some(0.), &c, &Sent { heavy, still: m.stuck.max(0.) + if still { HOLDS } else { 0. }, goes, dead: false, slides: m.limp.is_none() && m.flung == (0., 0.) });
    }

    /// Somebody was killed in this step, and the largest piece of them is what falls.
    fn fallen(&mut self, w: &World, id: u32, still: bool) {
        let Some(l) = w.lost.iter().filter(|l| l.owner == id && l.id > self.last && l.limp.is_some()).max_by_key(|l| l.body.left) else { return };
        let Some(limp) = &l.limp else { return };
        let held = |i: usize| if l.body.skin[i].held { Some(l.body.skin[i].stuff) } else { None };
        let sent = |k: usize| limp.limbs.get(k).map_or(Default::default(), |l| (l.v, l.spin));
        let Some((c, heavy)) = told(w, id).or_else(|| contact(w, l.figure, &l.parts, Some(limp.met as usize), limp.tips, &|i| l.body.skin[i].held)) else { return };
        self.of.meets(id, l.figure, &l.parts, Some(&held), Some(0.), &c, &Sent { heavy, still: limp.waits.max(0.) + if still { HOLDS } else { 0. }, goes: Some(&sent), dead: true, slides: false });
    }
}

/// How the rules have somebody at the end of the step, as it is drawn.
fn stands(w: &World, m: &Mob, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
    m.stand_drawn(w, w.drawn_mob_at(m, 1.), &|i| { let d = &w.floor.doors[i]; let (x, y) = d.center(); DoorPose { open: d.open, ground: w.floor.ground_at(x, y), grate: (d.grate_until > w.time) as u8 as f32 } }, out, spare);
}
fn flies(m: &Mob) -> bool { matches!(m.kind, MobKind::Bats | MobKind::Moth | MobKind::Wisp | MobKind::Reaper | MobKind::Harrier) }
fn open(w: &World, x: f32, y: f32) -> bool { w.floor.tiles[w.floor.idx(x, y)].open() }
fn near_wall(w: &World, x: f32, y: f32) -> bool { [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| !open(w, x + d.0, y + d.1)) }

/// The hardest push that one was told of in this step, and the kilograms behind it.
fn told(w: &World, id: u32) -> Option<(Contact, f32)> {
    let f = w.felt().iter().filter(|f| f.who == id && f.push.len() > 1e-3).max_by(|a, b| a.push.len().total_cmp(&b.push.len()))?;
    let heavy = if f.behind > 0. { f.kilos() } else { ALL_OF_IT };
    Some((Contact { at: f.at, way: f.push.norm(), push: f.newton_seconds(), drags: f.over, on: f.on, by: f.by }, heavy))
}

/// Where it was met, by what and how hard, where the rules do not say so. The bone is the one the rules pushed. The place is the one of it nearest to
/// where the nearest player looks. And how many kilograms were behind it.
fn contact(w: &World, f: Figure, parts: &[Part], bone: Option<usize>, slips: (f32, f32), held: &dyn Fn(usize) -> bool) -> Option<(Contact, f32)> {
    let (p, b) = (plan(f), gem_matter::bones::frame(f));
    let to = parts.first()?.at;
    let (k, who) = w.everybody().min_by(|a, b| { let d = |p: &gem_core::Player| (p.x - to.0).hypot(p.y - to.1); d(a.1).total_cmp(&d(b.1)) })?;
    let eye = V(who.x, who.y, who.eyes());
    let (up, flat) = w.nods(k).sin_cos();
    let look = V(who.face.cos() * flat, who.face.sin() * flat, up);
    let off = |q: V| { let d = q - eye; (d - look * d.dot(look)).len() + d.len() * 0.3 };
    let (i, at) = p.slots.iter().enumerate().filter(|(i, s)| s.zone != Zone::Held && bone.is_none_or(|k| b.of[s.part as usize] as usize == k) && held(*i))
        .map(|(i, s)| (i, parts[s.part as usize].put(s.at))).min_by(|a, b| off(a.1).total_cmp(&off(b.1)))?;
    let way = V(slips.0, slips.1, 0.);
    let way = if way.len() > 1e-3 { way } else { V(look.0, look.1, 0.) };
    let heavy = match who.act { Act::Kick => BOOT, Act::Attack if who.arms.hand_blow().is_none() => behind(who.gear.like(who.weapon)), _ => FIST };
    Some((Contact { at, way: way.norm(), push: heavy * EDGE, drags: DRAGS, on: p.slots[i].stuff, by: Stuff::Iron }, heavy))
}
/// The kilograms behind the edge of a weapon: its own, and some of the arm's. Estimated: a hand and half a forearm.
pub fn behind(a: Weapon) -> f32 { a.carry_kg() + 1. }

/// In how many seconds the next blow could find that one, at the earliest.
///
/// The rules have no time in which nobody can be struck again (`hurt_until` only says whether a cut counts as a new one). What there is, is
/// `actions` in `sim.rs`: nobody strikes or kicks while they are in `Act::Attack`, `Act::Kick` or `Act::Hurt`, nor before `ready_at` and `kick_at`, and
/// then an edge is live from `LIVE_SPAN.0` of its stroke on (`swing_step`), and a boot at the end of its windup. It is asked of everybody in the party,
/// whichever hand it is in, and of every shaft that flies. Whoever is out of reach has to come first.
pub fn soon(w: &World, m: &Mob) -> f32 {
    let mut soon = 9f32;
    for (_, p) in w.everybody().filter(|(_, p)| p.stands()) {
        let (wind, back) = p.swing_times();
        let live = wind * LIVE_SPAN.0 / BLOW_LANDS;
        let next = |t: f32| if t <= 0. { 0. } else { t };
        // With a hand free again, whatever is quickest.
        let (strikes, kicks) = (next(p.ready_at - w.time) + QUICKEST, next(p.kick_at - w.time) + kick::WINDUP.min(AIR_KICK_WINDUP));
        let then = strikes.min(kicks);
        let shoots = p.working_arm().balls > 0 || p.weapon.uses_shafts();
        let t = match p.act {
            Act::Attack if p.swing.met > 0. => next(wind + back - p.act_t) + QUICKEST,
            // It has gone by, or it is still to come.
            Act::Attack if p.act_t > wind + 0.35 * back => next(wind + back - p.act_t) + QUICKEST,
            Act::Attack => next(live - p.act_t),
            Act::Charge => next(live - p.act_t),
            Act::Kick if p.act_t < p.kick_windup() => p.kick_windup() - p.act_t,
            Act::Kick => next(kick::LASTS - p.act_t) + QUICKEST,
            _ => then,
        };
        let reach = p.working_arm().reach.max(kick::REACH) + STEPS_IN;
        let away = ((p.x - m.x).hypot(p.y - m.y) - m.girth() - reach).max(0.) / 5.;
        soon = soon.min(if shoots { t } else { t + away });
    }
    let mid = V(m.x, m.y, m.z + 0.8);
    for s in w.flying_shafts() {
        let (to, fast) = (mid - s.shot.at, s.shot.v.len());
        // One that goes by, or away, finds nobody here.
        let along = to.dot(s.shot.v.norm());
        if along > -1. && (to - s.shot.v.norm() * along).len() < 1.5 { soon = soon.min(((along - 1.) / fast.max(1.)).max(0.)); }
    }
    soon
}
