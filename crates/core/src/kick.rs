//! The kick: a boot comes in as fast as a leg swings, with the weight of whoever stands behind it, and meets one thing.
//!
//! They share that speed out by what they weigh, as two lumps that meet do. So a rat flies, a guard goes over backwards, a golem
//! hardly notices, and what of it does not go into them goes back into the kicker, less what the other leg can brace against. That
//! is all: nothing here asks what kind of thing it is, and the boot itself does no harm. What they strike on the way does.
//!
//! Whoever is sent faster than feet go backwards is off them, and is moved by `flung_step` until the ground has stopped them, a wall
//! has, or somebody who stood there. What they fall down, into or onto is seen to where that is seen to for everybody.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Cut, parts};
use crate::map::*;
use crate::nav::{self, clear};
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::kick::*;
use crate::tuning::{DT, building::WALL_REACH, noise};
use gem_matter::{Figure, Stuff, V};
use crate::blow::{Met, energy};

/// How far through the pose the kick is. Halfway is contact, for both the kicker and anyone watching.
pub fn pose_at(t: f32) -> f32 { pose_with(t, WINDUP) }

pub fn pose_with(t: f32, windup: f32) -> f32 {
    if t < windup { return 0.5 * (t / windup).larger(0.); }
    let after = t - windup;
    if after < THROUGH { 0.5 + after / THROUGH / 6. }
    else { (2. / 3. + (after - THROUGH) / (LASTS - windup - THROUGH) / 3.).smaller(1.) }
}

/// What each goes away with, tiles a second: the one that was met, and the one that kicked. Nothing moves what weighs without end.
pub fn shares(speed: f32, mine: f32, its: f32) -> (f32, f32) {
    if !its.is_finite() { return (0., speed); }
    let all = (mine + its).larger(1.);
    (speed * mine / all, speed * its / all)
}
/// How far that takes a body over plain ground, in tiles.
pub fn carries(speed: f32) -> f32 { speed * speed / (2. * SLOWS) }
/// What it is to be stopped at that speed, by something else than the feet: seconds of stagger, and hearts.
pub fn stopped(speed: f32) -> (f32, f32) { ((speed - FEELS_IT).larger(0.) * STAGGERS, (speed * speed - TAKES_NONE).larger(0.) / A_HEART) }

/// What it weighs for whoever would push it: what holds on to the ground, or is no more moved than that, without end.
pub(crate) fn unmoved(m: &Mob) -> f32 { if m.rooted() || matches!(m.kind, MobKind::Keeper | MobKind::Crown) { f32::INFINITY } else { m.heft() } }

/// What a kick meets first: somebody, by their place in `mobs`; something that stands, by its place in `floor.things`; or whatever lies
/// there, a door, a wall or nothing, each of which is asked in turn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Meets { Mob(usize), Thing(usize), Friend(usize), Rest }

/// How much of a push it takes up standing, tiles a second: as much as lifts its middle over the edge of its own feet. A boulder of a
/// thing hardly shifts, what stands on two thin legs goes, and what is next to no height is over at once.
fn braced(f: gem_matter::Figure) -> f32 {
    use gem_matter::{Act, Figure, GRAIN};
    static ALL: [std::sync::OnceLock<f32>; Figure::ALL.len()] = [const { std::sync::OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, Act::Idle, 0., &mut parts);
        let at: Vec<V> = gem_matter::plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at)).collect();
        let low = at.iter().map(|q| q.2).fold(f32::MAX, Alike::smaller);
        let mid = at.iter().map(|q| q.2 - low).sum::<f32>() / at.len().max(1) as f32;
        let foot = |of: fn(&V) -> f32| { let r = at.iter().filter(|q| q.2 < low + GRAIN * 3.).map(of); r.clone().fold(f32::MIN, Alike::larger) - r.fold(f32::MAX, Alike::smaller) };
        // Across and along: a push comes from anywhere.
        if at.is_empty() { return 0.; }
        let out = (foot(|q| q.0) + foot(|q| q.1)) * 0.25;
        HOLDS_OUT * (2. * crate::shards::G * (mid.hypotenuse(out) - mid)).sqrt()
    })
}

