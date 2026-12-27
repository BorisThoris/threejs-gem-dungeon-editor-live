//! How a creature makes do. What it does next is asked of its body (`Mob::can`), of what lies about and of what the bank says
//! would hurt it, never of its name: a blow needs a weapon and a hand, a rake needs an arm, and whoever has neither puts its
//! head down. Every one of them is drawn back for before it comes, so it can be seen and got out of the way of.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::nav::{self, FAR, clear};
use crate::state::*;
use crate::tuning::minds::*;
use crate::tuning::{BONE_CLAWS, BONE_REACH, BONE_WINDUP, DT};
use gem_matter::{Can, Figure, Meet, Stuff, Zone, anatomy, has, plan, bank::{carries, sears}, meet};
use std::f32::consts::PI;

/// A way of hurting somebody.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Move { /// With what is in its hand.
    #[default] Blow, /// With the hand.
    Rake, /// Head down, with all of it.
    Ram, /// From the ground, at the ankles.
    Lunge }
crate::pack::pack_enum!(Move { Blow, Rake, Ram, Lunge });
/// How near it begins, how long it is drawn back for, how far it carries whoever does it, and how long they are open after.
#[derive(Clone, Copy, Debug)]
pub struct Reach { pub near: f32, pub tell: f32, pub dash: f32, pub spent: f32 }
impl Move {
    pub fn reach(self) -> Reach {
        match self {
            Move::Blow => Reach { near: BONE_REACH, tell: BONE_WINDUP, dash: 0., spent: 0.7 },
            Move::Rake => Reach { near: BONE_CLAWS, tell: RAKE_TELL, dash: 0., spent: 0.7 },
            Move::Ram => Reach { near: RAM_NEAR, tell: RAM_TELL, dash: RAM_GOES, spent: DASH_SPENT },
            Move::Lunge => Reach { near: LUNGE_NEAR, tell: LUNGE_TELL, dash: LUNGE_GOES, spent: DASH_SPENT },
        }
    }
}

/// What a creature has in mind besides its `Mode`. Times are of the world.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wits {
    /// The blow it is in the middle of, and whether that has landed.
    pub by: Move, pub(crate) landed: bool,
    /// Where it last heard something, for one that cannot see.
    pub heard: Option<(f32, f32)>, /// And what else it does about that: see `blind`.
    pub gropes: crate::blind::Gropes,
    /// The most armour it ever had on, 0 to 1.
    pub(crate) wore: f32, /// How much longer than it needs it draws back, so that it is heard: see `fair`.
    pub(crate) grace: f32,
    /// It has run to the others once, and to where; from when it dares to come in again.
    pub(crate) ran: bool, pub(crate) dares_at: f32,
    /// Which way round it goes, how long it has been kept from where it wants to be, and until when it does not care.
    side: f32, balked: f32, driven_until: f32,
    /// Water it is running to, and balm. The furniture it means to have a piece of, and when it may look for another.
    pub(crate) water: Option<(f32, f32)>, pub(crate) balm: Option<(f32, f32)>, /// Its works stand still until then; how long it has been cold. See `crate::beings`.
    pub(crate) still_until: f32, pub(crate) chill: f32,
    /// What it is made of, for one that is made of what it drinks; whether any of that is ice, and whether most is.
    pub(crate) sap: Option<Stuff>, pub(crate) icy: bool, pub(crate) stiff: bool, /// Something else is in it still.
    pub(crate) mixed: bool, /// What has become of a body that changes. See `crate::changes`.
    pub turn: crate::changes::Turn,
    pub(crate) wants: Option<usize>, pub(crate) looks_at: f32,
    /// What it has an appetite for just now; when it looks about again, bites again and cries out again; and until when it
    /// keeps what it has eaten. See `appetite`.
    pub want: Option<crate::appetite::Want>, pub(crate) hungry_at: f32, pub(crate) bites_at: f32, pub(crate) squeals_at: f32, pub(crate) full_until: f32,
}
crate::pack::pack!(Wits {
    by, landed, heard, gropes, wore, ran, dares_at, side, balked, driven_until, water, balm, still_until, chill, sap, icy, stiff, mixed, wants, looks_at,
    want, hungry_at, bites_at, squeals_at, full_until, turn, grace });
