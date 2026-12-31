//! A kick shares the boot's closing impulse by mass. Each body can spend part of its share against its own support.
//! A hard boot can damage the surface it reaches. The speed left over can carry a body into another contact.

use crate::wall_pose::{BodyContact, Surface};
use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Cut, parts};
use crate::map::*;
use crate::nav::{self, clear};
use crate::sim::angle_gap;
use crate::state::*;
use crate::tumble::ReelAt;
use crate::tuning::kick::*;
use crate::tuning::{building::WALL_REACH, noise};
use gem_matter::{Figure, Stuff, V};
use crate::blow::{Met, energy};

#[path = "kick_pose.rs"]
mod kick_pose;
#[path = "kick_footing.rs"]
mod kick_footing;
use kick_pose::KickContact;

#[cfg(test)]
#[path = "kick_speed_tests.rs"]
mod speed_tests;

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

impl World {
    /// Each body can spend its own share against the surface that supports it.
    pub(crate) fn shared(&self, speed: f32, mine: f32, m: &Mob, angle: f32) -> (f32, f32, f32) {
        let (s, c) = angle.sine_cosine();
        let (its, own) = shares(speed, mine, unmoved(m));
        let footing = self.kick_footing(m, V(c, s, 0.));
        ((its - footing.brace).larger(0.), own, footing.hold)
    }
    /// What is behind the boot, in grains of stone: all of the kicker, and a shield held in front.
    pub(crate) fn weight_behind(&self) -> f32 { self.player_heft() }
    /// The boot closes on a surface at the speed of the swing plus their relative movement along its bearing.
    fn boot_closing(&self, a: f32, (vx, vy): (f32, f32)) -> f32 {
        let (s, c) = a.sine_cosine();
        let swing = LEG + if self.player.guards() { SHOULDER } else { 0. };
        (swing + (self.player.vx - vx) * c + (self.player.vy - vy) * s).larger(0.)
    }
    fn boot_speed(&self, a: f32) -> f32 { self.boot_closing(a, (0., 0.)) }
    fn stamp_harm(harm: i32, speed: f32) -> i32 {
        let share = (speed / LEG).smaller(1.);
        (harm as f32 * share * share).round() as i32
    }
    fn boot_material(&self) -> Stuff {
        let p = &self.player;
        if let Some(b) = crate::wield::Hand::ALL.into_iter().filter(|h| p.guards_with(*h)).filter_map(|h| p.gear.shield_in(h)).next() {
            return b.mostly(Figure::Shield);
        }
        p.limbs.of(crate::limbs::Place::Legs).filter(|l| l.share() > 0.35).map_or(Stuff::Cloth, |l| l.stuff)
    }
    /// How far a kick would take it over plain ground, from where nobody runs.
    pub fn kick_sends(&self, m: &Mob) -> f32 {
        let angle = (m.y - self.player.y).arctangent2(m.x - self.player.x);
        carries(self.shared(LEG, self.weight_behind(), m, angle).0)
    }
    /// How high over its feet it meets somebody so far off, going by where the kicker looks.
    fn boot_high(&self, d: f32) -> f32 { (self.player.eyes() + self.sim.pitch.tangent() * d - DROPS).clamp(LOWEST, HIGHEST) }

    /// What would be met by a kick from here, the way the player looks.
    pub fn kick_meets(&self) -> Meets { self.kick_target().0 }