impl World {
    /// How a kick at that speed is shared with somebody who stands there on their feet.
    fn shared(&self, speed: f32, mine: f32, m: &Mob) -> (f32, f32) {
        let its = shares(speed, mine, unmoved(m)).0;
        let its = if m.vz == 0. { (its - braced(m.figure()) * self.grips(m.x, m.y)).larger(0.) } else { its };
        (its, speed - its)
    }
    /// What is behind the boot, in grains of stone: all of the kicker, and a shield held in front.
    fn weight_behind(&self) -> f32 {
        let p = &self.player;
        p.heft(self.delver)
    }
    /// How fast it comes in: a leg, the shoulder after it of whoever holds a shield before them, and whatever way the kicker was going
    /// already.
    fn boot_speed(&self, a: f32) -> f32 { LEG + if self.player.guards() { SHOULDER } else { 0. } + (self.player.vx * a.cosine() + self.player.vy * a.sine()).larger(0.) }
    fn boot_material(&self) -> Stuff {
        let p = &self.player;
        if let Some(b) = crate::wield::Hand::ALL.into_iter().filter(|h| p.guards_with(*h)).filter_map(|h| p.gear.shield_in(h)).next() {
            return b.mostly(Figure::Shield);
        }
        p.limbs.of(crate::limbs::Place::Legs).filter(|l| l.share() > 0.35).map_or(Stuff::Cloth, |l| l.stuff)
    }
    /// How far a kick would take it over plain ground, from where nobody runs.
    pub fn kick_sends(&self, m: &Mob) -> f32 { carries(self.shared(LEG, self.weight_behind(), m).0) }
    /// How high over its feet it meets somebody so far off, going by where the kicker looks.
    fn boot_high(&self, d: f32) -> f32 { (self.player.eyes() + self.sim.pitch.tangent() * d - DROPS).clamp(0.1, HIGHEST) }

    /// What would be met by a kick from here, the way the player looks.
    pub fn kick_meets(&self) -> Meets { self.kick_target().0 }

    fn kick_target(&self) -> (Meets, Option<V>) {
        let far = |x: f32, y: f32| (x - self.player.x).hypotenuse(y - self.player.y);
        let body = self.kick_finds();
        let first = match (body, self.kick_stands()) {
            // Nobody is kicked through what stands before them.
            (Some((i, d, _)), Some(k)) => { let t = &self.floor.things[k]; if t.solid && far(t.x, t.y) - 0.3 < d { Meets::Thing(k) } else { Meets::Mob(i) } }
            (Some((i, _, _)), None) => Meets::Mob(i),
            (None, Some(k)) => Meets::Thing(k),
            _ => Meets::Rest,
        };
        let at = if matches!(first, Meets::Mob(_)) { body.and_then(|(_, _, at)| at) } else { None };
        if self.seats() == 1 { return (first, at); }
        let before = match first {
            Meets::Mob(_) => body.map_or(f32::INFINITY, |(_, d, _)| d),
            Meets::Thing(i) if self.floor.things[i].solid => { let t = &self.floor.things[i]; far(t.x, t.y) - 0.3 }
            _ => f32::INFINITY,
        };
        let p = &self.player;
        let near = crate::tuning::falls::STRIKES;
        self.everybody().filter_map(|(k, q)| {
            if k == self.seated() || !q.stands() || self.floor.courtyard_ward(q.x, q.y) || !(near.0..=near.1).contains(&(q.z - p.z)) { return None; }
            let d = far(q.x, q.y) - crate::tuning::PLAYER_R;
            let off = angle_gap((q.y - p.y).arctangent2(q.x - p.x), p.face);
            (d >= 0. && d < before && d <= REACH && off <= ARC.to_radians() && clear(&self.floor, p.x, p.y, q.x, q.y, false)).then_some((k, d.larger(0.) + off * ASIDE))
        }).min_by(|a, b| a.1.against(&b.1)).map_or((first, at), |(k, _)| (Meets::Friend(k), None))
    }
    /// Whom it meets: one, whoever is nearest to where the kicker looks.
    fn kick_finds(&self) -> Option<(usize, f32, Option<V>)> {
        let p = &self.player;
        let near = crate::tuning::falls::STRIKES;
        let reach = if p.motion.air_kick { crate::tuning::traversal::AIR_KICK_REACH } else { REACH };
        let mut parts = Vec::new();
        let mut spare = [Vec::new(), Vec::new()];
        self.mobs.iter().enumerate().filter(|(_, m)| m.fightable() && m.h <= 1.2 && (near.0..=near.1).contains(&(self.mob_above(m) + if self.floor.tall { m.h } else { 0. }))).filter_map(|(i, m)| {
            let (dx, dy) = (m.x - p.x, m.y - p.y);
            if m.posed_contact() {
                if dx.hypotenuse(dy) > reach + m.contact_radius() { return None; }
                m.stand_on(&self.floor, 1., &mut parts, &mut spare);
                let best = m.contact_slots().filter_map(|s| {
                    let at = parts[s.part as usize].put(s.at) + V(0., 0., m.z);
                    let (dx, dy) = (at.0 - p.x, at.1 - p.y);
                    let d = dx.hypotenuse(dy);
                    let off = angle_gap(dy.arctangent2(dx), p.face);
                    (d <= reach && (d <= 0.3 || off <= ARC.to_radians()) && (at.2 - p.z - self.boot_high(d)).abs() <= SOLE)
                        .then_some((d + off * ASIDE, d, at))
                }).min_by(|a, b| a.0.against(&b.0));
                let (score, d, at) = best?;
                return crate::nav::sees(&self.floor, (p.x, p.y, p.z + self.boot_high(0.)), (at.0, at.1, at.2), false)
                    .then_some((score, i, d, Some(at)));
            }
            let d = dx.hypotenuse(dy) - m.girth();
            let off = angle_gap(dy.arctangent2(dx), p.face);
            (d <= reach && (d <= 0.3 || off <= ARC.to_radians() + m.girth() - 0.35) && clear(&self.floor, p.x, p.y, m.x, m.y, false)).then_some((d.larger(0.) + off * ASIDE, i, d, None))
        }).min_by(|a, b| a.0.against(&b.0)).map(|(_, i, d, at)| (i, d, at))
    }

