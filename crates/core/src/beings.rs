//! Creatures that are only rows: a line here for how tough, how quick and how loud, a blueprint and an anatomy in
//! `gem_matter`, and what they are made of in the bank. What this module does for them it does by asking the anatomy (what
//! runs on oil, what takes in stone, what is made of whatever it crossed), and never which of them it is. How they hunt is
//! `mobs::bonehand` and `minds`, like everybody else on two legs or none.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::crumbs::BIT;
use crate::ether::{Body, Cut, Flood, Skin, lean};
use crate::map::*;
use crate::nav::{self, clear};
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::beings::*;
use crate::tuning::minds::{GUARD_AWARE, GUARD_LOOKS, GUARD_WARY};
use gem_matter::bank::{carries, sears};
use gem_matter::{Can, Figure, Meet, Plan, Stuff, V, Zone, anatomy, chills, has, meet, plan};

#[path = "rejoin.rs"] pub mod rejoin;

pub struct Nature {
    pub hp: i32, /// Tiles in a second, on whole legs and full of whatever it runs on.
    pub speed: f32, /// How many times as long a blow is drawn back for and got over, and as far as it reaches.
    pub slow: f32, pub reach: f32, /// How long it reels, where a Bonehand reels for 1. A blow that does it no harm never makes it.
    pub flinch: f32, /// Tiles between one footfall and the next.
    pub stride: f32, /// What it does to whoever it kills is put down to this.
    pub who: &'static str, /// Its one voice. n: 0 wakes, 1 strikes, 2 falls, 3 something of its own, 4 a footfall.
    pub voice: Ev, /// Lies about until it hears something. Others stand and look.
    pub sleeps: bool, /// An edge makes two of it, and a side with too little for what it was is one of these.
    pub splits: Option<MobKind>,
    /// Where it is at home, from which floor down, and how many there may be on the first, second and third.
    pub homes: &'static [Biome], pub most: [usize; 3],
}
pub const WAKES: f32 = 0.;
pub const STRIKES: f32 = 1.;
pub const FALLS: f32 = 2.;
pub const OWN: f32 = 3.;
pub const TREADS: f32 = 4.;

pub fn nature(kind: MobKind) -> Option<&'static Nature> {
    use Biome::*;
    Some(match kind {
        MobKind::Golem => const { &Nature { hp: 8, speed: 2.3, slow: 1.5, reach: 1.3, flinch: 0.6, stride: 0.75, who: "a stone golem", voice: Ev::Grind, sleeps: true, splits: None, homes: &[Stone, Ember], most: [0, 1, 1] } },
        MobKind::Clockwork => const { &Nature { hp: 6, speed: 3.9, slow: 0.9, reach: 1.35, flinch: 0.6, stride: 0.55, who: "a clockwork guard", voice: Ev::Ratchet, sleeps: false, splits: None, homes: &[Timber, Ember, Stone, Cistern], most: [0, 1, 2] } },
        MobKind::Slime => const { &Nature { hp: 5, speed: 2.5, slow: 1.1, reach: 1., flinch: 0.8, stride: 0.8, who: "a slime", voice: Ev::Slosh, sleeps: false, splits: Some(MobKind::Gob), homes: &[Moss, Cistern, Bone, Timber], most: [1, 1, 2] } },
        MobKind::Gob => const { &Nature { hp: 2, speed: 3.6, slow: 0.9, reach: 0.9, flinch: 1.2, stride: 0.5, who: "half a slime", voice: Ev::Slosh, sleeps: false, splits: Some(MobKind::Gob), homes: &[], most: [0; 3] } },
        MobKind::Cinder => const { &Nature { hp: 9, speed: 2.4, slow: 1.3, reach: 1., flinch: 0.7, stride: 0.6, who: "a cinder", voice: Ev::Seethe, sleeps: false, splits: None, homes: &[Ember, Stone], most: [0, 1, 1] } },
        MobKind::Prism => const { &Nature { hp: 6, speed: 3.9, slow: 1., reach: 1.1, flinch: 0.8, stride: 0.55, who: "a prism", voice: Ev::Shiver, sleeps: false, splits: None, homes: &[Cistern, Stone, Bone], most: [0, 1, 1] } },
        MobKind::Briar => const { &Nature { hp: 12, speed: 0., slow: 1.4, reach: 1.6, flinch: 0.4, stride: 0.6, who: "a briar", voice: Ev::Rustle, sleeps: false, splits: None, homes: &[Moss, Timber, Cistern], most: [1, 1, 1] } },
        MobKind::Mimic => const { &Nature { hp: 5, speed: 3.3, slow: 1., reach: 1., flinch: 0.9, stride: 0.5, who: "what was not a crate", voice: Ev::Clatter, sleeps: true, splits: None, homes: &[Timber, Stone, Bone, Ember], most: [1, 1, 1] } },
        k => return crate::kept::kept(k).map(|k| &k.nature),
    })
}
/// Whether it is one of these.
pub fn made(kind: MobKind) -> bool { nature(kind).is_some() }
/// How many grains of that part of it are not there.
fn missing(m: &Mob, zone: Zone) -> usize { plan(m.figure()).slots.iter().zip(&m.body.skin).filter(|(s, k)| s.zone == zone && !k.held).count() }
/// What a heap of something on the floor is a heap of, for whoever can use it.
fn heap_of(kind: ThingKind) -> Option<Stuff> {
    match kind { ThingKind::Rubble => Some(Stuff::Stone), ThingKind::Crate | ThingKind::Barrel | ThingKind::Table | ThingKind::Shelf => crate::changes::mostly(kind), _ => None }
}