/// What everybody may know of everybody while they act.
#[derive(Clone, Copy)]
pub struct Folk { pub(crate) id: u32, pub(crate) kind: MobKind, pub(crate) x: f32, pub(crate) y: f32 }

impl Mob {
    /// What it would do to somebody within reach, with what is left of it.
    pub fn best(&self) -> Move {
        if self.ground_support() < CRAWLS || crate::beings::legless(self.figure()) { Move::Lunge }
        else if self.can_use(Move::Blow) { Move::Blow }
        else if self.can_use(Move::Rake) { Move::Rake }
        else { Move::Ram }
    }
    /// A blow still needs its contact and its striking organ when it comes, however far along it already was.
    pub(crate) fn can_use(&self, by: Move) -> bool {
        use crate::tuning::footing::PURCHASE;
        if !self.has_control() { return false; }
        let f = self.figure();
        let steady = self.ground_support() >= CRAWLS;
        match by {
            Move::Blow => steady && !self.disarmed() && self.can(Can::Grip) > 0.,
            Move::Rake => steady && if has(f, Can::Claw) { self.can(Can::Claw) >= RAKES } else { self.limb(Zone::ArmL).larger(self.limb(Zone::ArmR)) >= PURCHASE },
            Move::Ram => steady && !self.rooted() && self.limb(Zone::Head) >= PURCHASE,
            Move::Lunge => !self.rooted() && !self.flies() && self.can_drag() >= PURCHASE,
        }
    }
    /// It strikes with one arm and nothing to steady it.
    fn one_armed(&self) -> bool { self.can(Can::Claw) < 0.6 }
    /// How long the blow it is at is drawn back for, and how long it is open afterwards.
    pub fn tell(&self) -> f32 {
        if self.kind == MobKind::Warden && matches!(self.wits.by, Move::Blow | Move::Rake) { return self.wits.grace + crate::tuning::WARDEN_WINDUP * self.arms(); }
        let r = self.reaches(self.wits.by);
        self.wits.grace + if self.wits.by != Move::Blow { r.tell } else { r.tell * self.arms() * if self.one_armed() { ONE_ARM_SLOWER } else { 1. } }
    }
    pub(crate) fn spent(&self) -> f32 { let r = self.reaches(self.wits.by); if self.wits.by == Move::Blow && self.one_armed() { ONE_ARM_SPENT } else { r.spent } }
    /// Over what the pose says: how far it tips forward and to the side, and how high it is off the ground.
    pub(crate) fn poise(&self) -> (f32, f32, f32) {
        if self.kind == MobKind::Crown { return (0., 0., 0.); }
        let r = self.reaches(self.wits.by);
        let (back, out) = match self.mode { Mode::Windup => ((self.t / self.tell()).smaller(1.), 0.), Mode::Attack => (0., (1. - (self.t / r.spent).smaller(1.)).raised(2)), _ => return (0., 0., 0.) };
        match self.wits.by {
            Move::Lunge => (-0.45 * back + 0.25 * out, 0., 0.10 * back + 0.9 * out * (1. - out)),
            Move::Ram => (0.75 * back + 0.95 * out, 0., 0.),
            // The one arm swings the whole of it round.
            Move::Blow if self.one_armed() && self.kind != MobKind::Warden => (0., 0.35 * back - 0.45 * out, 0.),
            _ => (0., 0., 0.),
        }
    }
    /// It had armour, and has lost it.
    pub fn shorn(&self) -> bool { self.wits.wore > 0.5 && self.armour() < SHORN }
    /// A Harrier that will not fly again.
    pub(crate) fn downed(&self) -> bool { self.can(Can::Fly) <= FLIES }
}