    /// The boot is where it was going.
    pub(crate) fn kicks(&mut self) {
        if self.under_courtyard_ward() { return; }
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        // A foot of something heavier than flesh is a hammer besides, and lands like one.
        let harm = self.stamp().unwrap_or(0);
        let lit = self.stamp_sears();
        // Where it landed, once that is known.
        let mut landed = Event { kind: Ev::Kick, x, y, ..Default::default() };
        let (mine, boot) = (self.weight_behind(), self.boot_material());
        let mark = |e: &mut Event, at: V, of: Stuff, weight: f32, speed: f32| {
            let struck = if weight.is_finite() { mine * weight / (mine + weight) } else { mine };
            (e.x, e.y, e.h) = (at.0, at.1, at.2);
            e.cells = Met { on: of, by: boot, force: energy(struck, speed) }.pack();
        };
        self.noise(x, y, noise::SWING, true);
        self.sim.fist = harm > 0;
        let mut back = 0.;
        let mut any = false;
        let (meets, posed) = self.kick_target();
        // Two friends can send the same stone on together, or stop it between them.
        if let Meets::Friend(k) = meets {
            let q = self.seat(k);
            let reach = ((q.x - x).hypotenuse(q.y - y) - crate::tuning::PLAYER_R).smaller(REACH.smaller(1.4));
            if let Some((at, of, mass)) = self.shard_kicked(reach) {
                mark(&mut landed, at - V(0., 0., self.floor.ground_at(at.0, at.1)), of, mass, self.boot_speed(face));
                any = true;
            }
        }
        if !any && let Meets::Friend(k) = meets {
            let q = self.seat(k);
            let a = (q.y - y).arctangent2(q.x - x);
            let (speed, weight) = (self.boot_speed(a), q.heft(self.who(k)));
            let (its, own) = shares(speed, mine, weight);
            let of = q.gear.plates.as_ref().map_or(Stuff::Flesh, |(f, b)| b.mostly(*f));
            mark(&mut landed, V(q.x, q.y, self.boot_high((q.x - x).hypotenuse(q.y - y))), of, weight, speed);
            (any, back) = (true, own);
            self.by(k, |w| {
                w.player_sent(a, its);
                w.player.sent_by_friend = true;
            });
        }
        if let Meets::Mob(i) = meets {
            any = true;
            let mut mobs = std::mem::take(&mut self.mobs);
            let m = &mut mobs[i];
            let a = if let Some(at) = posed { (at.1 - y).arctangent2(at.0 - x) } else if gem_matter::bulky(m.figure()) { face } else { (m.y - y).arctangent2(m.x - x) };
            let heavy = unmoved(m);
            let speed = self.boot_speed(a);
            let (its, own) = self.shared(speed, mine, m);
            back = own;
            let (id, at) = (m.id, posed.unwrap_or_else(|| V(m.x, m.y, m.z + m.h + self.boot_high((m.x - x).hypotenuse(m.y - y)))));
            let of = m.shield.as_ref().filter(|_| m.guards() && angle_gap(a + std::f32::consts::PI, m.face) < crate::tuning::shields::FRONT)
                .map_or_else(|| m.body.mostly(m.figure()), |h| h.body.mostly(Figure::Shield));
            let surface = posed.unwrap_or_else(|| V(m.x - a.cosine() * m.girth(), m.y - a.sine() * m.girth(), at.2));
            mark(&mut landed, surface - V(0., 0., m.z), of, heavy, speed);
            self.flies_off(of, crate::flakes::colour(of), CHIPS, (landed.x, landed.y, landed.h), None, 2.2, 1.6);
            self.off(crate::flakes::Flakes { of, rgb: crate::flakes::colour(of), lost: CHIPS, speed: 0.9, up: 0.5, how: crate::flakes::How::Raised }, (landed.x, landed.y, landed.h), None);
            let cut = if harm > 0 { self.punches(a, m.z) } else { Cut::None };
            if self.player.weapon == crate::Weapon::Greatsword { self.player.gear.crossguard(); }
            self.player.arms.counter = self.time + crate::tuning::arms::RECOVER + WINDUP;
            let first = self.events.len();
            self.sends_off(m, harm, a, its, cut);
            if harm == 0 && let Some(hit) = self.events[first..].iter_mut().find(|e| e.kind == Ev::Hit) {
                hit.cells |= Met::HEARD_AS_KICK;
            }
            // What did no harm lights nobody up.
            if harm == 0 { m.hurt_until = self.time; }
            self.cold_touch(m);
            if harm > 0 { self.stamp_wets(m); }
            if !parts(m.kind) { self.rang(m.figure()); }
            if lit { self.kindle(m, 0.9); }
            mobs.append(&mut self.mobs);
            self.mobs = mobs;
            // It bends where the boot is, and not where its middle is.
            self.body_pushed(id, at, V(a.cosine(), a.sine(), 0.) * (heavy.smaller(1e6) * its * BENDS));
        }
        if let Meets::Thing(i) = meets {
            let t = &self.floor.things[i];
            let of = crate::props::stance(t).map_or(Stuff::Wood, |(f, _)| self.prop(i).map_or_else(|| crate::groan::mostly(f), |p| p.body.mostly(f)));
            let a = (t.y - y).arctangent2(t.x - x);
            let d = (t.x - x).hypotenuse(t.y - y);
            mark(&mut landed, V(t.x, t.y, self.boot_high(d)), of, self.thing_weighs(i), self.boot_speed(a));
            (any, back) = (true, self.kick_thing(i, harm, lit));
        }
        if !any {
            let loose = self.kick_dead().or_else(|| self.shard_kicked(REACH.smaller(1.4)));
            if let Some((at, of, mass)) = loose {
                mark(&mut landed, at - V(0., 0., self.floor.ground_at(at.0, at.1)), of, mass, self.boot_speed(face));
                any = true;
            } else { any = self.goods_struck(REACH.smaller(1.4), true); }
        }
        // The cold binds the door to its frame before the weight of the boot comes on it.
        self.cold_hand();
        if !any && let Some((own, at, of)) = self.kick_door() {
            mark(&mut landed, at, of, f32::INFINITY, self.boot_speed(face));
            (any, back) = (true, own);
        }
        if !any && harm > 0 { any = self.hew(harm, REACH.smaller(WALL_REACH), true); }
        // Nothing gives in a wall, so all of it comes back.
        let wall = if any { WALL_REACH } else { nav::ray(&self.floor, x, y, face, WALL_REACH) };
        if !any && wall < AT_A_WALL {
            let (c, s) = (face.cosine(), face.sine());
            let i = self.floor.idx(x + c * (wall + 0.05), y + s * (wall + 0.05));
            back = self.boot_speed(face);
            mark(&mut landed, V(x + c * wall, y + s * wall, self.boot_high(wall)), self.floor.faced(i), f32::INFINITY, back);
            any = true;
        }
        // The leg takes up part of the return before it reaches the kicker's head.
        landed.n = ((back - self.kick_brace()) / LEG).clamp(0., 1.);
        self.events.push(landed);
        if any { self.noise(x, y, noise::HIT, true); }
        // And whatever lies about loose there flies.
        let to = (x + face.cosine() * SCUFFS.0, y + face.sine() * SCUFFS.0);
        if self.floor.tile(to.0, to.1).open() { self.heaps_flung(to.0, to.1, SCUFFS.0, SCUFFS.1, SCUFFS.2, Some(face)); self.snow_flung(to.0, to.1, SCUFFS.0, SCUFFS.1, SCUFFS.2); }
        self.sim.fist = false;
        self.stamp_wears(any, REACH);
        self.thrown_back(face, back);
    }
    /// What stands nearest, a flame or anything else.
    fn kick_stands(&self) -> Option<usize> {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let far = |t: &Thing| (t.x - x).hypotenuse(t.y - y);
        let flame = self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && is_alight(t) && far(t) - 0.3 < REACH.smaller(2.) && angle_gap((t.y - y).arctangent2(t.x - x), face) < ARC.to_radians() && self.level_with_thing(t))
            .min_by(|a, b| far(a.1).against(&far(b.1))).map(|(i, _)| i);
        match (flame, self.stands_ahead(REACH.smaller(1.5), STANDS_WIDE)) { (Some(a), Some(b)) => Some(if far(&self.floor.things[a]) <= far(&self.floor.things[b]) { a } else { b }), (a, b) => a.or(b) }
    }
    /// What stands there goes off, goes over, or stands; and a flame goes over whatever holds it. Says how much of the kick came back.
    fn kick_thing(&mut self, i: usize, harm: i32, lit: bool) -> f32 {
        let (x, y) = (self.player.x, self.player.y);
        let t = &self.floor.things[i];
        let (tx, ty, d, solid) = (t.x, t.y, (t.x - x).hypotenuse(t.y - y), t.solid);
        let a = (ty - y).arctangent2(tx - x);
        if is_alight(t) { self.spill(i, a); return 0.; }
        self.heaves(REACH);
        if lit { self.ignite_by(tx, ty, 0., crate::blame::Spark::You); }
        if harm > 0 && is_breakable(self.floor.things[i].kind) { let cut = self.aimed_at(a, true, self.floor.foot_of(&self.floor.things[i])); self.lets_out(); self.chip(i, harm, a, cut); }
        if self.floor.things[i].gone { return 0.; }
        let (speed, mine, its) = (self.boot_speed(a), self.weight_behind(), self.thing_weighs(i));
        // What both of them have to do with it: as much as if the lighter stood against a wall.
        let much = speed * mine * its / (mine + its);
        match self.push_thing(i, a, much, self.boot_high(d)) {
            crate::shards::Push::Stands => if solid { speed } else { 0. },
            _ => shares(speed, mine, its).1,
        }
    }
    /// A latch bears what the leaf can take. A kick that the door holds comes back.
    fn kick_door(&mut self) -> Option<(f32, V, Stuff)> {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let i = self.meets_door(x, y, face, REACH.smaller(WALL_REACH))?;
        let d = &self.floor.doors[i];
        let (cx, cy) = d.center();
        let at = V(cx, cy, self.boot_high((cx - x).hypotenuse(cy - y)));
        let f = crate::doors::figure(&self.floor, d);
        let of = self.building.leaves.iter().find(|l| l.door == i).map_or_else(|| crate::groan::mostly(f), |l| l.body.mostly(f));
        if self.iced(i) { return Some((self.boot_speed(face), at, Stuff::Ice)); }
        let (speed, bears) = (self.boot_speed(face), self.door_bears(i));
        let much = speed * self.weight_behind() / bears;
        let harm = (much * crate::tuning::bowled::DOOR_SPLITS) as i32;
        if much >= 1. && self.kick_open(i, face, at.2) { return Some((0., at, of)); }
        if harm > 0 {
            let far = nav::ray(&self.floor, x, y, face, REACH);
            let normal = if self.floor.doors[i].across { V(0., 1., 0.) } else { V(1., 0., 0.) };
            self.batter(i, harm, face, Cut::Blade { eye: V(x + face.cosine() * far, y + face.sine() * far, 1.), normal });
        }
        Some((if self.floor.doors[i].broken { 0. } else { speed }, at, of))
    }
    /// Somebody dead who lies there goes a little further.
    fn kick_dead(&mut self) -> Option<(V, Stuff, f32)> {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let far = |o: &crate::lost::Lost| (o.at.0 - x).hypotenuse(o.at.1 - y);
        let near = self.lost.iter().filter(|o| o.limp.is_some() && far(o) < REACH.smaller(1.6) && (far(o) < 0.4 || angle_gap((o.at.1 - y).arctangent2(o.at.0 - x), face) < 0.8)).min_by(|a, b| far(a).against(&far(b)));
        let o = near?;
        let (who, at, mass, of) = (o.owner, o.at, o.limp.as_ref()?.mass(), o.body.mostly(o.figure));
        let (its, _) = shares(self.boot_speed(face), self.weight_behind(), mass);
        self.body_pushed(who, at, V(face.cosine(), face.sine(), 0.25) * (mass * its)).then_some((at, of, mass))
    }
    /// The kicker takes the rest of it, on one leg.
    fn kick_brace(&self) -> f32 { if self.player.vz == 0. { BRACE * self.grips(self.player.x, self.player.y) } else { 0. } }
    fn thrown_back(&mut self, a: f32, own: f32) { self.player_sent(a + std::f32::consts::PI, own - self.kick_brace()); }
    /// The player is sent that way at that speed, and has to find their feet if it is much.
    pub(crate) fn player_sent(&mut self, a: f32, speed: f32) {
        if speed <= 0. { return; }
        let p = &mut self.player;
        (p.vx, p.vy) = (p.vx + a.cosine() * speed, p.vy + a.sine() * speed);
        if speed > REELS_AT { self.sim.reels_until = self.sim.reels_until.larger(self.time + (speed - REELS_AT) * STAGGERS); }
    }
    /// Struck with one foot in the air: there is nothing to stand against it with.
    pub(crate) fn caught_kicking(&mut self, fx: f32, fy: f32) {
        let a = (self.player.y - fy).arctangent2(self.player.x - fx);
        (self.player.vx, self.player.vy) = (a.cosine() * CAUGHT, a.sine() * CAUGHT);
        self.sim.reels_until = self.sim.reels_until.larger(self.time + CAUGHT_FOR);
    }

    /// Somebody is sent that way at that speed. What feet can catch they step back; anything faster takes them off their feet.
    pub(crate) fn sends_off(&mut self, m: &mut Mob, harm: i32, a: f32, speed: f32, cut: Cut) {
        if self.floor.courtyard_ward(m.x, m.y) { return; }
        let slips = m.slips;
        self.wound(m, harm, a, carries(speed).larger(0.05), cut);
        if m.mode == Mode::Dead || speed <= crate::tuning::tumble::BACKS { return; }
        // Someone off their feet cannot finish the blow they were winding up.
        if m.grounded() && !m.rooted() {
            let feet = ((speed - crate::tuning::tumble::BACKS) * FINDS_FEET).clamp(FINDS_FEET_MIN, FINDS_FEET_MAX);
            if m.mode == Mode::Stagger { m.timer = m.timer.larger(feet); }
            else {
                m.reel(feet);
                self.gives_way(m, a, carries(speed), true, cut);
            }
        }
        m.slips = slips;
        m.flung = (m.flung.0 + a.cosine() * speed, m.flung.1 + a.sine() * speed);
    }
    /// It has been stopped short, from the side `a` points to.
    fn stopped_by(&mut self, m: &mut Mob, a: f32, speed: f32) {
        let (stagger, hearts) = stopped(speed);
        if stagger <= 0. { return; }
        self.emit(Ev::Land, m.x, m.y, speed);
        self.noise(m.x, m.y, noise::HIT, false);
        let (harm, left) = (crate::falls::harm_done(hearts), m.timer);
        let (c, s) = (a.cosine(), a.sine());
        if harm > 0 { self.wound(m, harm, a, 0., Cut::Ball { eye: V(m.x + c * 0.6, m.y + s * 0.6, 1.), dir: V(-c, -s, 0.) }); }
        if m.mode == Mode::Stagger { m.timer = m.timer.larger(left) + stagger; }
    }
    /// One step of all who have been sent flying.
    pub(crate) fn flung_step(&mut self, mobs: &mut [Mob]) {
        use crate::current_motion::FlightStop;
        for i in 0..mobs.len() {
            let (vx, vy) = mobs[i].flung;
            if (vx, vy) == (0., 0.) { continue; }
            let m = &mut mobs[i];
            if m.mode == Mode::Dead || m.gone || m.rooted() { m.flung = (0., 0.); continue; }
            let was = (m.x, m.y);
            let v = V(vx, vy, 0.);
            let (pose, stop) = self.flung_path(mobs, i, v * DT, 0.3);
            mobs[i] = pose;
            match stop {
                FlightStop::Free => {}
                FlightStop::Room => {
                    let m = &mut mobs[i];
                    let stopped = v - V((m.x - was.0) / DT, (m.y - was.1) / DT, 0.);
                    let n = stopped.norm();
                    let lost = v.dot(n).larger(0.);
                    let after = v - n * lost;
                    m.flung = (after.0, after.1);
                    let a = n.1.arctangent2(n.0);
                    self.bumps(m, a, lost);
                    self.stopped_by(m, a, lost);
                }
                FlightStop::Peer { at, faces } => self.hits_flung_peer(mobs, i, at, faces, v),
                FlightStop::Fit => mobs[i].flung = ((mobs[i].x - was.0) / DT, (mobs[i].y - was.1) / DT),
            }
            let m = &mut mobs[i];
            // Nothing slows it in the air.
            if m.mode != Mode::Dead && m.vz == 0. {
                let fast = vx.hypotenuse(vy);
                let k = 1. - SLOWS * self.grips(m.x, m.y) * DT / fast;
                m.flung = if fast * k < STOPS { (0., 0.) } else { (m.flung.0 * k, m.flung.1 * k) };
            }
        }
    }
    /// What it was that stopped it has the push of it.
    fn bumps(&mut self, m: &Mob, a: f32, lost: f32) {
        if lost < FEELS_IT { return; }
        let to = (m.x + a.cosine() * 0.6, m.y + a.sine() * 0.6);
        let near = |t: &Thing| (t.x - to.0).hypotenuse(t.y - to.1);
        let Some(i) = self.floor.things.iter().filter(|t| !t.gone && t.solid && near(t) < 0.7).min_by(|p, q| near(p).against(&near(q))).map(|t| t.id) else { return };
        if is_alight(&self.floor.things[i]) { return self.spill(i, a); }
        if crate::props::stance(&self.floor.things[i]).is_none() { return; }
        let (mine, its) = (m.heft(), self.thing_weighs(i));
        self.push_thing(i, a, lost * mine * its / (mine + its), HIGHEST);
    }
    /// Whoever meets it takes over what is theirs of its speed, and each feels what changed for them.
    fn hits_flung_peer(&mut self, mobs: &mut [Mob], i: usize, j: usize, [left, right]: [V; 2], v: V) {
        let (source, target) = (&mobs[i], &mobs[j]);
        let relative = v - V(target.flung.0, target.flung.1, 0.);
        // A slide along one face is available only if it does not enter the other.
        let mut stopped = relative;
        for (face, other) in [(left, right), (right, left)] {
            let normal = V(face.0, face.1, 0.).norm();
            let blocked = normal * relative.dot(normal).larger(0.);
            if (relative - blocked).dot(other) <= crate::tuning::crowd::SEAM && blocked.len() < stopped.len() {
                stopped = blocked;
            }
        }
        let closing = stopped.len();
        if closing < STOPS {
            let after = v - stopped;
            mobs[i].flung = (after.0, after.1);
            return;
        }
        // A grazing contact can take shear as well. Its grip is limited by the inward load.
        let along = relative - stopped;
        let blocked = stopped + along.norm() * along.len().smaller(closing * BODY_GRIP);
        let n = blocked.norm();
        let (its, own) = shares(blocked.len(), source.heft(), unmoved(target));
        let a = n.1.arctangent2(n.0);
        self.sends_off(&mut mobs[j], 0, a, its, Cut::None);
        self.stopped_by(&mut mobs[j], a + std::f32::consts::PI, its);
        let after = v - n * own;
        mobs[i].flung = (after.0, after.1);
        self.stopped_by(&mut mobs[i], a, own);
    }
}