impl Mob {
    /// How a blow of its own goes: the common one, by its nature.
    pub(crate) fn reaches(&self, by: crate::minds::Move) -> crate::minds::Reach {
        let r = by.reach();
        nature(self.kind).map_or(r, |n| crate::minds::Reach { near: r.near * n.reach, tell: r.tell * n.slow / self.pep() * self.wits.turn.heft(), spent: r.spent * n.slow, ..r })
    }
    /// How lively it is: 1, unless it runs on something and that is running out.
    pub fn pep(&self) -> f32 {
        self.prism_light() *
        (RUN_DOWN + (1. - RUN_DOWN) * self.filled())
    }
    /// How much of what it runs on is left, 0 to 1.
    pub fn filled(&self) -> f32 { let full = anatomy(self.figure()).runs_on; if full > 0. { (1. - self.body.spent / full).clamp(0., 1.) } else { 1. } }
    /// What runs in it. Whatever is made of what it has crossed runs with that.
    pub fn sap(&self) -> Option<Stuff> { let a = anatomy(self.figure()); if a.drinks { self.wits.sap.or(a.bleeds) } else { a.bleeds } }
    /// Whether fire is anything to it.
    pub(crate) fn fears_fire(&self) -> bool { crate::ether::burnable(self.kind) && (!anatomy(self.figure()).drinks || self.sap().is_some_and(|s| s.row().tinder > 0.)) }
    /// Frozen through: it stands where it stood, and will not bend.
    pub fn stiff(&self) -> bool { self.wits.stiff }
    /// Whether a charge finds its way through all of it, wherever it stands.
    pub(crate) fn wired(&self) -> bool { let a = anatomy(self.figure()); a.drinks && self.sap().is_some_and(carries) }
}

/// What a grain of a body looks like once it is something else that runs: the colour of that, as light or dark as it was.
fn dyed(was: &gem_matter::Slot, into: Stuff) -> [u8; 3] {
    let Some(flow) = into.row().flow.filter(|_| was.stuff != into) else { return was.rgb };
    let light = |c: [u8; 3]| c.iter().map(|c| *c as f32).sum::<f32>() / 3.;
    // On the floor it is a skin with the dark under it; here there is light behind it.
    let k = (light(was.rgb) / 80.).clamp(0.45, 1.5) * (95. / light(flow.rgb)).clamp(0.8, 2.);
    // Frozen, it is white all through.
    let k = if thaws(into).is_some() { 0.6 + 0.5 * k } else { k };
    flow.rgb.map(|c| (c as f32 * k).smaller(255.) as u8)
}
/// Changes up to `n` grains of what `from` says into another stuff, those lowest down first.
fn steep(b: &mut Body, p: &Plan, high: impl Fn(usize) -> f32, n: usize, into: Stuff, from: impl Fn(Stuff) -> bool) -> usize {
    let mut of: Vec<(f32, usize)> = (0..p.slots.len()).filter(|i| b.skin[*i].held && b.skin[*i].stuff != into && from(b.skin[*i].stuff)).map(|i| (high(i), i)).collect();
    if of.len() > n { of.select_nth_unstable_by(n, |a, b| a.0.against(&b.0).then(a.1.cmp(&b.1))); of.truncate(n); }
    for (_, i) in &of { b.becomes(*i, into, dyed(&p.slots[*i], into)); }
    of.len()
}
/// Whether a stuff could be what a body is made of, rather than something stuck in it.
fn runs(s: Stuff) -> bool { s.row().flow.is_some() }
fn thaws(s: Stuff) -> Option<Stuff> { s.row().warmth.melts.map(|m| m.1) }
/// How far down the grains of a body reach.
fn lowest(b: &Body, spots: &[V]) -> f32 { spots.iter().zip(&b.skin).filter(|(_, k)| k.held).map(|(at, _)| at.2).fold(f32::MAX, Alike::smaller) }
/// Whether what a cut left of one can go on just as it is: it reaches down to `floor`, and enough of it is there. What hangs on nothing any
/// more comes off it, into `off`, by its place.
fn goes_on(m: &mut Mob, spots: &[V], floor: f32, off: &mut Vec<(usize, Skin)>) -> bool {
    if lowest(&m.body, spots) > floor || !m.enough() { return false; }
    let (f, mut fell) = (m.figure(), vec![]);
    m.body.loose(lean(f), &mut Flood::default(), &mut fell);
    for i in fell { let i = i as usize; off.push((i, m.body.drop(&plan(f).slots[i], i))); }
    m.enough()
}

/// Puts what is in `all` into the empty places of a body, from the heart outwards, and gives back what finds none. What was stuck in it goes
/// where the like of it belongs. Jelly goes anywhere.
fn fills(b: &mut Body, f: Figure, all: Vec<(usize, Skin)>) -> Vec<(usize, Skin)> {
    let (q, mut pose) = (plan(f), vec![]);
    gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut pose);
    let at: Vec<V> = q.slots.iter().map(|s| pose[s.part as usize].put(s.at)).collect();
    let (sum, n) = q.slots.iter().zip(&at).filter(|(s, _)| s.zone == Zone::Heart).fold((V::default(), 0f32), |a, (_, at)| (a.0 + *at, a.1 + 1.));
    let heart = sum * (1. / Alike::larger(n, 1.));
    let mut places: Vec<(f32, usize)> = at.iter().enumerate().filter(|(i, _)| !b.skin[*i].held).map(|(i, at)| ((*at - heart).len(), i)).collect();
    places.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
    let (mut jelly, mut stuck): (Vec<_>, Vec<_>) = all.into_iter().partition(|s| runs(s.1.stuff));
    for (_, i) in places {
        let s = &q.slots[i];
        let own = if runs(s.stuff) { None } else { stuck.iter().rposition(|k| k.1.stuff == s.stuff) };
        let Some((_, k)) = own.map(|k| stuck.remove(k)).or_else(|| jelly.pop()) else { continue };
        b.put(q, i, Skin { rgb: dyed(s, k.stuff), glow: s.glow, ..k });
    }
    jelly.extend(stuck);
    jelly
}