    fn kick_target(&self) -> (Meets, Option<KickContact>) {
        let reach = if self.player.motion.air_kick { crate::tuning::traversal::AIR_KICK_REACH } else { REACH };
        self.blunt_meets(reach, REACH, ARC.to_radians(), self.kick_stands(), true)
    }
    pub(crate) fn hand_meets(&self, reach: f32, arc: f32) -> Meets {
        self.blunt_meets(reach, reach, arc, self.stands_ahead(reach, arc), false).0
    }
    /// `boot`: whether it goes as low as a boot, which is fitted to the limb or the shield it reaches.
    fn blunt_meets(&self, reach: f32, friend_reach: f32, arc: f32, thing: Option<usize>, boot: bool) -> (Meets, Option<KickContact>) {
        let far = |x: f32, y: f32| (x - self.player.x).hypotenuse(y - self.player.y);
        let body = self.blunt_finds(reach, arc, boot);
        let first = match (body, thing) {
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
            (d >= 0. && d < before && d <= friend_reach && off <= arc && clear(&self.floor, p.x, p.y, q.x, q.y, false)).then_some((k, d.larger(0.) + off * ASIDE))
        }).min_by(|a, b| a.1.against(&b.1)).map_or((first, at), |(k, _)| (Meets::Friend(k), None))
    }
    /// Whom it meets: one, whoever is nearest to where the kicker looks.
    fn blunt_finds(&self, reach: f32, arc: f32, boot: bool) -> Option<(usize, f32, Option<KickContact>)> {
        let p = &self.player;
        let near = crate::tuning::falls::STRIKES;
        self.mobs.iter().enumerate().filter(|(_, m)| m.fightable() && m.h <= 1.2 && (near.0..=near.1).contains(&(self.mob_above(m) + if self.floor.tall { m.h } else { 0. }))).filter_map(|(i, m)| {
            let (dx, dy) = (m.x - p.x, m.y - p.y);
            if boot && (m.shield.is_some() || m.limp.is_some() || m.posed_contact()) {
                return self.kick_fitted(m, reach).map(|(score, d, met)| (score, i, d, Some(met)));
            }
            let d = dx.hypotenuse(dy) - m.girth();
            let off = angle_gap(dy.arctangent2(dx), p.face);
            (d <= reach && (d <= 0.3 || off <= arc + m.girth() - 0.35) && clear(&self.floor, p.x, p.y, m.x, m.y, false)).then_some((d.larger(0.) + off * ASIDE, i, d, None))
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
            let met = Met { on: of, by: boot, force: energy(struck, speed) };
            e.cells = met.pack();
            met
        };
        self.noise(x, y, noise::SWING, true);
        self.sim.fist = harm > 0;
        let brace = self.kick_brace();
        let (mut back, mut recoil) = (0., face);
        let mut any = false;
        let (meets, contact) = self.kick_target();
        let ahead = self.boot_speed(face);
        // A surface still occupies the path when it is moving too fast for the boot to catch.
        let open = matches!(meets, Meets::Rest) && ahead > 0.;
        // Two friends can send the same stone on together, or stop it between them.
        if ahead > 0. && let Meets::Friend(k) = meets {
            let q = self.seat(k);
            let reach = ((q.x - x).hypotenuse(q.y - y) - crate::tuning::PLAYER_R).smaller(REACH.smaller(1.4));
            if let Some((at, of, mass)) = self.shard_kicked(reach) {
                mark(&mut landed, at - V(0., 0., self.floor.ground_at(at.0, at.1)), of, mass, ahead);
                any = true;
            }
        }
        if !any && let Meets::Friend(k) = meets
            && let q = self.seat(k)
            && let a = (q.y - y).arctangent2(q.x - x)
            && let speed = self.boot_closing(a, (q.vx, q.vy))
            && speed > 0.
        {
            let weight = self.delver_heft(k);
            let (its, own) = shares(speed, mine, weight);
            let of = q.gear.plates.as_ref().map_or(Stuff::Flesh, |(f, b)| b.mostly(*f));
            mark(&mut landed, V(q.x, q.y, self.boot_high((q.x - x).hypotenuse(q.y - y))), of, weight, speed);
            (any, back, recoil) = (true, own, a);
            self.by(k, |w| {
                w.player_sent(a, its);
                w.player.sent_by_friend = true;
            });
        }
        if let Meets::Mob(i) = meets
            && let m = &self.mobs[i]
            && let a = contact.map_or_else(|| if gem_matter::bulky(m.figure()) { face } else { (m.y - y).arctangent2(m.x - x) }, |h| h.angle)
            && let speed = self.boot_closing(a, contact.map_or_else(|| m.impact_velocity(), |h| h.velocity))
            && speed > 0.
        {
            any = true;
            let mut mobs = std::mem::take(&mut self.mobs);
            let m = &mut mobs[i];
            let heavy = unmoved(m);
            let figure = m.figure();
            let new_body = self.sim.next_id;
            let harm = Self::stamp_harm(harm, speed);
            self.sim.fist = harm > 0;
            let (its, own, holds) = self.shared(speed, mine, m, a);
            (back, recoil) = (own, a);
            let z = m.pose_root(&self.floor, 1.).2;
            let shield = contact.and_then(|h| h.shield);
            let (id, at) = (m.id, contact.map_or_else(|| V(m.x, m.y, m.z + m.h + self.boot_high((m.x - x).hypotenuse(m.y - y))), |h| h.at));
            let (surface, of) = contact.map_or_else(|| (V(m.x - a.cosine() * m.girth(), m.y - a.sine() * m.girth(), at.2), m.body.mostly(m.figure())), |h| (h.at, h.stuff));
            let met = mark(&mut landed, surface - V(0., 0., if contact.is_some() { z } else { m.z }), of, heavy, speed);
            self.flies_off(of, crate::flakes::colour(of), CHIPS, (landed.x, landed.y, landed.h), None, 2.2, 1.6);
            self.off(crate::flakes::Flakes { of, rgb: crate::flakes::colour(of), lost: CHIPS, speed: 0.9, up: 0.5, how: crate::flakes::How::Raised }, (landed.x, landed.y, landed.h), None);
            let cut = if harm > 0 { contact.map_or_else(|| self.punches(a, m.z), |h| h.cut(z)) } else { Cut::None };
            if self.player.weapon == crate::Weapon::Greatsword { self.player.gear.crossguard(); }
            self.player.arms.counter = self.time + crate::tuning::arms::RECOVER + WINDUP;
            if let Some(h) = contact && let Some((grain, _)) = shield && !self.floor.courtyard_ward(m.x, m.y) {
                self.shield_kicked(m, grain, harm, cut, surface - V(0., 0., z), h.way, lit);
            }
            let (body_harm, body_cut) = if shield.is_some() { (0, Cut::None) } else { (harm, cut) };
            let push_at = shield.map_or(at, |(_, grip)| grip);
            let fitted = contact.is_some();
            let (first, slips) = (self.events.len(), m.slips);
            self.wound_boot(m, body_harm, a, carries(its).larger(0.05), body_cut, (met, fitted));
            self.flung_after_wound(m, a, its, body_cut, slips, fitted, holds);
            if let Some(hit) = self.events[first..].iter_mut().find(|e| e.kind == Ev::Hit) {
                if shield.is_some() { hit.hit_shield(); }
                hit.cells |= Met::HEARD_AS_KICK;
            }
            if body_harm == 0 { m.hurt_until = self.time; }
            self.feels(crate::felt::Felt::thrown(id, push_at, V(a.cosine(), a.sine(), 0.), (crate::tuning::felt::BOOT, crate::tuning::felt::EDGE, crate::tuning::felt::DRAGS), of, met.by));
            if shield.is_none() {
                self.cold_touch(m);
                if harm > 0 { self.stamp_wets(m); }
                if lit { self.kindle(m, 0.9); }
            }
            if !parts(m.kind) { self.rang(m.figure()); }
            let way = V(a.cosine(), a.sine(), 0.);
            if let Some(hit) = contact && heavy.is_finite() && !self.floor.courtyard_ward(m.x, m.y) {
                // The same attached bone that supplied the contact takes the impulse once. Footing can still absorb the root motion.
                let push = way * (heavy * shares(speed, mine, heavy).0 * BENDS);
                let local = push_at - V(0., 0., z);
                if m.mode != Mode::Dead {
                    if m.figure() == figure && let Some(l) = &mut m.limp { l.struck_on(hit.bone, local, push); }
                } else if let Some(o) = self.lost.iter_mut().find(|o| o.id >= new_body && o.owner == id && o.figure == figure && o.limp.is_some()) {
                    let shift = self.floor.ground_at(m.x, m.y) - self.floor.ground_at(o.at.0, o.at.1);
                    if let Some(l) = &mut o.limp { l.struck_on(hit.bone, local + V(0., 0., shift), push); }
                }
            }
            mobs.append(&mut self.mobs);
            self.mobs = mobs;
            if !fitted { self.body_pushed(id, push_at, way * (heavy.smaller(1e6) * its * BENDS)); }
        }
        if let Meets::Thing(i) = meets
            && let t = &self.floor.things[i]
            && let a = (t.y - y).arctangent2(t.x - x)
            && let speed = self.boot_speed(a)
            && speed > 0.
        {
            let of = crate::props::stance(t).map_or(Stuff::Wood, |(f, _)| self.prop(i).map_or_else(|| crate::groan::mostly(f), |p| p.body.mostly(f)));
            let d = (t.x - x).hypotenuse(t.y - y);
            mark(&mut landed, V(t.x, t.y, self.boot_high(d)), of, self.thing_weighs(i), speed);
            (any, back, recoil) = (true, self.kick_thing(i, Self::stamp_harm(harm, speed), lit, speed), a);
        }
        if !any && open {
            let loose = self.kick_dead().or_else(|| self.shard_kicked(REACH.smaller(1.4)));
            if let Some((at, of, mass)) = loose {
                mark(&mut landed, at - V(0., 0., self.floor.ground_at(at.0, at.1)), of, mass, ahead);
                any = true;
            } else { any = self.goods_struck(REACH.smaller(1.4), true); }
        }
        // The cold binds the door to its frame before the weight of the boot comes on it.
        self.cold_hand();
        if !any && open && let Some((own, at, of)) = self.kick_door() {
            mark(&mut landed, at, of, f32::INFINITY, ahead);
            (any, back) = (true, own);
        }
        let wall_harm = Self::stamp_harm(harm, ahead);
        if !any && open && wall_harm > 0 { any = self.hew(wall_harm, REACH.smaller(WALL_REACH), true); }
        // Nothing gives in a wall, so all of it comes back.
        let wall = if any || !open { WALL_REACH } else { nav::ray(&self.floor, x, y, face, WALL_REACH) };
        if !any && open && wall < AT_A_WALL {
            let (c, s) = (face.cosine(), face.sine());
            let i = self.floor.idx(x + c * (wall + 0.05), y + s * (wall + 0.05));
            back = ahead;
            mark(&mut landed, V(x + c * wall, y + s * wall, self.boot_high(wall)), self.floor.faced(i), f32::INFINITY, back);
            any = true;
        }
        // The leg takes up part of the return before it reaches the kicker's head.
        landed.n = ((back - brace) / LEG).clamp(0., 1.);
        landed.impact_by(self.seated());
        self.events.push(landed);
        if any { self.noise(x, y, noise::HIT, true); }
        // And whatever lies about loose there flies.
        let to = (x + face.cosine() * SCUFFS.0, y + face.sine() * SCUFFS.0);
        if self.floor.tile(to.0, to.1).open() { self.heaps_flung(to.0, to.1, SCUFFS.0, SCUFFS.1, SCUFFS.2, Some(face)); self.snow_flung(to.0, to.1, SCUFFS.0, SCUFFS.1, SCUFFS.2); }
        self.sim.fist = false;
        self.stamp_wears(any, REACH);
        self.player_sent(recoil + std::f32::consts::PI, back - brace);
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
    fn kick_thing(&mut self, i: usize, harm: i32, lit: bool, speed: f32) -> f32 {
        let (x, y) = (self.player.x, self.player.y);
        let t = &self.floor.things[i];
        let (tx, ty, d, solid) = (t.x, t.y, (t.x - x).hypotenuse(t.y - y), t.solid);
        let a = (ty - y).arctangent2(tx - x);
        if t.kind == ThingKind::Lode { crate::adrift::shoved(self, i, a); return self.boot_speed(a); }
        if is_alight(t) { self.spill(i, a); return 0.; }
        self.heaves(REACH);
        if lit { self.ignite_by(tx, ty, 0., crate::blame::Spark::You); }
        if harm > 0 && is_breakable(self.floor.things[i].kind) { let cut = self.aimed_at(a, true, self.floor.foot_of(&self.floor.things[i])); self.lets_out(); self.chip(i, harm, a, cut); }
        if self.floor.things[i].gone { return 0.; }
        let (mine, its) = (self.weight_behind(), self.thing_weighs(i));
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
    fn kick_brace(&self) -> f32 { if self.player_has_footing() { BRACE * self.grips(self.player.x, self.player.y) } else { 0. } }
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
    pub(crate) fn sends_off(&mut self, m: &mut Mob, harm: i32, a: f32, speed: f32, cut: Cut, kicked: bool) {
        if self.floor.courtyard_ward(m.x, m.y) { return; }
        let holds = if self.mob_rests_on_room(m) && m.grounded() && m.mode != Mode::Down {
            m.ground_support() * self.grips(m.x, m.y)
        } else { 0. };
        let slips = m.slips;
        let push = carries(speed).larger(0.05);
        if kicked { self.wound_from_player(m, harm, a, push, cut); }
        else { self.wound(m, harm, a, push, cut); }
        self.flung_after_wound(m, a, speed, cut, slips, false, holds);
    }

    /// What a push does to somebody who has just been struck by it. `slips`: how far they had still to step back before that, so that they
    /// go off once and not twice. `holds`: how much hold they had.
    pub(crate) fn flung_after_wound(&mut self, m: &mut Mob, a: f32, speed: f32, cut: Cut, slips: (f32, f32), fitted: bool, holds: f32) {
        if self.floor.courtyard_ward(m.x, m.y) { return; }
        let catch = crate::tuning::tumble::BACKS * holds;
        if m.mode == Mode::Dead || speed <= 0. || speed <= catch && m.flung == (0., 0.) { return; }
        // Someone off their feet cannot finish the blow they were winding up.
        if speed > catch && m.grounded() && !m.rooted() {
            let feet = ((speed - catch) * FINDS_FEET).clamp(FINDS_FEET_MIN, FINDS_FEET_MAX);
            if m.mode == Mode::Stagger { m.timer = m.timer.larger(feet); }
            else {
                m.reel(feet);
                self.reels_from(m, a, carries(speed), true, if fitted { ReelAt::FittedKick } else { ReelAt::Cut(cut) });
            }
        }
        if crate::adrift::leans(&self.drift, &self.floor, m.x, m.y).is_some() { return; }
        m.slips = slips;
        m.flung = (m.flung.0 + a.cosine() * speed, m.flung.1 + a.sine() * speed);
    }
    /// It has been stopped short, from the side `a` points to.
    fn stopped_by(&mut self, m: &mut Mob, a: f32, speed: f32, contact: Option<V>) {
        let (stagger, hearts) = stopped(speed);
        if stagger <= 0. { return; }
        let (x, y) = contact.map_or((m.x, m.y), |at| (at.0, at.1));
        self.emit(Ev::Land, x, y, speed);
        self.noise(x, y, noise::HIT, false);
        let (harm, left) = (crate::falls::harm_done(hearts), m.timer);
        let (c, s) = (a.cosine(), a.sine());
        if harm > 0 {
            let z = if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) };
            let eye = contact.map_or_else(|| V(m.x + c * 0.6, m.y + s * 0.6, 1.), |at| at - V(0., 0., z));
            self.wound(m, harm, a, 0., Cut::Ball { eye, dir: V(-c, -s, 0.) });
        }
        if m.mode == Mode::Stagger { m.timer = m.timer.larger(left) + stagger; }
    }
    pub(crate) fn flung_wall(&mut self, m: &mut Mob, n: V, met: Option<BodyContact>) {
        let v = V(m.flung.0, m.flung.1, 0.);
        let lost = v.dot(n).larger(0.);
        let after = v - n * lost;
        m.flung = (after.0, after.1);
        let a = n.1.arctangent2(n.0);
        self.bumps(m, a, lost, met);
        self.stopped_by(m, a, lost, met.map(|h| h.at));
    }
    /// Furniture gets an impulse at the height where an attached part touched it.
    fn bumps(&mut self, m: &Mob, a: f32, lost: f32, met: Option<BodyContact>) {
        if lost < FEELS_IT { return; }
        let Some(BodyContact { at, surface: Surface::Thing(i), .. }) = met else { return; };
        let high = (at.2 - self.floor.foot_of(&self.floor.things[i])).larger(0.);
        if is_alight(&self.floor.things[i]) { return self.spill(i, a); }
        if crate::props::stance(&self.floor.things[i]).is_none() { return; }
        let (mine, its) = (m.heft(), self.thing_weighs(i));
        self.push_thing(i, a, lost * mine * its / (mine + its), high);
    }
    /// Whoever meets it takes over what is theirs of its speed, and each feels what changed for them.
    pub(crate) fn hits_flung_peer(&mut self, mobs: &mut [Mob], i: usize, j: usize, [left, right]: [V; 2], v: V) {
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
            let after = if target.flung == (0., 0.) { v - stopped } else {
                let (its, own) = shares(closing, source.heft(), unmoved(target));
                let n = stopped.norm();
                let received = V(target.flung.0, target.flung.1, 0.) + n * its;
                mobs[j].flung = (received.0, received.1);
                v - n * own
            };
            mobs[i].flung = (after.0, after.1);
            return;
        }
        // A grazing contact can take shear as well. Its grip is limited by the inward load.
        let along = relative - stopped;
        let blocked = stopped + along.norm() * along.len().smaller(closing * BODY_GRIP);
        let n = blocked.norm();
        let (its, own) = shares(blocked.len(), source.heft(), unmoved(target));
        let a = n.1.arctangent2(n.0);
        let target_speed = mobs[j].flung;
        self.sends_off(&mut mobs[j], 0, a, its, Cut::None, false);
        self.stopped_by(&mut mobs[j], a + std::f32::consts::PI, its, None);
        // Someone who catches the shove on planted feet does not fly for the rest of this interval.
        let after = v - n * if mobs[j].flung == target_speed { blocked.len() } else { own };
        mobs[i].flung = (after.0, after.1);
        self.stopped_by(&mut mobs[i], a, own, None);
    }
}