/// What share of a blow is felt, when the armour took so much of it, 0 to 1. Whoever is plates on straps feels it more where
/// there are none.
pub(crate) fn harm(f: Figure, stopped: f32) -> f32 {
    if anatomy(f).straps > 0. { 1. - PLATES_SPARE * stopped + OPEN_FEELS * (1. - stopped) } else { 1. - crate::tuning::ether::ARMOUR_SPARES * stopped }
}
/// The plates that hang by too little now, and so come off, added to what a blow has struck off.
pub(crate) fn unstrapped(f: Figure, b: &crate::ether::Body, off: &mut Vec<(usize, bool)>) {
    let straps = anatomy(f).straps;
    if straps <= 0. || b.worn == 0 { return; }
    if gem_matter::bulky(f) { return crate::crown::unhung(f, b, off); }
    let p = plan(f);
    let mut of = vec![(0u32, 0u32); p.parts];
    for (s, k) in b.skin.iter().zip(&p.slots).filter(|(_, k)| k.worn) { let o = &mut of[k.part as usize]; *o = (o.0 + s.held as u32, o.1 + 1); }
    for (i, k) in p.slots.iter().enumerate() { if k.worn && b.skin[i].held { let (held, all) = of[k.part as usize]; if (held as f32) < all as f32 * (1. - straps) { off.push((i, false)); } } }
}

impl World {
    /// The gun is loaded with ether, and in the hand.
    pub fn shows_ether(&self) -> bool { self.player.ether_round() }

    pub(crate) fn muster(&mut self, mobs: &[Mob]) {
        self.sim.folk.clear();
        self.sim.folk.extend(mobs.iter().filter(|m| m.mode != Mode::Dead && !m.gone).map(|m| Folk { id: m.id, kind: m.kind, x: m.x, y: m.y }));
    }
    pub(crate) fn lives(&self, id: u32) -> bool { self.sim.folk.iter().any(|f| f.id == id) }

    // ------------------------------------------------------------ what it will not step in
    /// Whether this one would rather not stand here, by what the bank says of what lies there and of what it is made of.
    pub fn dreads(&self, m: &Mob, x: f32, y: f32) -> bool {
        let burns = m.fears_fire();
        if self.overhung(x, y) { return true; }
        if burns && self.hot(x, y) { return true; }
        if self.gas_dreads(m, x, y) { return true; }
        if self.change_shuns(m, x, y) { return true; }
        let shock = self.shows_ether() && (self.player.x - x).hypotenuse(self.player.y - y) < SHOCK_FEARED;
        if shock && self.wades(x, y) { return true; }
        if self.poison_at(x, y, false) > crate::tuning::poison::SEEN && m.quick() { return true; }
        let Some((s, deep)) = self.pools.at(x, y) else { return false };
        // What runs in it does it no harm.
        if deep < 0.1 || m.sap() == Some(s) { return false; }
        let iron = m.armour() > 0.2 || m.kind == MobKind::Warden;
        burns && sears(s) || iron && meet(s, Stuff::Iron) == Some((Meet::Eat, true)) || shock && carries(s)
    }
    /// Where to put its feet on the way `to`: round what it dreads, or nowhere until it has had enough of waiting. Whoever is
    /// blind walks into it, and so does whoever burns or runs for its life.
    pub(crate) fn wend(&self, m: &mut Mob, to: (f32, f32), r: f32) -> Option<(f32, f32)> {
        if !m.walks() || m.blind() || m.burning() || m.mode == Mode::Flee || self.time < m.wits.driven_until { return Some(to); }
        let (dx, dy) = (to.0 - m.x, to.1 - m.y);
        let way = dy.arctangent2(dx);
        let safe = |a: f32, far: f32| { let p = (m.x + a.cosine() * far, m.y + a.sine() * far); !self.dreads(m, p.0, p.1) && !nav::bumps(&self.floor, p.0, p.1, r, &self.sim.walk) };
        if self.dreads(m, m.x, m.y) {
            // In it already: out by the shortest way, and of two the one that is nearer to where it was going.
            for far in [0.4, 0.8, 1.3] { for k in [0., 1., -1., 2., -2., 3., -3., 4.] { let a = way + k * PI / 4.; let p = (m.x + a.cosine() * far, m.y + a.sine() * far); if safe(a, far) && crate::mobs::open_line(&self.floor, m.feet_at(), p, r, &self.sim.walk) { return Some(p); } } }
            // No better air so near. With nothing else on its mind it goes to the nearest there is, through more of this.
            return if matches!(m.mode, Mode::Idle | Mode::Wander) { self.gas_out(m, r).or(Some(to)) } else { Some(to) };
        }
        let far = dx.hypotenuse(dy).smaller(LOOKS_AHEAD);
        let ahead = |a: f32| [0.15, 0.3, 0.6, 1.].iter().all(|k| !self.dreads(m, m.x + a.cosine() * far * k, m.y + a.sine() * far * k));
        if ahead(way) { m.wits.balked = (m.wits.balked - DT * 0.5).larger(0.); if m.wits.balked == 0. { m.wits.side = 0.; } return Some(to); }
        let side = if m.wits.side == 0. { if m.id % 2 == 0 { 1. } else { -1. } } else { m.wits.side };
        // The way round it has begun on first, for as long as there is one: the other always looks shorter from half way.
        let round = [side, -side].into_iter().flat_map(|s| [0.6, 1.1, 1.6, 2.1].map(|a| (a, s))).find(|(a, s)| ahead(way + a * s) && safe(way + a * s, far));
        m.wits.balked += DT * if round.is_some() { 0.4 } else { 1. };
        if m.wits.balked > PATIENCE { (m.wits.balked, m.wits.driven_until) = (0., self.time + DRIVEN); return Some(to); }
        let (a, s) = round?;
        m.wits.side = s;
        Some((m.x + (way + a * s).cosine() * far.larger(0.3), m.y + (way + a * s).sine() * far.larger(0.3)))
    }