/// What one that comes apart knows of the others it was one with. It is kept in `Mob::wounds`, which nothing else uses, so a save has the shape
/// it had. A number from before is 0, and that is one nobody has cut.
#[derive(Clone, Copy)]
struct Kin {
    /// The id of the whole, or 0 for one that is whole still.
    of: u32, /// How many pieces this one may end as, itself among them.
    may: i32, /// How many pieces there were on the floor when they were last counted. 0 for one that has come since.
    about: i32, /// It was put down, and nobody has asked yet whether it was the last.
    owed: bool,
}
impl Kin {
    /// Ids from here on have no room beside the rest.
    const IDS: u32 = 1 << 23;
    fn of(m: &Mob) -> Kin {
        let w = m.wounds;
        let of = (w >> 8) as u32;
        Kin { of, may: if of == 0 { PIECES } else { w >> 5 & 7 }, about: w >> 1 & 15, owed: w & 1 == 1 }
    }
    fn tell(self, m: &mut Mob) { m.wounds = (self.of as i32) << 8 | self.may << 5 | self.about << 1 | self.owed as i32; }
}
impl Mob {
    /// A piece that is put down is not a whole one. Whoever counts hears of it when the last of them is: see `being_kin`.
    pub(crate) fn owes_kin(&mut self) -> bool {
        let kin = Kin::of(self);
        if kin.of == 0 || nature(self.kind).is_none_or(|n| n.splits.is_none()) { return false; }
        Kin { owed: true, ..kin }.tell(self);
        true
    }
}

impl World {
    pub(crate) fn being_says(&mut self, m: &Mob, what: f32) { if let Some(n) = nature(m.kind) { self.events.push(Event { kind: n.voice, x: m.x, y: m.y, h: m.h + 0.5, n: what, cells: 0, mob: Some(m.kind) }); } }

    // ------------------------------------------------------------ what it does that others do not
    /// Its works have stopped: it stands in the middle of whatever it was doing.
    pub(crate) fn being_held(&self, m: &mut Mob) -> bool { let held = self.time < m.wits.still_until; if held { m.since += DT; m.moving = false; } held }
    /// Says whether it has seen to itself, and the common mind may rest.
    pub(crate) fn being_acts(&mut self, m: &mut Mob, d: f32, dir: f32, speed: f32) -> bool {
        let Some(n) = nature(m.kind) else { return false };
        if m.mode == Mode::Chase && m.moving { m.v += speed * DT; if m.v > n.stride { m.v = 0.; self.being_says(m, TREADS); } }
        if let Some(did) = self.change_acts(m, d, dir, speed) { return did; }
        if self.being_flows(m, speed) { return true; }
        match m.mode {
            // Awake and at its post, it sees what is in front of it.
            Mode::Idle | Mode::Seek if !n.sleeps => { self.guard_watches(m, d, dir, WATCHES); true }
            Mode::Chase if anatomy(m.figure()).mends.is_some() => self.being_seeks(m, d, speed),
            Mode::Kneel if anatomy(m.figure()).mends.is_some() => { if m.t > REBUILDS { self.being_rebuilds(m); m.set(Mode::Chase); m.timer = 6.; } true }
            _ => false,
        }
    }
    /// A noise reaches it. One that sleeps gets up; one that stands looks where it came from.
    pub(crate) fn being_hears(&mut self, m: &mut Mob, n: &crate::sim::Noise, d: f32) {
        let Some(k) = nature(m.kind) else { return };
        if self.change_hears(m, n, d) { return; }
        if m.mode == Mode::Sleep && d <= n.r * 0.75 { m.set(Mode::Rise); self.being_says(m, WAKES); }
        else if !k.sleeps && n.mine && d <= n.r * 0.6 { self.guard_hears(m, (n.x, n.y), 4.); }
    }

    // ------------------------------------------------------------ on watch
    /// Whether it stands at a post with its eyes open. What has roots goes by what it feels.
    fn on_watch(&self, m: &Mob) -> bool { self.paired(m) || nature(m.kind).is_some_and(|n| !n.sleeps) && anatomy(m.figure()).roots.is_none() }
    /// One on watch that sees `far` tiles. The first it sees of somebody only makes it stop and turn its head: there is time to step back.
    /// It goes for whoever is still there when it has looked, and at once for whoever is close or has only just been looked for.
    pub(crate) fn guard_watches(&mut self, m: &mut Mob, d: f32, dir: f32, far: f32) {
        let (looks, sees) = (m.mode == Mode::Seek, self.watches_player(m, d, dir, far));
        let done = looks && m.t > GUARD_LOOKS;
        let wary = !looks && m.timer > 0.;
        if sees && (done || wary || d < GUARD_AWARE) { return self.guard_comes(m, 6.); }
        if done { m.set(Mode::Idle); m.timer = GUARD_WARY; return; }
        if looks {
            let to = (m.ty - m.y).arctangent2(m.tx - m.x);
            self.turn_toward(m, to);
        } else if sees { self.guard_looks(m, (self.player.x, self.player.y)); }
        else { m.timer = (m.timer - DT).larger(0.); }
    }
    /// A noise from there reaches one on watch. The first turns its head, and the next brings it for so many seconds.
    pub(crate) fn guard_hears(&mut self, m: &mut Mob, at: (f32, f32), seconds: f32) {
        match m.mode {
            Mode::Idle if m.timer > 0. => self.guard_comes(m, seconds),
            Mode::Idle => self.guard_looks(m, at),
            Mode::Seek => (m.tx, m.ty) = at,
            _ => {}
        }
    }
    /// A blow that it did not feel, or that its shield took, still tells it that somebody is there.
    pub(crate) fn guard_struck(&mut self, m: &mut Mob) { if matches!(m.mode, Mode::Idle | Mode::Seek) && self.on_watch(m) { self.guard_comes(m, 6.); } }
    fn guard_looks(&mut self, m: &mut Mob, at: (f32, f32)) {
        (m.tx, m.ty) = at;
        m.set(Mode::Seek);
        self.guard_calls(m);
    }
    fn guard_comes(&mut self, m: &mut Mob, seconds: f32) {
        // It has said so already if it stopped to look.
        if m.mode == Mode::Idle { self.guard_calls(m); }
        m.set(Mode::Chase);
        m.timer = seconds;
    }
    fn guard_calls(&mut self, m: &Mob) { if self.paired(m) { self.emit(Ev::BoneRise, m.x, m.y, 0.); } else { self.being_says(m, WAKES); } }