    /// Alight, with water near, there is nothing else on its mind.
    pub(crate) fn quenches(&mut self, m: &mut Mob) -> bool {
        if m.rooted() { return false; }
        if !m.burning() || !m.walks() || m.h > 0.4 || !matches!(m.mode, Mode::Wander | Mode::Seek | Mode::Chase | Mode::Idle | Mode::Flee) { m.wits.water = None; return false; }
        if (self.sim.beat.wrapping_add(m.id * 7)) % 15 == 0 { m.wits.water = self.water_near(m); }
        let Some(to) = m.wits.water else { return false };
        self.go(m, to, BURNS_RUNS * m.legs(), 0.3);
        true
    }
    /// Nothing else has its mind, and the roof over it is cracking: out from under it, to the nearest place where it is not.
    pub(crate) fn steps_out(&mut self, m: &mut Mob) -> bool {
        if m.rooted() { return false; }
        if self.building.falls.is_empty() || !m.walks() || m.blind() || m.h > 0.4 || !m.fightable() || !matches!(m.mode, Mode::Idle | Mode::Wander) || !self.overhung(m.x, m.y) { return false; }
        let (x, y, first) = (m.x, m.y, m.id % 8);
        let to = (1..=8).flat_map(|k| (0..8).map(move |a| (k as f32 * 0.5, (a + first) as f32 * PI / 4.))).map(|(d, a)| (x + a.cosine() * d, y + a.sine() * d))
            .find(|p| !self.dreads(m, p.0, p.1) && nav::clear(&self.floor, m.x, m.y, p.0, p.1, true) && !nav::bumps(&self.floor, p.0, p.1, 0.3, &self.sim.walk));
        let Some(to) = to else { return false };
        self.go(m, to, STEPS_OUT * m.legs(), 0.2);
        true
    }
    /// It cannot breathe where it is, and nothing keeps it there.
    pub(crate) fn airs_out(&mut self, m: &mut Mob) -> bool {
        if !matches!(m.mode, Mode::Idle | Mode::Wander) || !m.walks() || m.h > 0.4 || !m.fightable() || self.kept(m.x, m.y) || !self.gas_dreads(m, m.x, m.y) { return false; }
        let here = (m.x, m.y);
        self.go(m, here, STEPS_OUT * m.legs(), 0.2);
        true
    }
    fn water_near(&self, m: &Mob) -> Option<(f32, f32)> {
        let far = |p: &(f32, f32)| (p.0 - m.x).hypotenuse(p.1 - m.y);
        let (x, y, n) = (m.x as i32, m.y as i32, WATER_SEEN as i32);
        let tiles = (-n..=n).flat_map(|b| (-n..=n).map(move |a| (x + a, y + b))).filter(|t| t.0 > 0 && t.1 > 0 && t.0 < self.floor.w && t.1 < self.floor.h).map(|t| (t.0 as f32 + 0.5, t.1 as f32 + 0.5)).filter(|p| self.watery(p.0, p.1));
        let pools = self.pools.cells.iter().filter(|c| c.deep > 0.2 && crate::wet::douses(c.stuff)).map(|c| self.pools.spot(c.at));
        let mut all: Vec<(f32, f32)> = tiles.chain(pools).filter(|p| far(p) < WATER_SEEN).collect();
        all.sort_by(|a, b| far(a).against(&far(b)));
        // The first it can run straight at.
        all.into_iter().step_by(3).take(24).find(|p| crate::mobs::open_line(&self.floor, (m.x, m.y, m.z), *p, 0.3, &self.sim.walk))
    }

    // ------------------------------------------------------------ errands of its own
    /// Towards a place that is not the player: straight if it can, or round by the doors. Says whether there is a way.
    pub(crate) fn errand(&mut self, m: &mut Mob, to: (f32, f32), speed: f32) -> bool {
        if crate::mobs::open_line(&self.floor, (m.x, m.y, m.z), to, 0.3, &self.sim.walk) { self.go(m, to, speed, 0.3); return true; }
        let key = (self.floor.idx(to.0, to.1), self.sim.rev);
        let s = &mut self.sim;
        if s.errand_key != key { s.errand_key = key; s.to_errand.flood(to.0, to.1, &s.walk, FAR - 1); }
        match self.sim.to_errand.step_from(self.mob_place(m), false).map(|s| s.0) { Some(p) => { self.go(m, p, speed, 0.3); true } None => false }
    }

    /// A noise reaches it. One that cannot see has nothing else to go by.
    pub(crate) fn harks(&self, m: &mut Mob, n: &crate::sim::Noise) {
        if !m.blind() || !crate::ether::parts(m.kind) || matches!(m.mode, Mode::Sleep | Mode::Rise | Mode::Dead) || !n.mine && (n.x - m.x).hypotenuse(n.y - m.y) < 1.5 { return; }
        m.wits.heard = Some((n.x, n.y));
        // It keeps its own time.
        if m.kind == MobKind::Crown { return; }
        // Elsewhere the timer says how long it reels.
        if matches!(m.mode, Mode::Idle | Mode::Chase) { m.timer = m.timer.larger(6.); if m.mode == Mode::Idle { m.set(Mode::Chase); } }
    }
    /// Blind: to where it last heard something, and a blow at whatever is there. If it hears nothing, it searches.
    pub(crate) fn gropes(&mut self, m: &mut Mob, speed: f32) {
        let Some(at) = m.wits.heard else { return self.searches(m, speed * GROPES, 0.3) };
        if (at.0 - m.x).hypotenuse(at.1 - m.y) < m.reaches(m.best()).near * 0.9 {
            let dir = (at.1 - m.y).arctangent2(at.0 - m.x);
            if self.turn_toward(m, dir) { self.gropes_anew(m); self.draws_back(m); }
        } else if !self.errand(m, at, speed) { m.wits.heard = None; }
    }

    /// Its armour is gone. The first time it runs to the others, if there are any; from then on it keeps off, and comes in when
    /// a swing has just gone past or when it has waited long enough.
    pub(crate) fn keeps_off(&mut self, m: &mut Mob, d: f32, dir: f32, speed: f32) -> bool {
        if !m.shorn() { return false; }
        if !m.wits.ran {
            m.wits.ran = true;
            let far = |f: &Folk| (f.x - m.x).hypotenuse(f.y - m.y);
            let friend = self.sim.folk.iter().filter(|f| f.id != m.id && f.kind == m.kind && (2. ..REGROUPS).contains(&far(f)) && (f.x - self.player.x).hypotenuse(f.y - self.player.y) > far(f) * 0.8).min_by(|a, b| far(a).against(&far(b)));
            if let Some(f) = friend { (m.tx, m.ty) = (f.x, f.y); m.set(Mode::Flee); return true; }
            m.wits.dares_at = self.time + DARES;
        }
        let open = self.player.act == Act::Attack && self.time < self.player.ready_at - 0.2 && d < KEEPS_OFF + 0.8;
        if open { m.wits.dares_at = m.wits.dares_at.smaller(self.time); }
        if self.time >= m.wits.dares_at {
            if self.time < m.wits.dares_at + DARES_FOR { return false; }
            m.wits.dares_at = self.time + DARES;
        }
        if d > KEEPS_OFF + 1.2 || !self.sees_player(m, false) { return false; }
        // Round the player, facing them, a little further off than a sword goes.
        let side = if m.id % 2 == 0 { 0.5 } else { -0.5 };
        let a = dir + PI + side;
        let face = m.face;
        let to = (self.player.x + a.cosine() * KEEPS_OFF, self.player.y + a.sine() * KEEPS_OFF);
        self.go(m, to, speed * 0.8, 0.3);
        // It can keep its eyes on the player while sidestepping only as far as its feet support that.
        if m.ground_support() >= 1. { m.face = face; self.turn_toward(m, dir); }
        true
    }
    /// On its way to the others; there, it makes enough noise to wake them.
    pub(crate) fn regroups(&mut self, m: &mut Mob, speed: f32) {
        let to = (m.tx, m.ty);
        let there = (to.0 - m.x).hypotenuse(to.1 - m.y) < 1.2;
        if !there && m.t < REGROUPS_FOR && self.errand(m, to, speed * 1.15) { return; }
        if there { self.noise(m.x, m.y, crate::tuning::noise::HIT, false); self.emit(Ev::Clang, m.x, m.y, 0.3); }
        m.set(Mode::Chase);
        (m.timer, m.wits.dares_at) = (6., self.time);
    }