    // ------------------------------------------------------------ stone for stone
    /// The limb it misses most, and how much of that is left.
    fn being_lacks(&self, m: &Mob) -> Option<(Zone, f32)> {
        if m.body.skin.is_empty() { return None; }
        [Zone::LegL, Zone::LegR, Zone::ArmL, Zone::ArmR, Zone::Head].into_iter().chain(anatomy(m.figure()).shams.map(|_| Zone::Torso)).map(|z| (z, m.body.share(z))).filter(|z| z.1 < MISSES).min_by(|a, b| a.1.against(&b.1))
    }
    /// Short of a limb, and with a heap of what it is made of in sight, it goes there first.
    fn being_seeks(&mut self, m: &mut Mob, d: f32, speed: f32) -> bool {
        let (Some(stuff), Some((_, left))) = (anatomy(m.figure()).mends, self.being_lacks(m)) else { return false };
        // Not with somebody at its throat, while it has a fist to hit them with.
        if d < m.reaches(m.best()).near && !(m.disarmed() && left < 0.1) { return false; }
        let far = |t: &Thing| (t.x - m.x).hypotenuse(t.y - m.y);
        let heap = self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && far(t) < HEAP_SEEN && heap_of(t.kind) == Some(stuff) && clear(&self.floor, m.x, m.y, t.x, t.y, false)).min_by(|a, b| far(a.1).against(&far(b.1))).map(|(i, t)| (i, (t.x, t.y), far(t)));
        let heap = heap.map(|(i, to, far)| (Some(i), to, far));
        let piece = self.piece_near(m, stuff, HEAP_SEEN).map(|k| { let at = self.lost[k].at; (None, (at.0, at.1), (at.0 - m.x).hypotenuse(at.1 - m.y)) });
        // Whichever is nearer, and the heap where neither is.
        let near = match (heap, piece) { (Some(h), Some(p)) => Some(if p.2 < h.2 { p } else { h }), (h, p) => h.or(p) };
        let Some((i, to, far)) = near else { return false };
        if far < HEAP_REACH {
            let dir = (to.1 - m.y).arctangent2(to.0 - m.x);
            if m.ground_support() < crate::tuning::minds::CRAWLS || self.turn_toward(m, dir) { m.wits.wants = i; m.set(Mode::Kneel); self.being_says(m, OWN); }
            return true;
        }
        self.errand(m, to, speed)
    }
    /// The nearest thing broken off a building or a piece of furniture that lies still, is nobody's and has enough of that stuff in it for the limb it lacks.
    fn piece_near(&self, m: &Mob, stuff: Stuff, within: f32) -> Option<usize> {
        let (zone, _) = self.being_lacks(m)?;
        let need = missing(m, zone) as f32 * PIECE_GIVES;
        let far = |l: &crate::lost::Lost| (l.at.0 - m.x).hypotenuse(l.at.1 - m.y);
        self.lost.iter().enumerate().filter(|(_, l)| l.rests && far(l) < within
            && l.shard.as_ref().is_some_and(|s| !s.rooted && s.goods.is_none() && s.tie.is_none() && s.moored == 0)
            && l.body.skin.iter().filter(|s| s.held && s.stuff == stuff).count() as f32 >= need.larger(1.)
            && clear(&self.floor, m.x, m.y, l.at.0, l.at.1, false)).min_by(|a, b| far(a.1).against(&far(b.1))).map(|(k, _)| k)
    }
    /// What lies about goes into the gap, grain by grain, and what that leaves open is made up out of the heap. Then the heap
    /// is gone.
    fn being_rebuilds(&mut self, m: &mut Mob) {
        let (Some(stuff), Some((zone, _))) = (anatomy(m.figure()).mends, self.being_lacks(m)) else { return };
        let p = plan(m.figure());
        let need = missing(m, zone);
        let mut of: Vec<Skin> = vec![];
        let heap = if let Some(i) = m.wits.wants.take() {
            let t = &self.floor.things[i];
            if t.gone || (t.x - m.x).hypotenuse(t.y - m.y) > HEAP_REACH + 0.4 { return; }
            // Furniture is broken up, and what was in it is on the floor.
            let heap = crate::props::stance(&self.floor.things[i]).map(|s| s.0);
            if heap.is_some() { self.smash(i); } else { self.floor.things[i].gone = true; }
            heap
        } else {
            // Out of a fallen piece it takes what it needs, and the rest of that falls to crumbs.
            let Some(k) = self.piece_near(m, stuff, HEAP_REACH + 0.4) else { return };
            let mut l = self.lost.remove(k);
            let q = plan(l.figure);
            for (i, s) in q.slots.iter().enumerate() {
                if of.len() >= need { break; }
                if l.body.skin[i].held && l.body.skin[i].stuff == stuff { of.push(l.body.drop(s, i)); }
            }
            let share = (crate::tuning::adrift::SPLINTERS as f32 / (l.body.left as f32).larger(1.)).smaller(1.);
            if l.body.left > 0 { self.shard_crumbs(l, share); }
            None
        };
        let mut k = 0;
        while k < self.grains.len() && of.len() < need {
            let g = self.grains[k];
            if g.mind != crate::ether::Mind::Lie || g.stuff != stuff || g.pinned || (g.x - m.x).hypotenuse(g.y - m.y) > HEAP_REACH { k += 1; continue; }
            self.lift(k);
            self.grains.swap_remove(k);
            of.push(Skin { rgb: g.rgb, stuff, held: true, heat: (g.heat * 255.) as u8, glow: 0, frail: 0, worth: g.worth.larger(0.) });
        }
        // Lighter than what it was: it can be seen which limb is new. Broken furniture keeps its own colour.
        let own: Vec<[u8; 3]> = heap.map_or(vec![], |f| plan(f).slots.iter().filter(|s| s.stuff == stuff).map(|s| s.rgb).collect());
        while of.len() < need {
            let r = (of.len() as u32).wrapping_mul(0x9e37_79b1) >> 16;
            let k = 0.8 + 0.35 * r as f32 / 65536.;
            let rgb = if own.is_empty() { [158., 150., 136.] } else { own[r as usize % own.len()].map(|c| c as f32 * 1.2) };
            of.push(Skin { rgb: rgb.map(|c: f32| (c * k).smaller(255.) as u8), stuff, held: true, heat: 0, glow: 0, frail: 0, worth: 0. });
        }
        m.body.graft(p, zone, of);
        m.hp = (m.hp + (m.max_hp / 4).max(1)).smaller(m.max_hp);
        self.events.push(Event { kind: Ev::Knit, x: m.x, y: m.y, h: m.h + 0.6, n: m.id as f32, cells: need as u64, mob: Some(m.kind) });
    }

    // ------------------------------------------------------------ blows
    /// Before one lands: what is made of something that eats iron has some of the blade. Says whether what is struck is frozen
    /// through, and so is about to be a great many pieces.
    pub(crate) fn being_struck(&mut self, m: &mut Mob, damage: i32, cut: &Cut) -> bool {
        if self.change_struck(m, damage, cut) { return true; }
        if damage <= 0 || !anatomy(m.figure()).drinks { return false; }
        if m.stiff() { self.emit(Ev::IceBreaks, m.x, m.y, m.body.left as f32); return true; }
        // What is over the edge is what it meets, and iron if nothing is.
        let edge = self.blade_is();
        if let (Cut::Blade { .. }, Some(s)) = (cut, m.sap()) && meet(s, edge) == Some((Meet::Eat, true)) {
            if let Some(e) = &mut self.sim.edge { e.1 = e.1.larger(EATS_EDGE); }
            self.came(s, edge, m.x, m.y);
        }
        false
    }
    /// Whether there may be one piece more: of this one, and on this floor. Those cut off since the last count are in `self.mobs`, and each is
    /// taken for two, for the one it was cut from may have been whole until then.
    fn being_parts(&self, m: &Mob) -> bool {
        let kin = Kin::of(m);
        let since = self.mobs.iter().map(Kin::of).filter(|k| k.of != 0 && k.about == 0).count() as i32 * 2;
        kin.may > 1 && (kin.of != 0 || m.id < Kin::IDS) && kin.about + since + if kin.of == 0 { 2 } else { 1 } <= PIECES_ABOUT
    }
    /// Counts the pieces there are, for the next cut. When the last piece of one is put down the whole of it counts, once, and leaves what it had.
    fn being_kin(&mut self) {
        let comes_apart = |m: &Mob| nature(m.kind).is_some_and(|n| n.splits.is_some());
        let about = self.mobs.iter().filter(|m| comes_apart(m) && m.mode != Mode::Dead && Kin::of(m).of != 0).count() as i32;
        for k in 0..self.mobs.len() {
            if !comes_apart(&self.mobs[k]) { continue; }
            let kin = Kin::of(&self.mobs[k]);
            Kin { about: about.smaller(15), owed: false, ..kin }.tell(&mut self.mobs[k]);
            if !kin.owed || self.mobs.iter().any(|o| comes_apart(o) && { let q = Kin::of(o); q.of == kin.of && (q.owed || o.mode != Mode::Dead) }) { continue; }
            self.stats.kills += 1;
            // Whichever was the last, it is the loot of the whole.
            let mut whole = self.mobs[k].clone();
            whole.id = kin.of;
            self.spoils(&whole);
        }
    }
    /// After one that it lived through. An edge makes two of what has no bones to stop it, and the blade says where: each side keeps the
    /// grains it had, and what was stuck in them. Everything that was in the one is in the two of them, or on the floor.
    /// `ends`: the blow would put it down. Then it only comes apart if both sides can live, each with as little as there is.
    pub(crate) fn being_splits(&mut self, m: &mut Mob, damage: i32, cut: &Cut, way: (f32, f32), ends: bool) -> bool {
        let (Some(into), Cut::Blade { eye, normal }) = (nature(m.kind).and_then(|n| n.splits), *cut) else { return false };
        // What lands more as weight than as an edge presses it flat and parts nothing.
        let force = self.sim.force.unwrap_or_default();
        if damage <= 0 || force.edge <= force.blunt || !self.being_parts(m) { return false; }
        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
        let (p, had, footing, burning) = (plan(m.figure()), m.body.clone(), m.leg_support(), m.burning());
        let mut pose = std::mem::take(&mut self.sim.pose);
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
        let spots: Vec<V> = p.slots.iter().map(|s| pose[s.part as usize].put(s.at)).collect();
        self.sim.pose = pose;
        let over: Vec<bool> = spots.iter().map(|at| (*at - eye).dot(normal) >= 0.).collect();
        let held: Vec<usize> = (0..spots.len()).filter(|i| had.skin[*i].held).collect();
        // The larger side is still the one it was, and the other is somebody new.
        let most = held.iter().filter(|i| over[**i]).count() * 2 >= held.len();
        let side = if most { 1. } else { -1. };
        let id = self.sim.next_id;
        let mut other = self.mob_at(id, m.kind, m.x, m.y, m.face);
        other.body = Body::of(m.figure(), false, 0);
        (other.h, other.z, other.pz, other.vz) = (m.h, m.z, m.pz, m.vz);
        (other.wits.sap, other.wits.icy, other.wits.mixed) = (m.wits.sap, m.wits.icy, m.wits.mixed);
        other.clump = m.clump.clone();
        for i in held.into_iter().filter(|i| over[*i] != most) { let s = m.body.drop(&p.slots[i], i); other.body.put(p, i, s); other.body.inherits(&m.body, i); }
        // A side that has nothing under it any more does not hang in the air: it comes down in a lump.
        let floor = lowest(&had, &spots) + p.grain;
        let (mut off, mut born) = (vec![], vec![]);
        let mut stays = goes_on(m, &spots, floor, &mut off);
        if !stays && let Some(g) = self.being_closes(m, id + 1, into, &spots, &mut off) {
            if g.kind == m.kind { (m.body, stays) = (g.body, true); } else { born.push((g, side)); }
        }
        if goes_on(&mut other, &spots, floor, &mut off) { born.push((other, -side)); }
        else if let Some(g) = self.being_closes(&mut other, id, into, &spots, &mut off) { born.push((g, -side)); }
        let both = born.len() + stays as usize == 2;
        if !both && (ends || born.is_empty() && !stays) { m.body = had; return false; }
        // What neither has room for comes away where it was.
        let to = self.within(m.x, m.y);
        for (k, (i, s)) in off.into_iter().enumerate() {
            let (a, at) = (k as f32 * 2.4, spots[i]);
            let (x, y) = self.home(at.0, at.1, at.2, to);
            self.free(s.loose(x, y, at.2.larger(0.), (a.cosine() * 0.9 + way.0, a.sine() * 0.9 + way.1, 1.2), false));
        }
        if stays { m.refit_limp(&self.sim.pose, footing); }
        if born.is_empty() { return false; }
        self.sim.next_id += 2;
        // They part across the blade. Of a level cut the upper side goes the way the blade went, and the lower side the other way.
        let drawn = self.sim.touch.map_or(way, |t| (t.way.0, t.way.1));
        let k = if (drawn.0 * normal.0 + drawn.1 * normal.1) * normal.2 < 0. { -normal.2 } else { normal.2 };
        let apart = (normal.1 + drawn.1 * k).arctangent2(normal.0 + drawn.0 * k);
        // It lives by its size: of the life there was in it, and of the most it could have, each has the share its grains are.
        let share = |of: i32, n: u32| (of as f32 * n as f32 / had.left as f32) as i32;
        let (whole, most) = (if ends { 0 } else { m.hp }, m.max_hp);
        let mut life = whole;
        // The larger side may be cut again the more often. One that is alone keeps all of that.
        let kin = Kin::of(m);
        let kin = Kin { of: if kin.of == 0 { m.id } else { kin.of }, about: 0, ..kin };
        let less = if both { kin.may / 2 } else { 0 };
        let last = born.len() - 1;
        for (n, (mut g, side)) in born.into_iter().enumerate() {
            g.max_hp = share(most, g.body.left).max(1);
            g.hp = share(whole, g.body.left).clamp(1, g.max_hp);
            life -= g.hp;
            Kin { may: if both && n == last { less } else { kin.may - less }, ..kin }.tell(&mut g);
            g.hurt_until = self.time + CUT_AGAIN;
            g.reel(0.5);
            g.steps_back(apart, SPLITS_APART * side);
            if burning { self.kindle(&mut g, 0.1); }
            self.mobs.push(g);
        }
        self.being_says(m, OWN);
        if stays {
            m.max_hp = share(most, m.body.left).max(1);
            m.hp = life.clamp(1, m.max_hp);
            Kin { may: kin.may - less, ..kin }.tell(m);
            m.hurt_until = self.time + CUT_AGAIN;
            m.reel(0.5);
            m.steps_back(apart, SPLITS_APART * side);
            if burning && !m.burning() { self.kindle(m, 0.1); }
            return true;
        }
        self.appetite_drops(m);
        (m.gone, m.hp, m.body.leak) = (true, 0, 0.);
        m.set(Mode::Dead);
        true
    }
    /// What a cut has left without its middle, or without a foot on the floor, draws together in the middle of where it was, into the
    /// largest thing it is enough for: what it was, or else `into`. It fills that from the heart outwards and no further than its grains go, so it
    /// does not grow by being cut. What finds no place goes into `off`, and so does all of it if it is too little for either.
    fn being_closes(&self, m: &mut Mob, id: u32, into: MobKind, spots: &[V], off: &mut Vec<(usize, Skin)>) -> Option<Mob> {
        let p = plan(m.figure());
        let mut all: Vec<(usize, Skin)> = vec![];
        for (i, s) in p.slots.iter().enumerate() { if m.body.skin[i].held { all.push((i, m.body.drop(s, i))); } }
        let mid = all.iter().fold(V::default(), |a, s| a + spots[s.0]) * (1. / all.len().max(1) as f32);
        for kind in [m.kind, into] {
            let mut g = self.mob_at(id, kind, m.x, m.y, m.face);
            let f = g.figure();
            g.body = Body::of(f, false, m.body.rev);
            let over = fills(&mut g.body, f, all.clone());
            if !g.enough() { continue; }
            off.extend(over);
            (g.h, g.z, g.pz, g.vz) = (m.h, m.z, m.pz, m.vz);
            (g.wits.sap, g.wits.icy, g.wits.mixed) = (m.wits.sap, m.wits.icy, m.wits.mixed);
            self.slide_mob_body(&mut g, mid.0 - m.x, mid.1 - m.y, 0.3, true);
            return Some(g);
        }
        off.extend(all);
        None
    }
    /// A blow has gone in. What it runs on finds the hole.
    pub(crate) fn being_holed(&self, m: &mut Mob) { if anatomy(m.figure()).runs_on > 0. { m.body.leak += HOLED; } }
    /// A charge comes down here. What stands in the wet is `arc`'s to see to; this is whoever it goes through by themselves.
    pub(crate) fn being_charged(&mut self, x: f32, y: f32) {
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| made(m.kind) && m.fightable() && m.h < 0.4 && (m.x - x).hypotenuse(m.y - y) < 0.6) {
            if self.prism_feeds(m, crate::tuning::ether::ETHER_SHOT) { break; }
            if self.wades(m.x, m.y) || self.pools.at(m.x, m.y).is_some_and(|(s, _)| carries(s)) { continue; }
            if m.wired() { self.emit(Ev::Arc, m.x, m.y, 1.); self.wound(m, crate::tuning::wet::ARC_IRON, m.face, 0., Cut::None); }
            self.being_shorts(m);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// Its works take a charge badly.
    pub(crate) fn being_shorts(&mut self, m: &mut Mob) { let s = anatomy(m.figure()).shorts; if s > 0. && m.mode != Mode::Dead { self.being_stops(m, s); } }
    fn being_stops(&mut self, m: &mut Mob, secs: f32) {
        if self.time >= m.wits.still_until { self.being_says(m, OWN); }
        m.wits.still_until = m.wits.still_until.larger(self.time + secs);
        // The blow it was at has to be drawn back for again.
        if matches!(m.mode, Mode::Windup | Mode::Attack) { m.mode = Mode::Windup; m.t = 0.; }
    }

    // ------------------------------------------------------------ what is in them, and what they stand in
    pub(crate) fn being_step(&mut self) {
        if !self.mobs.iter().any(|m| made(m.kind) && !m.gone) { return; }
        self.briar_feels();
        let beat = self.sim.beat;
        let cold: Vec<(f32, f32, f32)> = self.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead).map(|m| (m.x, m.y, chills(m.figure()))).filter(|c| c.2 > 0.).collect();
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| made(m.kind) && !m.gone && m.mode != Mode::Dead && beat.wrapping_add(m.id * 3).is_multiple_of(EVERY)) {
            let a = anatomy(m.figure());
            let cold = m.h < 0.4 && !m.burning() && (cold.iter().any(|c| (c.0 - m.x).hypotenuse(c.1 - m.y) < c.2) || self.pools.at(m.x, m.y).is_some_and(|(s, _)| thaws(s).is_some()));
            if a.runs_on > 0. { self.being_runs(m, cold); }
            if a.drinks && m.mode != Mode::Dead { self.being_drinks(m, cold); }
            if m.mode != Mode::Dead { self.change_step(m, cold); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.being_kin();
        self.rejoin_step();
    }
    /// One that goes by what is in it: that burns off, is topped up out of a pool of the same, and is too thick when it is cold.
    fn being_runs(&mut self, m: &mut Mob, cold: bool) {
        let secs = EVERY as f32 * DT;
        let Some(stuff) = anatomy(m.figure()).bleeds else { return };
        if m.burning() && stuff.row().tinder > 0. {
            m.body.spent += BURNS_OFF * secs;
            m.body.roast += BURNS_IN * secs;
            if m.body.roast >= 1. { m.body.roast -= 1.; let a = m.face; self.wound(m, 1, a, 0., Cut::None); }
            if m.mode == Mode::Dead { return; }
        } else if m.body.leak < 1. && m.body.spent > 0. && m.h < 0.4 && !self.kept(m.x, m.y) {
            let got = self.pools.drain(m.x as i32, m.y as i32, LAPS * secs, |s| s == stuff);
            m.body.spent = (m.body.spent - got / crate::tuning::wet::DROP).larger(0.);
        }
        m.wits.chill = if cold { m.wits.chill + secs } else { (m.wits.chill - secs).larger(0.) };
        if m.wits.chill > SEIZES { m.wits.chill = SEIZES; self.being_stops(m, SEIZED); }
    }
    /// One that is made of what it crosses. It goes in from the feet up, and so does the cold.
    fn being_drinks(&mut self, m: &mut Mob, cold: bool) {
        let mine = m.sap().unwrap_or(Stuff::Water);
        // Water that walks into a fire is still water.
        let (tx, ty) = (m.x.floor() as i32, m.y.floor() as i32);
        if crate::wet::douses(mine) && m.h < 0.4 && !m.stiff() {
            for i in 0..self.fires.len() { if (self.fires[i].x, self.fires[i].y) == (tx, ty) && self.fires[i].fuel > 0. {
                (self.fires[i].fuel, self.fires[i].heat) = (0., 0.);
                self.sim.doused.push((tx, ty));
                self.came(mine, Stuff::Ember, m.x, m.y);
                self.steam(m.x, m.y);
            } }
        }
        let under = if m.h > 0.4 { None } else if self.wades(m.x, m.y) { Some(Stuff::Water) } else { self.pools.at(m.x, m.y).filter(|p| p.1 > 0.04).map(|p| p.0) };
        // What has set hard is a floor, and what a room is kept to tell is not to be drunk.
        let food = under.filter(|s| (*s != mine || m.wits.mixed) && !sears(*s) && gem_matter::bank::runs(*s) > 0. && !self.kept(m.x, m.y));
        let ice = mine.row().warmth.freezes.map(|f| f.1).filter(|_| cold);
        if food.is_none() && ice.is_none() && !m.wits.icy { return; }
        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
        let p = plan(m.figure());
        let mut pose = std::mem::take(&mut self.sim.pose);
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
        let high = |i: usize| pose[p.slots[i].part as usize].put(p.slots[i].at).2;
        let n = (p.slots.len() as f32 * STEEPS) as usize;
        if let Some(ice) = ice { steep(&mut m.body, p, high, n, ice, |s| s == mine); }
        else if m.wits.icy { for s in Stuff::ALL { if let Some(w) = thaws(s) { steep(&mut m.body, p, high, if self.fierce(m.x, m.y).is_some() { n * 3 } else { n / 4 }, w, |o| o == s); } } }
        else if let Some(s) = food {
            // It drinks what it gains, and gains no more than there is. Open water has no end.
            let open = self.wades(m.x, m.y);
            let n = if open { n } else { n.smaller((self.pools.on(tx, ty, |o| o == s) / BIT) as usize) };
            let drunk = steep(&mut m.body, p, high, n, s, runs);
            if !open { self.pools.drain(tx, ty, drunk as f32 * BIT, |o| o == s); }
        }
        self.sim.pose = pose;
        // What there is most of is what it is.
        let mut count = [0u32; Stuff::ALL.len()];
        for s in m.body.skin.iter().filter(|s| s.held) { count[s.stuff as usize] += 1; }
        let all: u32 = Stuff::ALL.iter().filter(|s| runs(**s)).map(|s| count[*s as usize]).sum();
        let icy: u32 = Stuff::ALL.iter().filter(|s| thaws(**s).is_some()).map(|s| count[*s as usize]).sum();
        m.wits.sap = Stuff::ALL.into_iter().filter(|s| runs(*s) && thaws(*s).is_none()).max_by_key(|s| (count[*s as usize], *s == mine)).filter(|s| count[*s as usize] > 0).or(Some(mine));
        m.wits.icy = icy > 0;
        m.wits.mixed = m.wits.sap.is_some_and(|s| count[s as usize] < all);
        let stiff = icy as f32 > all as f32 * STIFF;
        if stiff && !m.wits.stiff { self.emit(Ev::Freeze, m.x, m.y, icy as f32); }
        m.wits.stiff = stiff;
        if stiff { m.wits.still_until = m.wits.still_until.larger(self.time + EVERY as f32 * DT * 2.); if matches!(m.mode, Mode::Windup | Mode::Attack) { m.set(Mode::Chase); } }
    }

    // ------------------------------------------------------------ where they are found
    /// A few of them, after everybody else, where it suits them, and in the stead of a guard if one sleeps there: out of sight of the way in, and never
    /// in a doorway. Drawn from the floor by a dice of its own, so the floor is the same floor with them or without.
    pub(crate) fn being_settle(&mut self) {
        let d = self.depth;
        if !(1..=crate::tuning::FLOORS).contains(&d) { return; }
        let mut rng = Rng::named(self.seed, &format!("beings{d}:{}", self.cycle));
        // Whoever is put down draws the way they face from the run's own dice, and those must fall as if nobody had.
        let dice = self.sim.rng.clone();
        let walk = self.floor.steps(self.floor.start);
        let mut full: Vec<usize> = vec![];
        for kind in [MobKind::Golem, MobKind::Clockwork, MobKind::Slime].into_iter().chain(crate::kept::homely()) {
            for _ in 0..nature(kind).map_or(0, |n| n.most[d as usize - 1]) { if rng.chance(TURNS_UP) { self.being_put_down(kind, &walk, &mut rng, &mut full); } }
        }
        self.change_settle(&walk, &mut full);
        self.sim.rng = dice;
    }
    /// One of a kind, in a room that suits it and is not in `full`, and then is. Says whether there was one.
    pub(crate) fn being_put_down(&mut self, kind: MobKind, walk: &[u16], rng: &mut Rng, full: &mut Vec<usize>) -> bool {
        let Some(n) = nature(kind) else { return false };
        let (d, start) = (self.depth, self.floor.start);
        let solid: Vec<bool> = self.floor.flags.iter().map(|f| f & SOLID != 0).collect();
        let f = &self.floor;
        let busy = |r: &Room| full.contains(&r.id) || f.haven(r.id) || f.spawns.iter().any(|s| s.room == r.id && (matches!(s.kind, MobKind::Warden | MobKind::Keeper | MobKind::Sentry) || s.kind == MobKind::Bonehand && f.made_of(r.id).is_some()));
        let rooms: Vec<&Room> = f.rooms.iter().filter(|r| r.kind == RoomKind::Normal && (d > 1 || r.dist > 1) && n.homes.iter().map(|b| f.site(r.id).blend.share(*b)).sum::<f32>() > AT_HOME && !busy(r)).collect();
        if rooms.is_empty() { return false; }
        // Of its homes, where the ground is for what it is made of.
        let mid = rooms.iter().map(|r| (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.));
        let r = rooms[f.nature.pick(rng, mid, crate::nature::figure_wants(crate::ether::figure(kind)), crate::tuning::nature::HOMELY).expect("there are some")];
        let id = r.id;
        let doors: Vec<(f32, f32)> = f.doors.iter().map(|d| d.center()).collect();
        let wants = anatomy(crate::ether::figure(kind)).mends;
        let mut best: Option<(f32, f32, f32)> = None;
        for y in r.y..r.y + r.h { for x in r.x..r.x + r.w {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = f.idx(cx, cy);
            let far = |p: &(f32, f32)| (p.0 - cx).hypotenuse(p.1 - cy);
            if f.room_at[i] != id as i16 || f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || walk[i] == u16::MAX || far(&start) < 6. || doors.iter().any(|d| far(d) < 2.4) || clear(f, start.0, start.1, cx, cy, false) || nav::bumps(f, cx, cy, 0.45, &solid) { continue; }
            if f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) || f.spawns.iter().any(|s| far(&(s.x, s.y)) < 1.) { continue; }
            if anatomy(crate::ether::figure(kind)).roots.is_some() && !crate::changes::briar::may_stand(f, cx, cy) { continue; }
            // One that mends likes to lie by what it mends with.
            let near = f.things.iter().filter(|t| wants.is_some() && heap_of(t.kind) == wants).map(|t| far(&(t.x, t.y))).fold(9., Alike::smaller);
            let score = rng.unit() * 3. - if wants.is_some() { near } else { 0. };
            if best.is_none_or(|b| score > b.2) { best = Some((cx, cy, score)); }
        } }
        let Some((x, y, _)) = best else { return false };
        full.push(id);
        // In its very place in the list, too: others are known by theirs.
        let stead = self.mobs.iter().position(|m| m.kind == MobKind::Bonehand && m.room == id as i32);
        self.spawn(kind, x, y);
        let mut m = self.mobs.pop().expect("just made");
        // It has been drinking whatever there is where it lives.
        if anatomy(m.figure()).drinks { self.being_steeped(&mut m, match self.floor.laid_at(x, y) { Biome::Timber | Biome::Ember => Stuff::Oil, Biome::Moss | Biome::Bone => Stuff::Bile, _ => Stuff::Water }); }
        // Whoever puts a crate down does not set it square to the wall. This does.
        if anatomy(m.figure()).shams.is_some() { m.face = (m.face / std::f32::consts::FRAC_PI_2).round() * std::f32::consts::FRAC_PI_2; }
        match stead { Some(k) => self.mobs[k] = m, None => self.mobs.push(m) }
        true
    }
    /// All of it is this, from the start.
    pub(crate) fn being_steeped(&self, m: &mut Mob, stuff: Stuff) {
        let p = plan(m.figure());
        m.body = Body::of(m.figure(), true, m.body.rev);
        steep(&mut m.body, p, |_| 0., usize::MAX, stuff, runs);
        m.wits.sap = Some(stuff);
    }
}

/// Whether a figure has any way at all of getting about on legs or wings: one that has not throws itself.
pub(crate) fn legless(f: Figure) -> bool { !has(f, Can::Walk) && !has(f, Can::Fly) }