    // ------------------------------------------------------------ blows
    /// Begins the best blow it has, the way it faces.
    pub(crate) fn draws_back(&mut self, m: &mut Mob) {
        let by = m.best();
        if !m.can_use(by) { return; }
        (m.wits.by, m.wits.landed) = (by, false);
        m.set(Mode::Windup);
        if m.wits.by.reach().dash > 0. { self.emit(Ev::Gather, m.x, m.y, (m.wits.by == Move::Ram) as u8 as f32); }
        self.drawn_back(m);
    }
    /// The striking part needs room for its motion, in the same pose that can be seen and hit.
    pub(crate) fn strike_has_room(&mut self, m: &Mob) -> bool {
        let shut = m.stand_on(&self.floor, 1., &mut self.sim.pose, &mut self.sim.spare);
        let open = |zone: Zone| shut & (1 << zone as u8) == 0;
        match m.wits.by {
            Move::Blow => open(Zone::Held) && open(Zone::ArmR),
            Move::Rake => {
                let claw = anatomy(m.figure()).organs.iter().filter(|o| o.can == Can::Claw).flat_map(|o| o.of.iter().copied());
                claw.chain([Zone::ArmL, Zone::ArmR]).any(|z| open(z) && m.limb(z) >= crate::tuning::footing::PURCHASE)
            }
            Move::Ram | Move::Lunge => open(Zone::Head) && open(Zone::Torso),
        }
    }
    /// The blow comes, or whoever deals it does.
    pub(crate) fn lands(&mut self, m: &mut Mob, who: &'static str) {
        if !m.can_use(m.wits.by) { return; }
        let r = m.reaches(m.wits.by);
        let (d, dir) = self.to_player(m);
        let clear = |w: &World, m: &Mob| clear(&w.floor, m.x, m.y, w.player.x, w.player.y, false);
        if r.dash == 0. {
            if d < r.near + 0.2 && crate::sim::angle_gap(dir, m.face) < 1. && clear(self, m) && self.strike_has_room(m) {
                self.sim.rung = 0.;
                if m.wits.by == Move::Blow && self.deflects(m) { return; }
                if self.struck(who, m.x, m.y, m.strikes()) { self.struck_home(); }
                self.weapon_gives(m);
                self.charge_climbs_to(m);
            }
        } else {
            let (long, force) = if m.wits.by == Move::Lunge { (crate::tuning::footing::LOW_DASH, m.can_drag()) } else { (DASH_S, m.ground_support()) };
            if m.t >= long { return; }
            let step = r.dash * force * DT / long;
            self.mob_slides(m, m.face.cosine() * step, m.face.sine() * step, 0.3, m.wits.by == Move::Lunge);
            let (d, dir) = self.to_player(m);
            if !m.wits.landed && d < DASH_TOUCH && (d < 0.3 || crate::sim::angle_gap(dir, m.face) < 1.2) && clear(self, m) && self.strike_has_room(m) { m.wits.landed = true; if self.struck(who, m.x, m.y, m.strikes()) { self.struck_home(); } }
        }
    }
}
