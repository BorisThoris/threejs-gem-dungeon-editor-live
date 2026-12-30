//! What lives down there, how it hears, and how it hunts.
//!
//! The creatures are lifted out of the world while they act (`mem::take`), so each can read and change everything else
//! without cloning. Anything born in the meantime lands in the empty list and is joined up afterwards.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::*;
use crate::ether::Cut;
use gem_matter::{Can, V, Zone, has};
use crate::map::*;
use crate::nav::{self, FAR, clear};
use crate::sim::angle_gap;
use crate::state::*;
use crate::tumble::ReelAt;
use crate::tuning::ether::{DEAD_LEAVE, HUSK_GIVES_UP};
use crate::tuning::*;
use crate::tuning::footing::*;
use std::f32::consts::PI;

#[path = "flight.rs"] mod flight;

#[derive(Clone, Copy)]
enum WoundContact { Ordinary, Peer(crate::blow::Met), Boot { met: crate::blow::Met, fitted: bool } }

/// Whether a body of radius `r` can walk the straight line.
pub(crate) fn open_line(f: &Floor, a: nav::Point, b: (f32, f32), r: f32, blocked: &[bool]) -> bool { line_ends(f, a, b, r, blocked).is_some() }
/// How high whoever walks that line from `a` is at its end.
pub(crate) fn line_ends(f: &Floor, a: nav::Point, b: (f32, f32), r: f32, blocked: &[bool]) -> Option<f32> {
    if crate::doors::leaf_between(f, (a.0, a.1), b, r) { return None; }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if f.tall {
        let n = (dx.hypotenuse(dy) / 0.15).ceil().larger(1.);
        let mut z = a.2;
        return (1..=n as i32).all(|k| { let u = k as f32 / n; let (x, y) = (a.0 + dx * u, a.1 + dy * u); let g = f.bears(x, y, z); let even = (g - z).abs() <= crate::heights::CLIMB + 1e-3; z = g; even && !nav::bumps_at(f, (x, y, z), r, crate::heights::HEAD, blocked) }).then_some(z);
    }
    let n = (dx.hypotenuse(dy) / 0.35).ceil().larger(1.);
    (1..=n as i32).all(|k| { let u = k as f32 / n; !nav::bumps(f, a.0 + dx * u, a.1 + dy * u, r, blocked) }).then_some(a.2)
}

#[derive(Clone, Copy, PartialEq)]
enum Way { ToPlayer, FromPlayer, ToNest, ToTarget }

impl Mob {
    /// The velocity carried into contact before a new motor step has been chosen.
    pub(crate) fn impact_velocity(&self) -> (f32, f32) {
        if self.rooted() { return (0., 0.); }
        (self.drive.0 + self.flung.0, self.drive.1 + self.flung.1)
    }

    /// Keep the part of the motor's advance that survived an obstruction.
    pub(crate) fn limit_drive(&mut self, vx: f32, vy: f32) {
        let (x, y) = self.drive;
        let speed_sq = x * x + y * y;
        if speed_sq == 0. { return; }
        let kept = ((vx * x + vy * y) / speed_sq).clamp(0., 1.);
        self.drive = (x * kept, y * kept);
    }

    /// How much weight its footholds bear, from the anatomy and whatever has knocked it off balance.
    pub fn ground_support(&self) -> f32 {
        let f = self.figure();
        let feet = if has(f, Can::Walk) { self.can(Can::Walk) } else if has(f, Can::Fly) { self.flies() as u8 as f32 } else { return 1. };
        feet * self.limp.as_ref().map_or(1., |l| l.holds)
    }

    /// The contact it can still pull against. A grounded flyer scrabbles with its feet as well as a remaining wing.
    pub fn can_drag(&self) -> f32 {
        let f = self.figure();
        let pair = |a, b| (self.limb(a) + self.limb(b)) * 0.5;
        let pull = pair(Zone::ArmL, Zone::ArmR);
        if has(f, Can::Fly) { pull.larger(pair(Zone::LegL, Zone::LegR)) }
        else if has(f, Can::Walk) { pull.larger(self.can(Can::Walk)) }
        else { 1. }
    }

    /// A limb can still bear weight without its owner having recovered enough to use it on purpose.
    pub(crate) fn has_control(&self) -> bool {
        !self.falling() && self.stuck <= 0. && self.limp.as_ref().is_none_or(|l| {
            let f = self.figure();
            !has(f, Can::Walk) && !has(f, Can::Fly) || l.dazed <= 0. && l.firm >= CONTROL
        })
    }
}

impl World {
    pub(crate) fn mobs_step(&mut self) {
        let mut mobs = std::mem::take(&mut self.mobs);
        self.muster(&mobs);
        self.each(|w| w.scent_step());
        let mut crowd_before = self.crowd_before(&mobs);
        let mut blows = std::mem::take(&mut self.sim.blows);
        blows.clear();
        let unborne = self.mobs_unborne(&mobs);
        for (i, m) in mobs.iter_mut().enumerate() {
            if m.gone && self.icehouse_held(m.id) { continue; }
            self.turns_to_quarry(m);
            self.living_injuries(m);
            if m.mode == Mode::Dead { self.folk_returns(m); }
            let at = (m.x, m.y);
            let before = (m.px, m.py);
            let falling = m.falling() || unborne.get(i).copied().unwrap_or(false);
            if m.mode != Mode::Dead && (falling || self.being_held(m)) || m.stuck > 0. {
                if falling && matches!(m.mode, Mode::Windup | Mode::Attack) && m.walks() { m.reel(INTERRUPTED); }
                (m.px, m.py, m.moving, m.drive) = (m.x, m.y, false, (0., 0.));
                continue;
            }
            let (did, mode) = (m.act(), m.mode);
            self.before_foe_blow(m, &mut blows);
            m.t += DT;
            m.since += DT;
            m.wits.wore = m.wits.wore.larger(m.armour());
            let free = m.mode == Mode::Dead || m.has_control();
            if !free && matches!(m.mode, Mode::Windup | Mode::Attack) { m.reel(INTERRUPTED); }
            if m.laid_low() || free && (self.quenches(m) || self.steps_out(m) || self.airs_out(m)) || self.poison_rules(m) || !free || self.sim.nobody && self.goes_after(m) {
            } else if m.mode != Mode::Dead {
                match m.kind {
                    MobKind::Warden => { self.warden(m); self.knock_step(m); }
                    MobKind::Bonehand | MobKind::Husk => self.bonehand(m),
                    MobKind::Rat | MobKind::Louse | MobKind::Stoat | MobKind::Olm | MobKind::Chiton => self.small_life(m),
                    MobKind::Moth => self.moth(m),
                    MobKind::Bats => self.bats(m),
                    MobKind::Toad => self.toad(m),
                    MobKind::Wisp => self.wisp(m),
                    MobKind::Harrier => self.harrier(m),
                    MobKind::Cutpurse => self.cutpurse(m),
                    MobKind::Sentry => self.sentry(m),
                    MobKind::Keeper => self.keeper(m),
                    MobKind::Reaper => self.reaper(m),
                    MobKind::Crown => {}
                    MobKind::Smith | MobKind::Lamplighter | MobKind::Watcher | MobKind::Outfitter => self.folk_step(m),
                    // Whoever is only a row or a sheet.
                    _ => self.bonehand(m),
                }
            } else if m.kind == MobKind::Warden && self.time > self.sim.warden.back_at {
                m.gone = false;
                (m.x, m.y) = self.far_room();
                (m.px, m.py, m.hp, m.gone) = (m.x, m.y, m.max_hp, false);
                self.warden_whole(m);
                self.warden_forgets(m);
                self.emit(Ev::WardenReturns, m.x, m.y, 0.);
                self.say("Somewhere far off, the Warden stands up again.");
            }
            // Keep the last accepted step for steering until the new one has been chosen. Coming back elsewhere rebases it.
            if (m.px, m.py) == before { (m.px, m.py) = at; }
            if m.mode != Mode::Dead { self.stops_at_the_shop(m); }
            m.drive = if m.gone || m.mode == Mode::Dead || m.rooted() { (0., 0.) } else { ((m.x - m.px) / DT, (m.y - m.py) / DT) };
            m.moving = (m.x - m.px).hypotenuse(m.y - m.py) > 0.002;
            // Setting off and stopping are changes too, though its mind is the same.
            if m.mode == mode && m.act().0 != did.0 { m.leave(did); }
            m.room = self.floor.room_of(m.x, m.y);
        }
        self.sits_back();
        self.appetite_ends(&mut mobs);
        // Of what comes apart there is nothing left but its pieces, once they lie. The Warden and the Crown are not done yet.
        mobs.retain(|m| m.mode != Mode::Dead || m.t < DEAD_LEAVE || !crate::ether::parts(m.kind) || m.body.skin.is_empty() || m.body.left > 0 || matches!(m.kind, MobKind::Warden | MobKind::Crown) || crate::folk::is(m.kind));
        self.clump_step(&mut mobs);
        self.crowd_step(&mut mobs, &mut crowd_before);
        self.haven_turns(&mut mobs);
        // The accepted drive ends here. Pushes and recoil have their own movement below.
        for m in &mut mobs { m.limit_drive((m.x - m.px) / DT, (m.y - m.py) / DT); }
        // Of more than so many the rest are quick to find their feet.
        for m in mobs.iter_mut().filter(|m| m.limp.is_some()).skip(crate::tuning::tumble::AT_ONCE) { if let Some(l) = &mut m.limp { (l.dazed, l.rises) = (0., 8.); } }
        self.flung_step(&mut mobs);
        for m in &mut mobs { self.each(|w| if !w.lies_down() { w.keeps_apart(m); w.keeps_from_face(m); }); }
        self.recoil_mobs(&mut mobs);
        for m in &mut mobs { if let Some(p) = self.sway_step(m) { blows.palm(m.id, p); } }
        self.crowd_turns(&mut mobs, &crowd_before, &blows);
        self.mob_falls_all(&mut mobs);
        self.foe_blows(&mut mobs, &blows);
        blows.clear();
        self.sim.blows = blows;
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }

    // ------------------------------------------------------------ moving about
    pub(crate) fn go(&self, m: &mut Mob, to: (f32, f32), speed: f32, r: f32) -> bool {
        if !m.has_control() { return false; }
        let support = m.ground_support();
        let drag = if support >= 1. { 1. } else { m.can_drag() };
        if support < PURCHASE && drag < PURCHASE { return false; }
        let Some(to) = self.wend(m, to, r) else { return true };
        let speed = if m.wits.turn.held { speed * crate::tuning::changes::briar::DRAGS } else { speed };
        let (dx, dy) = (to.0 - m.x, to.1 - m.y);
        let d = dx.hypotenuse(dy);
        if d < 0.05 { return false; }
        let want = dy.arctangent2(dx);
        let speed = speed * m.pace() * self.gas_slows(m) * self.icehouse_pace(m.id) * if m.flies() { 1. } else { self.snow_drags(m.x, m.y) };
        if support >= 1. {
            let step = (speed * DT).smaller(d);
            let hit = self.sets_foot(m, dx / d * step, dy / d * step, r);
            if !hit { self.leans_over(m, step, r); }
            let gap = (want - m.face + PI).rem_euclid(PI * 2.) - PI;
            let most = crate::tuning::tumble::HEELS * DT;
            m.face += (gap * 0.18).clamp(-most, most);
            return hit;
        }
        // Poor footing needs time to turn the body and to gather speed again. Drive it from the direction it actually faces.
        self.turn_toward(m, want);
        let ahead = angle_gap(want, m.face).cosine().larger(0.);
        let (s, c) = m.face.sine_cosine();
        let grip = self.grips(m.x, m.y).larger(LEAST_GRIP);
        let old = (m.drive.0 * c + m.drive.1 * s).larger(0.);
        let cap = CRAWL_SPEED * drag * (1. - support) + speed * support;
        let pull = if m.crawl_low() > 0. { m.crawl_traction() } else { 1. };
        let want = speed.smaller(cap) * ahead * (pull * (1. - support) + support);
        let change = (DRAG_ACCEL + (FOOT_ACCEL - DRAG_ACCEL) * support) * grip * DT;
        let step = ((old + (want - old).clamp(-change, change)).smaller(cap) * DT).smaller(d);
        let hit = self.sets_foot(m, c * step, s * step, r);
        if !hit { self.leans_over(m, step, r); }
        hit
    }

    /// A step, or one back out of the way of a leaf that is opening onto them.
    fn sets_foot(&self, m: &mut Mob, dx: f32, dy: f32, r: f32) -> bool {
        let z = if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) };
        let wide = gem_matter::plan(m.figure()).size.0 * 0.5;
        let by = crate::wall_pose::steps_out_of_swing(&self.floor, &self.building.leaves, &self.sim.door_shut_at, self.time, V(m.x, m.y, z), wide, V(dx, dy, 0.));
        let (dx, dy) = by.unwrap_or((dx, dy));
        self.mob_slides(m, dx, dy, r, true)
    }

    /// What pulls sideways takes a walker along with it, step by step.
    fn leans_over(&self, m: &mut Mob, step: f32, r: f32) {
        if let Some(l) = crate::adrift::leans(&self.drift, &self.floor, m.x, m.y) { self.mob_slides(m, l.0 * step, l.1 * step, r, true); }
    }

    /// How far the body can turn in a step. An attack has to wait until the pieces that carry it are lined up.
    pub(crate) fn turn_toward(&self, m: &mut Mob, want: f32) -> bool {
        if !m.has_control() { return false; }
        let support = m.ground_support();
        let drag = if support >= 1. { 1. } else { m.can_drag() };
        if support < PURCHASE && drag < PURCHASE { return false; }
        let gap = (want - m.face + PI).rem_euclid(PI * 2.) - PI;
        let grip = if m.flies() { 1. } else { self.grips(m.x, m.y).larger(LEAST_GRIP) };
        let most = (CRAWL_TURN * drag * (1. - support) + FOOT_TURN * support) * grip * DT;
        m.face += (gap * 0.18).clamp(-most, most);
        angle_gap(want, m.face) <= FACES
    }

    /// The next point to walk to along a distance field, looking two tiles ahead so nobody marches in right angles.
    fn next(&self, m: &Mob, way: Way, r: f32) -> Option<(f32, f32)> {
        let s = &self.sim;
        let (field, up) = match way { Way::ToPlayer => (&s.to_player, false), Way::FromPlayer => (&s.to_player, true), Way::ToNest => (&s.to_nest, false), Way::ToTarget => (&s.to_target, false) };
        let (a, at) = field.step_from(self.mob_place(m), up)?;
        match field.step_from(at, up).map(|b| b.0) { Some(b) if open_line(&self.floor, (m.x, m.y, m.z), b, r, &s.walk) => Some(b), _ => Some(a) }
    }

    fn follow(&self, m: &mut Mob, way: Way, speed: f32, r: f32) -> bool {
        match self.next(m, way, r) { Some(p) => { self.go(m, p, speed, r); true } None => false }
    }

    pub(crate) fn to_player(&self, m: &Mob) -> (f32, f32) { if self.sim.nobody { return (nav::FAR as f32, m.face); } let (dx, dy) = (self.player.x - m.x, self.player.y - m.y); (dx.hypotenuse(dy).hypotenuse((self.mob_above(m).abs() - 1.).larger(0.)), dy.arctangent2(dx)) }
    pub(crate) fn sees_player(&self, m: &Mob, props: bool) -> bool {
        if self.sim.nobody { return false; }
        let p = &self.player;
        // Their eyes, and the player's face: over an edge that is what shows.
        let (eyes, face) = ((m.x, m.y, m.z + m.h + 1.2), (p.x, p.y, p.z + p.eyes() - 0.1));
        !self.green_veils(m.x, m.y) && (!m.blind() || (m.x - p.x).hypotenuse(m.y - p.y) < crate::tuning::minds::FEELS) && nav::sees(&self.floor, eyes, face, props) && !self.air_hides(face, eyes) && !self.veiled(m.x, m.y, p.x, p.y)
            && (!props || self.seen_over(V(eyes.0, eyes.1, eyes.2)))
    }

    /// A guard on watch sees ahead, and senses whoever comes too close from the side or rear.
    pub(crate) fn watches_player(&self, m: &Mob, d: f32, dir: f32, far: f32) -> bool {
        use crate::tuning::minds::{GUARD_AWARE, GUARD_FEELS, GUARD_VIEW};
        let close = if self.crouched_for_sneak() { GUARD_FEELS } else { GUARD_AWARE };
        d < far && (d < close || angle_gap(dir, m.face) < GUARD_VIEW) && self.sees_player(m, true)
    }

    /// Whether somebody sees the player now, for the eye on the screen. Each is asked by the test its own mind goes by, and nothing
    /// changes by asking. One that only stands on watch counts while the player has it in view: nobody is told of one behind them.
    pub fn eyes_on_player(&self) -> bool {
        self.mobs.iter().any(|m| {
            if m.gone || m.mode == Mode::Dead || m.laid_low() || !m.has_control() || self.time < m.wits.still_until { return false; }
            let (d, dir) = self.to_player(m);
            let after = matches!(m.mode, Mode::Chase | Mode::Windup | Mode::Attack);
            (after || angle_gap(dir + PI, self.player.face) < crate::tuning::minds::GUARD_VIEW) && self.eyes_of(m, d, dir, after)
        })
    }
    /// The same of one of them. `after`: it has gone for somebody already.
    fn eyes_of(&self, m: &Mob, d: f32, dir: f32, after: bool) -> bool {
        match m.kind {
            MobKind::Warden => self.warden_sees(m, d, dir) || matches!(m.mode, Mode::Windup | Mode::Attack) && self.sees_player(m, true),
            MobKind::Sentry => m.timer >= 0. && self.sentry_sees(m, d, dir),
            MobKind::Keeper => m.mode != Mode::Kneel && d < 6. && self.sees_player(m, false),
            // They look for no player, or go by something else than their eyes.
            MobKind::Rat | MobKind::Louse | MobKind::Stoat | MobKind::Olm | MobKind::Chiton | MobKind::Moth | MobKind::Bats | MobKind::Toad | MobKind::Wisp | MobKind::Cutpurse | MobKind::Crown => false,
            k if crate::folk::is(k) || gem_matter::anatomy(m.figure()).roots.is_some() => false,
            _ if after => self.sees_player(m, true),
            _ if !matches!(m.mode, Mode::Idle | Mode::Seek) => false,
            _ if self.paired(m) => self.watches_player(m, d, dir, crate::tuning::pair::WATCHES),
            k => crate::beings::nature(k).is_some_and(|n| !n.sleeps) && self.watches_player(m, d, dir, crate::tuning::beings::WATCHES),
        }
    }
    /// By how much light is on the player, unless something has drawn it away.
    fn warden_sees(&self, m: &Mob, d: f32, dir: f32) -> bool {
        let sight = if self.time < self.sim.warden.lured_until { 3. } else { WARDEN_SIGHT * (0.35 + 0.65 * self.player.exposure) };
        let hunting = self.time >= self.sim.warden.away_until && matches!(m.mode, Mode::Wander | Mode::Seek | Mode::Chase);
        hunting && d < sight && (d < 2. || angle_gap(dir, m.face) < 1.2 || m.mode == Mode::Chase) && self.sees_player(m, true)
    }
    fn sentry_sees(&self, m: &Mob, d: f32, dir: f32) -> bool { d < SENTRY_RANGE && angle_gap(dir, m.v) < SENTRY_HALF && self.sees_player(m, true) }

    fn crouched_for_sneak(&self) -> bool {
        let p = &self.player;
        p.motion.low && p.motion.bend >= crate::tuning::minds::SNEAK_BEND && !p.motion.slide && !p.motion.swim && p.vz == 0. && !p.climbing()
    }

    pub(crate) fn amble(&mut self, m: &mut Mob, speed: f32, r: f32) {
        m.timer -= DT;
        if (m.tx - m.x).hypotenuse(m.ty - m.y) < 0.3 || m.timer < 0. {
            if m.timer > 0. { return; }
            let p = if m.room >= 0 { self.spot_in(m.room as usize) } else { (m.x, m.y) };
            (m.tx, m.ty) = p;
            m.timer = self.rng().between(2., 5.);
        }
        if self.go(m, (m.tx, m.ty), speed, r) { (m.tx, m.ty) = (m.x, m.y); }
    }

    // ------------------------------------------------------------ hearing
    /// Sound walks the floor plan: round corners and through doorways, never through walls.
    pub(crate) fn hear(&mut self) {
        let noises = std::mem::take(&mut self.sim.noises);
        // Nobody is there yet to hear it.
        if self.landing_waits() { return; }
        if noises.is_empty() { return; }
        let keen = if self.heat >= 3. { 1.35 } else { 1. };
        let mut mobs = std::mem::take(&mut self.mobs);
        for n in &noises {
            let s = &mut self.sim;
            s.ear.flood(n.x, n.y, &s.deaf, (n.r * keen).ceil() as u16);
            // Everybody's cup remembers the way the sound came round the last corner.
            if !n.mine && !n.alarm { self.each(|w| {
                let (x, y) = (w.player.x, w.player.y);
                if w.sim.ear.at(x, y) as f32 <= n.r && let Some((a, b)) = w.sim.ear.step(x, y, false) { w.player.arms.heard = Some((w.time, (b - y).arctangent2(a - x))); }
            }); }
            for m in mobs.iter_mut().filter(|m| m.mode != Mode::Dead && (!n.alarm || m.kind == MobKind::Warden)) {
                if m.gone && self.icehouse_held(m.id) { continue; }
                let d = self.sim.ear.at(m.x, m.y);
                if d == FAR { continue; }
                let d = d as f32;
                if d <= n.r * keen { self.harks(m, n); }
                match m.kind {
                    MobKind::Warden if d <= n.r * keen && self.time > self.sim.warden.lured_until && self.time > self.sim.warden.away_until && (n.mine || !self.warden_keeps()) && matches!(m.mode, Mode::Wander | Mode::Seek | Mode::Idle) => {
                        // The Warden's own hammering is no news to it.
                        if !n.mine && (n.x - m.x).hypotenuse(n.y - m.y) < 2.5 { continue; }
                        self.send_warden(m, n.x, n.y);
                    }
                    MobKind::Bonehand if m.mode == Mode::Sleep && d <= n.r * 0.75 => { m.set(Mode::Rise); self.emit(Ev::BoneRise, m.x, m.y, 0.); }
                    MobKind::Bonehand if self.paired(m) && d <= n.r * 0.75 => self.guard_hears(m, (n.x, n.y), 6.),
                    MobKind::Bats if m.v == 0. && n.r >= 7. && d <= n.r * 0.7 => self.bat_stirs(m),
                    MobKind::Rat if n.r >= 5. && d <= n.r * 0.7 && !matches!(m.mode, Mode::Flee | Mode::Stagger) => { m.set(Mode::Flee); self.emit(Ev::RatSqueak, m.x, m.y, 0.); }
                    MobKind::Toad if m.v == 0. && n.r >= 5. && d <= n.r * 0.5 => self.plop(m),
                    _ => self.being_hears(m, n, d),
                }
            }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        let mut noises = noises;
        noises.clear();
        // What the creatures' own racket just caused is heard next step.
        noises.append(&mut self.sim.noises);
        self.sim.noises = noises;
    }

    // ------------------------------------------------------------ the Warden
    fn send_warden(&mut self, m: &mut Mob, x: f32, y: f32) {
        (m.tx, m.ty) = (x, y);
        self.sim.warden.search = 5.;
        if m.mode != Mode::Seek { m.set(Mode::Seek); }
    }
    fn warden_forgets(&mut self, m: &mut Mob) {
        m.set(Mode::Wander);
        (m.tx, m.ty, m.timer) = (m.x, m.y, 0.);
        self.sim.warden.scent_at = self.time + 8.;
        self.sim.warden.wounds = 0;
    }
    /// The first floor of a first lap: whoever is on it may never have met it.
    pub(crate) fn first_steps(&self) -> bool { self.depth == 1 && self.cycle == 0 && !self.sim.lab }
    /// It has no reason yet to leave its own room.
    fn warden_keeps(&self) -> bool { self.first_steps() && self.dwell < WARDEN_KEEPS && self.stats.taken == 0 }
    /// It has struck home. Somebody new to it gets the chance to do better.
    pub(crate) fn warden_struck(&mut self) {
        let w = &mut self.sim.warden;
        w.struck = if self.time - w.struck_at < WARDEN_HUNT { w.struck + 1 } else { 1 };
        w.struck_at = self.time;
        if !self.first_steps() || self.player.lives < 1 || self.player.lives > 1 && self.sim.warden.struck < 2 { return; }
        self.sim.warden.struck = 0;
        self.sim.warden.away_until = self.time + WARDEN_TURNS;
        self.say("The Warden turns away. It will be back, so get out of sight.");
    }
    /// Something that can see has told the Warden where you are.
    fn ping(&mut self, x: f32, y: f32) { let r = 60. * self.sky_hushes(x, y); self.sim.noises.push(crate::sim::Noise { x, y, r, mine: false, alarm: true }); }

    pub(crate) fn banish_warden(&mut self) {
        let to = self.far_room();
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.kind == MobKind::Warden && m.mode != Mode::Dead) {
            (m.x, m.y) = to;
            (m.px, m.py) = to;
            m.drive = (0., 0.);
            self.warden_forgets(m);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// A voice in the furthest room, which the Warden believes.
    pub(crate) fn lure_far(&mut self, seconds: f32) {
        let (x, y) = self.far_room();
        self.sim.warden.lured_until = self.time + seconds;
        self.emit(Ev::Echo, x, y, 0.);
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.kind == MobKind::Warden && !matches!(m.mode, Mode::Dead | Mode::Flee)) { self.send_warden(m, x, y); }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    pub(crate) fn rout(&mut self, m: &mut Mob) {
        (m.tx, m.ty) = self.far_room();
        m.set(Mode::Flee);
        self.sim.warden.wounds = 0;
        self.sim.warden.learned = true;
        self.sim.dirty = true;
        self.emit(Ev::WardenRout, m.x, m.y, 0.);
        self.rouse(-1.);
        self.say("The Warden breaks off. It will remember that.");
    }

    fn warden(&mut self, m: &mut Mob) {
        let (d, dir) = self.to_player(m);
        let time = self.time;
        let by = m.best();
        let reach = m.comes_within(by);
        let lured = time < self.sim.warden.lured_until;
        let away = time < self.sim.warden.away_until;
        let sees = self.warden_sees(m, d, dir);
        self.warden_says = match m.mode {
            Mode::Chase | Mode::Windup | Mode::Attack => "The Warden has you",
            Mode::Seek if away => "The Warden has turned away",
            Mode::Seek if lured => "The Warden is after something else",
            Mode::Seek if self.sim.warden.kept_out => "The Warden is beating on a door",
            Mode::Seek => "The Warden heard something",
            Mode::Stagger => "The Warden is reeling",
            Mode::Flee => "The Warden is running",
            _ => "The Warden is wandering",
        };
        match m.mode {
            Mode::Windup => {
                if !m.can_use(m.wits.by) { m.set(Mode::Chase); return; }
                if m.t >= m.tell() {
                m.set(Mode::Attack);
                self.emit(Ev::WardenSwing, m.x, m.y, 0.);
                self.noise(m.x, m.y, noise::SWING, false);
                self.drives_blow(m);
            } return; }
            Mode::Attack => {
                let dash = m.wits.by.reach().dash > 0.;
                if m.t > if dash { m.spent() } else { 0.9 } {
                    if away { let (x, y) = self.far_room(); self.send_warden(m, x, y); } else { m.set(Mode::Chase); }
                } else if dash { self.drives_blow(m); }
                return;
            }
            Mode::Stagger => { if m.t > m.timer {
                self.sim.warden.braced_until = time + 6.;
                // The floor's teeth do not tell it where anybody is.
                if std::mem::take(&mut m.flag) { m.set(Mode::Wander); (m.tx, m.ty, m.timer) = (m.x, m.y, 0.); } else { self.send_warden(m, self.player.x, self.player.y); }
            } return; }
            Mode::Flee => {
                self.aim_field(m);
                if !self.follow(m, Way::ToTarget, 6.2, WARDEN_R) || m.t > 14. || (m.tx - m.x).hypotenuse(m.ty - m.y) < 1.5 { self.warden_forgets(m); }
                return;
            }
            _ => {}
        }
        if sees {
            if m.mode != Mode::Chase { m.set(Mode::Chase); self.emit(Ev::WardenSpots, m.x, m.y, 0.); }
            (m.tx, m.ty) = (self.player.x, self.player.y);
            self.sim.warden.scent_at = time + 6.;
            if d < reach && m.can_use(by) {
                if self.turn_toward(m, dir) {
                    if by.reach().dash > 0. { self.draws_back(m); }
                    else { (m.wits.by, m.wits.landed) = (by, false); m.set(Mode::Windup); self.drawn_back(m); }
                }
                return;
            }
        } else if m.mode == Mode::Chase { self.emit(Ev::WardenLoses, m.x, m.y, 0.); let (x, y) = (m.tx, m.ty); self.send_warden(m, x, y); }
        else if !lured && !away && !self.haven.holds && self.alarm >= ALARM_HUNTS && time > self.sim.warden.scent_at {
            self.sim.warden.scent_at = time + 6.;
            let (x, y) = (self.player.x, self.player.y);
            self.send_warden(m, x, y);
        }
        let full = warden_speed(self.alarm) * m.legs();
        let speed = match m.mode { Mode::Chase => full, Mode::Seek => full * 0.85, _ => full * 0.6 };
        let there = (m.tx - m.x).hypotenuse(m.ty - m.y) < 0.8;
        match m.mode {
            Mode::Seek if there => {
                // Looks about where it last had you before giving up.
                self.sim.warden.search -= DT;
                let want = m.face + 1.6 * DT / 0.18;
                self.turn_toward(m, want);
                if self.sim.warden.search < 0. { m.set(Mode::Wander); m.timer = 0.; }
                return;
            }
            Mode::Wander if there => {
                m.timer -= DT;
                if m.timer < 0. {
                    let lair = self.floor.spawns.iter().find(|s| s.kind == MobKind::Warden).map(|s| s.room).filter(|_| self.warden_keeps());
                    let near: Vec<usize> = if let Some(r) = lair { vec![r] } else { self.floor.rooms.iter().filter(|r| !matches!(r.kind, RoomKind::Secret | RoomKind::Vault | RoomKind::Shop | RoomKind::Start | RoomKind::Landing) && !self.keeps_out(r.id as i32)).map(|r| r.id).collect() };
                    if !near.is_empty() { let k = near[self.rng().int(0, near.len() as i32 - 1) as usize]; (m.tx, m.ty) = self.spot_in(k); }
                    m.timer = self.rng().between(1.5, 4.);
                }
                return;
            }
            _ => {}
        }
        self.aim_field(m);
        self.sim.warden.kept_out = false;
        if m.mode == Mode::Chase && open_line(&self.floor, (m.x, m.y, m.z), (m.tx, m.ty), WARDEN_R, &self.sim.shun) { self.go(m, (m.tx, m.ty), speed, WARDEN_R); return; }
        let Some(p) = self.next(m, Way::ToTarget, WARDEN_R) else {
            // Nowhere to go: the way is warded, or the errand was nonsense.
            (m.tx, m.ty) = (m.x, m.y);
            return;
        };
        let warded = |w: &World, q: (f32, f32)| { let r = w.floor.room_of(q.0, q.1); r != m.room && w.keeps_out(r) || !w.in_haven(m.x, m.y) && w.in_haven(q.0, q.1) };
        if warded(self, p) {
            let dir = (p.1 - m.y).arctangent2(p.0 - m.x);
            self.turn_toward(m, dir);
            // It listens for a little, and goes by.
            if m.mode == Mode::Seek { self.sim.warden.search -= DT; if self.sim.warden.search < 0. { self.warden_forgets(m); } }
            return;
        }
        // A barred door is a door it has not finished with.
        let step = self.sim.to_target.step_from(self.mob_place(m), false).map_or(p, |s| s.0);
        if self.sim.walk[self.floor.idx(step.0, step.1)] { self.beat(m, step); return; }
        self.go(m, p, speed, WARDEN_R);
    }

    /// Points the shared field at the Warden's errand. Bars and spikes are in the way unless there is no other.
    fn aim_field(&mut self, m: &Mob) {
        let (rev, tile, at) = (self.sim.rev, self.floor.idx(m.tx, m.ty), self.mob_place(m));
        let s = &mut self.sim;
        if s.target_key.0 == usize::MAX || s.target_key.1 != rev { s.to_target.broadens(&self.floor, &s.walk); }
        if s.target_key.0 != tile || s.target_key.1 != rev { s.to_target.flood(m.tx, m.ty, &s.shun, FAR - 1); s.target_key = (tile, rev, false); }
        if !s.target_key.2 && s.to_target.at_place(at) == FAR { s.to_target.flood(m.tx, m.ty, &s.thru, FAR - 1); s.target_key.2 = true; }
    }

    fn beat(&mut self, m: &mut Mob, at: (f32, f32)) {
        self.sim.warden.kept_out = true;
        // Up to the planks first.
        let dir = (at.1 - m.y).arctangent2(at.0 - m.x);
        let near = nav::bumps(&self.floor, m.x + (at.0 - m.x) * 0.1, m.y + (at.1 - m.y) * 0.1, WARDEN_R, &self.sim.walk);
        if !near { self.go(m, at, 2., WARDEN_R); }
        else { self.turn_toward(m, dir); }
        if m.ground_support() < crate::tuning::minds::CRAWLS || angle_gap(dir, m.face) > FACES || self.time < self.sim.warden.beat_at { return; }
        self.sim.warden.beat_at = self.time + 1.2;
        let cell = self.floor.idx(at.0, at.1);
        let Some(i) = self.floor.doors.iter().position(|d| d.tiles().any(|t| (t.1 * self.floor.w + t.0) as usize == cell)) else { return };
        let (cx, cy) = self.floor.doors[i].center();
        self.floor.doors[i].hits += 1;
        let (hits, barred) = (self.floor.doors[i].hits, self.floor.doors[i].barred);
        self.emit(Ev::BarHit, cx, cy, hits as f32);
        self.noise(cx, cy, noise::HIT, false);
        if hits % 3 == 0 { self.thaw_door(i); }
        if barred && hits >= 4 { self.deed(Deed::ShutOut); }
        if barred && hits >= 8 {
            let d = &mut self.floor.doors[i];
            (d.barred, d.hits) = (false, 0);
            self.sim.dirty = true;
            self.emit(Ev::GrateBreak, cx, cy, 0.);
            if self.news(cx, cy) { self.say("The planks give."); }
        }
    }

    // ------------------------------------------------------------ bones and vermin
    fn bonehand(&mut self, m: &mut Mob) {
        let (d, dir) = self.to_player(m);
        let husk = m.kind == MobKind::Husk;
        // Light is hard on a thing that is mostly gaps.
        let speed = BONE_SPEED * m.legs() * if m.kind == MobKind::Harrier { 0.4 } else if husk { if self.beamed(m.x, m.y) { 0.35 } else { 0.8 } } else { 1. };
        let speed = crate::beings::nature(m.kind).map_or(speed, |n| n.speed * m.legs());
        // What it can still do says how near it has to come.
        let by = m.best();
        let reach = m.reaches(by).near;
        if self.being_acts(m, d, dir, speed) { return; }
        match m.mode {
            Mode::Idle if husk => if m.t > 1.5 && d < 14. { m.set(Mode::Chase); m.timer = 6.; },
            // Nothing down here with wings lies down to sleep because it lost them.
            Mode::Idle if m.kind == MobKind::Harrier => if d < 7. { m.set(Mode::Chase); m.timer = 6.; },
            Mode::Idle | Mode::Seek if self.paired(m) => self.pair_watches(m, d, dir),
            Mode::Sleep | Mode::Idle => { if m.mode == Mode::Idle && m.t > 5. { m.set(Mode::Sleep); } }
            // They may be taken away while it is still putting itself together.
            Mode::Rise if husk && !m.enough() => if m.t > HUSK_GIVES_UP { self.fall(m); m.set(Mode::Dead); m.hp = 0; self.emit(Ev::BoneDown, m.x, m.y, 0.); },
            Mode::Rise => if m.t > 0.9 { m.set(Mode::Chase); m.timer = 6.; },
            Mode::Chase => {
                if self.sees_player(m, true) { m.timer = 6.; if !m.blind() { m.wits.gropes.knew = Some((self.player.x, self.player.y)); } } else { m.timer -= DT; }
                if m.timer < 0. { m.set(Mode::Idle); return; }
                // Bones on oil.
                if m.legs() > 0.5 && !crate::beings::legless(m.figure()) && self.pools.at(m.x, m.y).is_some_and(|(s, d)| { let k = self.slides_at(m.x, m.y); k > 0. && d > 0.1 && m.sap() != Some(s) && self.rng().chance(crate::tuning::wet::SLIPS * k * DT) }) { m.set(Mode::Stagger); m.timer = 0.7; return; }
                // And on glaze and lake ice, by dice of its own.
                if m.legs() > 0.5 && !crate::beings::legless(m.figure()) && self.slips_on_ice(m) { m.set(Mode::Stagger); m.timer = 0.7; return; }
                if self.arms_itself(m, d, speed) { return; }
                if self.shield_errand(m, d, speed) { return; }
                if m.blind() && !self.sees_player(m, false) { return self.gropes(m, speed); }
                if d < reach && m.can_use(by) && self.sees_player(m, false) {
                    if self.turn_toward(m, dir) && !self.waits_its_turn() { self.draws_back(m); }
                    return;
                }
                if self.keeps_off(m, d, dir, speed) { return; }
                if d < 6. && line_ends(&self.floor, (m.x, m.y, m.z), (self.player.x, self.player.y), 0.3, &self.sim.walk).is_some_and(|z| !self.floor.tall || (z - self.player.z).abs() < 1.) { let p = (self.player.x, self.player.y); self.go(m, p, speed, 0.3); }
                else { self.follow(m, Way::ToPlayer, speed, 0.3); }
            }
            Mode::Flee => self.regroups(m, speed),
            Mode::Kneel => self.stoops(m),
            Mode::Windup if !m.can_use(m.wits.by) => m.set(Mode::Chase),
            Mode::Windup => if m.t > m.tell() {
                m.set(Mode::Attack);
                if crate::beings::made(m.kind) { self.being_says(m, crate::beings::STRIKES); } else { self.emit(Ev::BoneSwing, m.x, m.y, 0.); }
                self.drives_blow(m);
            },
            Mode::Attack => if m.t > m.spent() { m.set(Mode::Chase); } else { self.drives_blow(m); },
            Mode::Stagger => if m.t > m.timer { m.set(Mode::Chase); m.timer = 6.; },
            _ => m.set(Mode::Chase),
        }
    }

    pub(crate) fn runs_from_player(&self, m: &mut Mob, speed: f32) -> bool { self.follow(m, Way::FromPlayer, speed, 0.18) }
    pub(crate) fn appetite_to_nest(&mut self, m: &mut Mob, (x, y): (f32, f32), speed: f32) -> bool {
        let rev = self.sim.rev;
        let s = &mut self.sim;
        if s.nest_rev != rev { s.nest_rev = rev; s.to_nest.flood(x, y, &s.walk, FAR - 1); }
        self.follow(m, Way::ToNest, speed, 0.18)
    }

    fn moth(&mut self, m: &mut Mob) {
        let light = self.lights.iter().filter(|l| matches!(l.kind, LightKind::Lamp | LightKind::Brazier | LightKind::Torch | LightKind::Wisp | LightKind::Glow)).map(|l| (l, (l.x - m.x).hypotenuse(l.y - m.y)))
            .filter(|(l, d)| *d < 10. && clear(&self.floor, m.x, m.y, l.x, l.y, false)).max_by(|a, b| (a.0.radius / (2. + a.1)).against(&(b.0.radius / (2. + b.1)))).map(|(l, d)| (l.x, l.y, l.kind, d));
        m.h = 1.1 + (self.time * 5. + m.id as f32).sine() * 0.18;
        let Some((x, y, kind, d)) = light else { m.flag = false; self.amble(m, 1.2, 0.1); return };
        let a = self.time * 2.2 + m.id as f32;
        self.go(m, (x + a.cosine() * 0.6, y + a.sine() * 0.6), 2.9, 0.1);
        if kind == LightKind::Lamp && d < 1.2 {
            if !m.flag { m.flag = true; m.timer = 2.5; self.emit(Ev::MothSettles, m.x, m.y, 0.); }
            m.timer -= DT;
            if m.timer < 0. { m.timer = 5.; self.ping(m.x, m.y); }
        } else { m.flag = false; }
    }

    fn plop(&mut self, m: &mut Mob) {
        m.v = 1.;
        m.timer = 8.;
        self.emit(Ev::ToadPlop, m.x, m.y, 0.);
        self.noise(m.x, m.y, noise::SPLASH, false);
    }
    fn toad(&mut self, m: &mut Mob) {
        let (d, _) = self.to_player(m);
        m.timer -= DT;
        if m.v > 0. { if m.timer < 0. && d > 4. { m.v = 0.; m.timer = 3.; } return; }
        if d < 1.3 && self.player.moving || d < 3.2 && self.player.sprinting { self.plop(m); return; }
        // It goes quiet when somebody is near. That is the warning.
        if m.timer < 0. { m.timer = self.rng().between(2.5, 6.); if d > 3.5 { self.emit(Ev::ToadCroak, m.x, m.y, 0.); } }
    }

    fn wisp(&mut self, m: &mut Mob) {
        m.h = 1.2 + (self.time * 1.7).sine() * 0.15;
        let (d, _) = self.to_player(m);
        if !m.flag {
            m.flag = true;
            let crack = self.floor.doors.iter().find(|d| d.kind == DoorKind::Crack && d.open == 0.).map(|c| { let c = c.center(); self.free_near(c.0, c.1) });
            (m.tx, m.ty) = crack.unwrap_or(self.floor.exit);
        }
        m.timer -= DT;
        if !self.player.lamp_up || d > 7. || !self.sees_player(m, false) { return; }
        if m.timer < 0. { m.timer = 4.; self.emit(Ev::WispCalls, m.x, m.y, 0.); }
        if d < 1. { if m.v == 0. { m.v = 1.; self.ping(m.x, m.y); } } else if d > 2. { m.v = 0.; }
        if (m.tx - m.x).hypotenuse(m.ty - m.y) < 1.2 { return; }
        // Waits to be followed.
        if d < 4.5 {
            let (rev, tile) = (self.sim.rev, self.floor.idx(m.tx, m.ty));
            let s = &mut self.sim;
            if s.lure_key != (tile, rev) { s.lure_key = (tile, rev); s.to_lure.flood(m.tx, m.ty, &s.walk, FAR - 1); }
            if let Some(p) = self.sim.to_lure.step_from(self.mob_place(m), false).map(|s| s.0) { self.go(m, p, 3.4, 0.1); }
        }
    }

    // ------------------------------------------------------------ what heat buys
    pub(crate) fn harrier_loses_lift(&mut self, m: &mut Mob) {
        m.set(Mode::Down);
        (m.v, m.timer) = (0., LANDED);
        if m.h == 0. { self.emit(Ev::HarrierDown, m.x, m.y, 0.); }
    }

    fn harrier(&mut self, m: &mut Mob) {
        // A lift lost in the air is a fall, even if it had already started a dive.
        if !m.gone && !m.flag && (m.downed() || m.mode == Mode::Down && m.h > 0.) {
            if m.mode != Mode::Down { self.harrier_loses_lift(m); }
            if m.h > 0. {
                let k = 1. - AIR_DRAG * DT;
                m.v -= crate::tuning::falls::FALLS * DT;
                let to = V(m.x + (m.x - m.px) * k, m.y + (m.y - m.py) * k, (m.h + m.v * DT).larger(0.));
                if self.harrier_flight(m, to).is_some_and(|n| n.2 > 0.5) { m.v = 0.; }
                m.t = 0.;
                if m.h == 0. { m.v = 0.; self.emit(Ev::HarrierDown, m.x, m.y, 0.); }
                return;
            }
        }
        if m.flag {
            if !m.downed() && !matches!(m.mode, Mode::Windup | Mode::Attack | Mode::Stagger) { m.flag = false; m.set(Mode::Flee); }
            else { return self.bonehand(m); }
        }
        let (d, _) = self.to_player(m);
        // Blind, it circles over the last thing it heard.
        let (px, py) = m.wits.heard.filter(|_| m.blind()).unwrap_or((self.player.x, self.player.y));
        match m.mode {
            Mode::Away => {
                m.timer -= DT;
                if m.timer < 0. && !self.haven.holds {
                    let a = self.rng().between(-PI, PI);
                    let Some((V(x, y, z), h)) = self.harrier_entrance(px, py, a) else { m.timer = 1.; return };
                    (m.gone, m.x, m.y, m.z, m.h) = (false, x, y, z, h);
                    (m.px, m.py, m.pz, m.stood) = (m.x, m.y, m.z, (m.x, m.y));
                    m.set(Mode::Seek);
                    self.emit(Ev::HarrierCome, m.x, m.y, 0.);
                }
            }
            // There is a roof on it, and nobody to be seen.
            Mode::Seek if self.haven.holds => m.set(Mode::Flee),
            Mode::Seek => {
                let k = (HARRIER_SPEED * m.can(Can::Fly) * DT / d.larger(0.01)).smaller(1.);
                let to = V(m.x + (px - m.x) * k, m.y + (py - m.y) * k, m.h + (3. - m.h) * 0.05);
                self.harrier_flight(m, to);
                m.face = (py - m.y).arctangent2(px - m.x);
                if (px - m.x).hypotenuse(py - m.y) < 0.6 { m.set(Mode::Windup); }
            }
            // Its shadow sits on you for a second and a half. Then it does.
            Mode::Windup => {
                let track = 0.06 * m.can(Can::Fly);
                let to = V(m.x + (px - m.x) * track, m.y + (py - m.y) * track, m.h);
                self.harrier_flight(m, to);
                if m.t > 1.1 && m.t - DT <= 1.1 { (m.tx, m.ty) = (px, py); }
                if m.t > crate::tuning::minds::DIVE_TELL { m.wits.landed = false; m.set(Mode::Attack); self.emit(Ev::HarrierDive, m.tx, m.ty, 0.); }
            }
            Mode::Attack => {
                let dive = crate::tuning::minds::DIVE_TOUCH;
                let u = (m.t / dive).smaller(1.);
                let before = ((m.t - DT) / dive).clamp(0., 1.);
                let h = m.h * (1. - u * u) / (1. - before * before).larger(1e-4);
                let to = V(m.x + (m.tx - m.x) * 0.25, m.y + (m.ty - m.y) * 0.25, h);
                let met = self.harrier_flight(m, to);
                if m.h > 0. && met.is_some() {
                    m.reel(INTERRUPTED);
                } else if u >= 1. || m.h == 0. {
                    self.noise(m.x, m.y, noise::HIT, false);
                    m.set(Mode::Down);
                    m.timer = LANDED;
                }
            }
            Mode::Down | Mode::Stagger => if m.t > m.timer.larger(LANDED) { if m.downed() { (m.flag, m.h, m.timer) = (true, 0., 6.); m.set(Mode::Chase); } else { m.set(Mode::Flee); } },
            _ => {
                let step = HARRIER_SPEED * DT * m.can(Can::Fly) / d.larger(0.01);
                let to = V(m.x + (m.x - px) * step, m.y + (m.y - py) * step, m.h + DT * 4. * m.can(Can::Fly));
                self.harrier_flight(m, to);
                if m.h > 5. || d > HARRIER_REACH { m.gone = true; m.set(Mode::Away); m.timer = 7.; }
            }
        }
    }

    fn nest(&mut self) -> usize {
        if let Some(t) = self.floor.things.iter().find(|t| t.kind == ThingKind::Nest) { return t.id; }
        let (x, y) = self.far_room();
        let room = self.floor.room_of(x, y).max(0) as usize;
        self.floor.add_thing(ThingKind::Nest, x, y, room).id
    }

    fn cutpurse(&mut self, m: &mut Mob) {
        let (d, dir) = self.to_player(m);
        // Nothing to steal with: it drops what it has, and goes.
        if (m.can(Can::Grip) <= 0. || m.ground_support() < crate::tuning::minds::CRAWLS) && matches!(m.mode, Mode::Seek | Mode::Carry) {
            self.lets_go(m);
            m.set(Mode::Flee);
        }
        let legs = m.legs();
        match m.mode {
            Mode::Flee => if !self.follow(m, Way::FromPlayer, THIEF_SPEED * legs, 0.25) || m.t > 6. { m.gone = true; m.set(Mode::Away); m.timer = f32::MAX; },
            Mode::Away => {
                m.timer -= DT;
                if m.timer < 0. {
                    let n = self.nest();
                    let (x, y) = (self.floor.things[n].x, self.floor.things[n].y);
                    if (x - self.player.x).hypotenuse(y - self.player.y) < 9. || self.player.gems == 0 { m.timer = 5.; return; }
                    (m.gone, m.x, m.y, m.px, m.py) = (false, x, y, x, y);
                    m.set(Mode::Seek);
                    self.emit(Ev::ThiefCome, x, y, 0.);
                }
            }
            Mode::Seek => {
                // It only comes on while you are not looking, and only takes from someone standing still.
                let watched = d < 5. && angle_gap(dir + PI, self.player.face) < 0.7 && self.player.exposure > 0.3 && self.sees_player(m, true);
                if watched && self.sim.still < 0.8 { if d < 2.5 { self.follow(m, Way::FromPlayer, 5. * legs, 0.25); } else { self.turn_toward(m, dir); } return; }
                if d < THIEF_REACH && !m.blind() && self.sim.still > 0.7 && self.player.gems > 0 && self.turn_toward(m, dir) {
                    self.player.gems -= 1;
                    m.set(Mode::Carry);
                    // Its fist stays shut until it is shaken or it loses its grip.
                    m.flag = true;
                    self.emit(Ev::ThiefTakes, m.x, m.y, 0.);
                    self.say("The Cutpurse has one of your gems. Run it down!");
                    return;
                }
                if d > 0.7 { self.follow(m, Way::ToPlayer, if d < 5. { 3. } else { 4.6 } * legs, 0.25); }
            }
            Mode::Carry => {
                let n = self.nest();
                let (x, y) = (self.floor.things[n].x, self.floor.things[n].y);
                let rev = self.sim.rev;
                let s = &mut self.sim;
                if s.nest_rev != rev { s.nest_rev = rev; s.to_nest.flood(x, y, &s.walk, FAR - 1); }
                let on = self.follow(m, Way::ToNest, THIEF_SPEED * legs, 0.25);
                if (x - m.x).hypotenuse(y - m.y) < 0.8 || !on && m.t > 20. {
                    self.floor.things[n].n += 1;
                    m.flag = false;
                    m.gone = true;
                    m.set(Mode::Away);
                    m.timer = 45.;
                    self.emit(Ev::ThiefAway, x, y, 0.);
                    self.say("The Cutpurse has reached its nest with your gem. You can take it back there.");
                }
            }
            Mode::Stagger => if m.t > m.timer { m.set(if m.flag { Mode::Carry } else { Mode::Seek }); },
            _ => m.set(if m.flag { Mode::Carry } else { Mode::Seek }),
        }
    }
    /// A thief that is shaken lets go of what it took.
    pub(crate) fn lets_go(&mut self, m: &mut Mob) {
        if m.kind != MobKind::Cutpurse || !m.lets_go() { return; }
        let room = self.floor.room_of(m.x, m.y).max(0) as usize;
        let i = self.floor.add_thing(ThingKind::Gem, m.x, m.y, room).id;
        self.goods_fall(i, crate::tuning::lying::FROM_BOX, V::default());
        // A dropped gem falls at their feet without striking them.
        if let Some(s) = self.lost.last_mut().filter(|l| l.goods() == Some(i)).and_then(|l| l.shard.as_mut()) { s.spares(); }
    }

    fn sentry(&mut self, m: &mut Mob) {
        m.v = (m.v + SENTRY_SPIN * DT).rem_euclid(PI * 2.);
        m.face = m.v;
        let (d, dir) = self.to_player(m);
        if m.timer < 0. { m.timer += DT; if m.timer >= 0. { m.timer = 0.; m.flag = false; } return; }
        let sees = self.sentry_sees(m, d, dir);
        if !sees { m.timer = (m.timer - DT * 0.7).larger(0.); if m.timer == 0. { m.flag = false; m.set(Mode::Idle); } return; }
        if !m.flag { m.flag = true; m.set(Mode::Windup); self.emit(Ev::SentrySees, m.x, m.y, 0.); }
        m.timer += DT;
        // It holds on you while it makes up its mind.
        m.v -= SENTRY_SPIN * DT * 0.7;
        if m.timer > SENTRY_PATIENCE { m.timer = -5.; m.set(Mode::Attack); self.emit(Ev::SentryAlarm, m.x, m.y, 0.); self.rouse(1.); let (x, y) = (self.player.x, self.player.y); self.ping(x, y); self.say("The sentry has seen you, and tells the whole floor."); }
    }

    fn keeper(&mut self, m: &mut Mob) {
        let (d, dir) = self.to_player(m);
        match m.mode {
            Mode::Kneel => if m.t > KEEPER_KNEEL { m.set(Mode::Idle); self.emit(Ev::KeeperRises, m.x, m.y, 0.); if self.news(m.x, m.y) { self.say("The Keeper stands."); } },
            Mode::Windup => if m.t > crate::tuning::minds::KEEPER_TELL { m.set(Mode::Attack); self.emit(Ev::KeeperSwing, m.x, m.y, 0.); },
            Mode::Attack => if m.t > 1. { m.set(Mode::Idle); },
            _ => { if d < 6. { m.face = dir; } if d < m.comes_within(crate::minds::Move::Blow) && self.sees_player(m, false) { m.wits.landed = false; m.set(Mode::Windup); } }
        }
    }

    /// It goes through walls, slower than a walk, and only behind somebody's back. Whoever looks at it drives it off, and whoever has looked
    /// long enough is rid of it. `v` is how long it has been looked at.
    fn reaper(&mut self, m: &mut Mob) {
        if m.gone { return; }
        // Older saves can have one that has been out for minutes, and nothing in it says that nobody looked.
        if m.v >= REAPER_BEARS { m.v = 0.; }
        let (d, dir) = self.to_player(m);
        m.h = 0.3 + (self.time * 2.).sine() * 0.1;
        let open = self.floor.flags[self.floor.idx(m.x, m.y)] & SOLID == 0;
        let shy = self.anybody(|p| self.reaper_met(m, p));
        if shy {
            m.v += DT;
            if m.mode != Mode::Away { m.v += REAPER_FLINCHES; m.set(Mode::Away); self.emit(Ev::ReaperComes, m.x, m.y, 0.); }
            if m.v >= REAPER_BEARS { m.gone = true; return; }
        } else if m.t > if m.mode == Mode::Away { REAPER_WAITS } else { 2. } && m.mode != Mode::Chase { m.set(Mode::Chase); }
        if m.mode == Mode::Idle { return; }
        let back = m.mode == Mode::Away;
        if !back { m.face = dir; }
        let s = if back { -REAPER_BACKS } else { REAPER_SPEED };
        let (x, y) = (m.x + dir.cosine() * s * DT, m.y + dir.sine() * s * DT);
        (m.x, m.y) = (x.clamp(0.5, self.floor.w as f32 - 0.5), y.clamp(0.5, self.floor.h as f32 - 0.5));
        // Never out of a wall, nor from the level above or below: there nobody could have seen it.
        if !back && open && d < REAPER_TOUCH && self.mob_above(m).abs() < crate::tuning::falls::REACH_UP { self.emit(Ev::ReaperStrikes, m.x, m.y, 0.); self.struck("the thing behind you", m.x, m.y, crate::wounds::Strike::SCYTHE); m.set(Mode::Away); }
    }
    /// Whether somebody has it before their eyes. Close by it is felt through a wall as well.
    fn reaper_met(&self, m: &Mob, p: &Player) -> bool {
        if p.lives <= 0 { return false; }
        let (dx, dy) = (m.x - p.x, m.y - p.y);
        let d = dx.hypotenuse(dy);
        d < REAPER_SEEN && angle_gap(dy.arctangent2(dx), p.face) < crate::tuning::fair::SEEN
            && (d < REAPER_FELT || nav::sees(&self.floor, (p.x, p.y, p.z + p.eyes()), (m.x, m.y, m.z + m.h + 1.2), false))
    }

    // ------------------------------------------------------------ being hurt
    /// Wounds that can take a living figure out of its day or its fight.
    pub(crate) fn living_injuries(&mut self, m: &mut Mob) { self.living_injuries_from(m, None); }

    fn living_injuries_from(&mut self, m: &mut Mob, attacker: Option<usize>) {
        if m.gone || m.mode == Mode::Dead || m.body.skin.is_empty() || gem_matter::anatomy(m.figure()).vitals.is_empty() { return; }
        if !m.enough() {
            self.why_ends(m, false);
            self.die_from(m, attacker);
        } else if m.body.spent >= crate::tuning::able::LIVING_BLOOD {
            self.because(|| format!("{:?} ends: too much blood lost", m.kind));
            self.die_from(m, attacker);
        } else if m.mode != Mode::Down && m.can(Can::Walk) < crate::tuning::able::SUPPORT {
            self.lays_low(m);
        }
    }

    fn lays_low(&mut self, m: &mut Mob) {
        self.lets_go(m);
        m.set(Mode::Down);
        m.moving = false;
        if let Some(p) = crate::folk::person(m.kind) { self.say(format!("{} is down.", p.name)); }
    }

    fn sneak_bonus(&self, m: &Mob) -> i32 {
        let p = &self.player;
        if !self.crouched_for_sneak()
            // A point that was drawn back goes in as well unseen as a quick one. The weapon's own great blow is no stab.
            || p.arms.heavy() && !(p.arms.charged() && p.points_first()) || p.arms.beat > 1 || p.arms.quick || p.arms.casting
            || m.hurt_until > self.time || m.guards() || crate::folk::is(m.kind)
            || matches!(m.kind, MobKind::Warden | MobKind::Keeper | MobKind::Crown)
        { return 0; }
        let Some((bonus, rear)) = p.gear.like(p.weapon).sneak_profile() else { return 0 };
        match m.mode {
            Mode::Sleep => bonus,
            Mode::Idle | Mode::Wander if m.wits.heard.is_none() => {
                let (_, toward) = self.to_player(m);
                if angle_gap(m.face + PI, toward) <= rear.to_radians() { bonus } else { 0 }
            }
            _ => 0,
        }
    }

    /// The bonus the next blow would have from whoever is under the sight, for the sight to show. 0 if the weapon does not come so far, if
    /// something hides them, or if they pass for furniture. Nothing changes by asking.
    pub fn sneak_sight(&self) -> i32 {
        let p = &self.player;
        // What follows on a blow is no surprise any more.
        let first = p.arms.beat == 0 || p.arms.rang;
        let fresh = match p.act {
            Act::Idle | Act::Walk | Act::Run => first,
            // Let go too soon it is a light blow, and drawn all the way back it has to be a point.
            Act::Charge => first && p.arms.hand_blow().is_none() && (p.act_t < p.charge_time() || crate::tuning::arms::charge(p.gear.like(p.weapon)).point),
            Act::Attack => !self.sim.struck && p.arms.hand_blow().is_none(),
            _ => false,
        };
        // A staff casts at a light touch, and the answer to a parry is quick and not quiet.
        if !fresh || !self.crouched_for_sneak() || self.sim.nobody || p.weapon == Weapon::Staff || p.arms.counter > self.time
            || p.visible_weapon_in(p.weapon_hand()) != Some(p.weapon)
        { return 0; }
        let (reach, arc, damage) = p.stroke_span();
        let (reach, _) = self.with_what_is_left(reach, damage);
        let near = crate::tuning::minds::SNEAK_SIGHT;
        let (mut parts, mut spare) = (vec![], Default::default());
        let mut under: Option<(f32, &Mob)> = None;
        for m in self.mobs.iter().filter(|m| self.in_reach(m, reach, arc)) {
            let Cut::Ball { eye, dir } = self.aimed_at(p.face, true, m.z) else { continue };
            m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut parts, &mut spare);
            for s in m.contact_slots() {
                let at = parts[s.part as usize].put(s.at);
                let to = at - eye;
                let far = to.dot(dir);
                if far < 0. || far > under.map_or(reach, |u| u.0) || to.dot(to) - far * far > near * near { continue; }
                if nav::sees(&self.floor, (p.x, p.y, p.z + p.eyes()), (at.0, at.1, m.z + at.2), true) { under = Some((far, m)); }
            }
        }
        under.filter(|(_, m)| m.mode != Mode::Sleep || gem_matter::anatomy(m.figure()).shams.is_none()).map_or(0, |(_, m)| self.sneak_bonus(m))
    }

    /// The weapon has reached a body. The defender can still stop the blow.
    pub(crate) fn wound_melee(&mut self, m: &mut Mob, damage: i32, angle: f32, push: f32, cut: Cut) {
        let bonus = self.sneak_bonus(m);
        self.wound_with(m, damage, angle, push, cut, Some((self.seated(), bonus)), WoundContact::Ordinary);
    }

    /// A player attack without the melee opening bonus.
    pub(crate) fn wound_from_player(&mut self, m: &mut Mob, damage: i32, angle: f32, push: f32, cut: Cut) {
        self.wound_from_seat(m, damage, angle, push, cut, self.seated());
    }

    pub(crate) fn wound_from_seat(&mut self, m: &mut Mob, damage: i32, angle: f32, push: f32, cut: Cut, seat: usize) {
        self.wound_with(m, damage, angle, push, cut, Some((seat, 0)), WoundContact::Ordinary);
    }

    /// A blow (`damage` above 0) or a push (0) from the direction `angle`, `push` tiles back.
    pub(crate) fn wound(&mut self, m: &mut Mob, damage: i32, angle: f32, push: f32, cut: Cut) {
        self.wound_with(m, damage, angle, push, cut, None, WoundContact::Ordinary);
    }

    /// The moving parts met at a known place, after any held shield was checked on the same sweep.
    pub(crate) fn wound_peer(&mut self, m: &mut Mob, damage: i32, angle: f32, push: f32, cut: Cut, met: crate::blow::Met) {
        self.wound_with(m, damage, angle, push, cut, None, WoundContact::Peer(met));
    }

    pub(crate) fn wound_boot(&mut self, m: &mut Mob, damage: i32, angle: f32, push: f32, cut: Cut, (met, fitted): (crate::blow::Met, bool)) {
        self.wound_with(m, damage, angle, push, cut, Some((self.seated(), 0)), WoundContact::Boot { met, fitted });
    }

    fn wound_with(&mut self, m: &mut Mob, damage: i32, angle: f32, push: f32, cut: Cut, attack: Option<(usize, i32)>, contact: WoundContact) {
        if self.floor.courtyard_ward(m.x, m.y) { return; }
        if m.mode == Mode::Dead { return; }
        let peer = matches!(contact, WoundContact::Peer(_));
        let fitted = matches!(contact, WoundContact::Boot { fitted: true, .. });
        if !peer { self.party_struck(m); }
        let met = match contact {
            WoundContact::Ordinary => self.met(m, damage, &cut),
            WoundContact::Peer(met) | WoundContact::Boot { met, .. } => met,
        };
        let hit = self.events.len();
        self.events.push(Event { kind: Ev::Hit, x: m.x, y: m.y, n: damage as f32, cells: met.pack(), ..Default::default() });
        if damage > 0 && !peer { self.fate_cut(m, cut); }
        if m.kind == MobKind::Keeper { return; }
        let through = if matches!(contact, WoundContact::Ordinary) { self.fended(m, damage, angle, cut) } else { Some((damage, cut)) };
        let attacker = attack.map(|(seat, _)| seat);
        let shielded = through.is_none() && self.events[hit + 1..].iter()
            .any(|e| matches!(e.kind, Ev::Blocked | Ev::Splits) && e.mob == Some(m.kind));
        if shielded { self.events[hit].hit_shield(); }
        if let Some(seat) = attacker && (through.is_some() || shielded) { self.events[hit].impact_by(seat); }
        let Some((damage, cut)) = through else { if attacker.is_some() { self.guard_struck(m); } return };
        let settled = self.time >= m.hurt_until;
        m.hurt_until = self.time + 0.14;
        let push = if m.kind == MobKind::Crown { 0. } else { push };
        self.ground_tips(m, angle, push);
        // Keep the ordinary sleep vulnerability, then add a single opening-strike bonus.
        let bonus = if damage > 0 && !matches!(cut, Cut::None) { attack.map_or(0, |(_, bonus)| bonus) } else { 0 };
        let damage = (if m.mode == Mode::Sleep || self.icehouse_brittle(m.id) { damage * 3 } else { damage }) + bonus;
        let had = m.hp.max(1);
        // A foot that does harm pushes all the same.
        let jab = self.player.act == Act::Attack && self.player.arms.hand_blow() == Some(crate::fists::Blow::Punch);
        let pushed = damage == 0 || self.sim.fist && !jab;
        let throw = (angle.cosine(), angle.sine());
        self.sim.felt = 0.;
        let frozen = self.being_struck(m, damage, &cut);
        let dealt = damage > 0 && !matches!(cut, Cut::None);
        // An edge that would be the end of it may still leave two that live. One that was struck this moment only loses grains.
        if settled && !frozen && damage >= m.hp && self.being_splits(m, damage, &cut, throw, true) { return m.steps_back(angle, push); }
        let done = self.cleave(m, damage as f32 / had as f32 * CUT_SHARE, damage, cut, throw, m.kind == MobKind::Cutpurse || frozen);
        if bonus > 0 && m.hp < had { self.say("Sneak strike."); }
        let folk = crate::folk::is(m.kind);
        if damage > 0 && folk && !self.sim.wild { self.folk_minds(m); }
        // A blunt knock can put somebody down with the body still whole.
        if folk && done && matches!(cut, Cut::None) && !self.sim.wild && m.mode != Mode::Down && m.enough() {
            m.hp = 1;
            return self.lays_low(m);
        }
        // A body with next to nothing left is not one.
        if done || !m.stands_up() { self.why_ends(m, done); self.die_from(m, attacker); return self.fells(m, angle, push, (!fitted).then_some(cut)); }
        self.living_injuries_from(m, attacker);
        if m.mode == Mode::Dead || m.laid_low() { return; }
        if settled && self.being_splits(m, damage, &cut, throw, false) { return m.steps_back(angle, push); }
        match m.kind {
            MobKind::Warden => {
                self.sim.warden.away_until = 0.;
                m.flag = false;
                if pushed && self.time > self.sim.warden.braced_until && !matches!(m.mode, Mode::Stagger | Mode::Flee) {
                    m.set(Mode::Stagger);
                    m.timer = WARDEN_STAGGER;
                    self.emit(Ev::WardenStagger, m.x, m.y, 0.);
                } else if matches!(m.mode, Mode::Wander | Mode::Seek) { let (x, y) = (self.player.x, self.player.y); self.send_warden(m, x, y); }
            }
            MobKind::Bonehand | MobKind::Husk => m.reel(if pushed { 1.2 } else { 0.4 + crate::tuning::blows::REELS * self.sim.felt }),
            MobKind::Smith | MobKind::Lamplighter | MobKind::Watcher | MobKind::Outfitter => self.folk_struck(m),
            // What it does not feel does not stop it.
            k => if let Some(n) = crate::beings::nature(k).filter(|_| pushed || m.hp < had) { if damage > 0 { self.being_holed(m); } m.reel(n.flinch * if pushed { 1.2 } else { 0.4 }); },
        }
        if attacker.is_some() { self.guard_struck(m); }
        // It is met where it stands, and goes from there.
        if let Some((a, n)) = self.adrift_throws(m.x, m.y, angle, push) { m.steps_back(a, n); } else { m.steps_back(angle, push); }
        if pushed || dealt {
            self.reels_from(m, angle, push, pushed, if fitted { ReelAt::FittedKick } else { ReelAt::Cut(cut) });
        }
    }

    /// Stone comes down on one that is too big to be felled by it: the Warden's plates are driven in, and what wears the crown is buried for
    /// a while, once. Says whether it was felt.
    pub(crate) fn weighed_down(&mut self, m: &mut Mob) -> bool {
        if m.kind == MobKind::Warden { self.trap(m, false); return true; }
        if self.time <= self.sim.buried { return false; }
        self.sim.buried = self.time + 2.;
        // Nothing about it is sharp.
        let had = self.sim.force.replace(gem_matter::arms::Force::BLUNT);
        self.crown_buried(m);
        self.sim.force = had;
        true
    }

    /// The floor's own teeth. `spikes`, or else a dart.
    pub(crate) fn trap(&mut self, m: &mut Mob, spikes: bool) {
        // Spikes break on some of them.
        if !m.grounded() || gem_matter::anatomy(m.figure()).hard { return; }
        match m.kind {
            MobKind::Warden => {
                if self.time < self.sim.warden.bit_until || m.mode == Mode::Flee { return; }
                self.sim.warden.bit_until = self.time + 1.6;
                self.sim.warden.wounds += 1;
                let (knew, face) = (m.mode != Mode::Wander, m.face);
                self.wound(m, 2, m.face + PI, 0., Cut::Ball { eye: V(m.x, m.y, 0.05), dir: V(1., 0., 0.) });
                if m.mode == Mode::Dead { return; }
                if self.sim.warden.wounds >= 2 { if spikes { self.deed(Deed::Routed); } self.rout(m); }
                else {
                    m.set(Mode::Stagger);
                    m.timer = 1.6;
                    if spikes && !knew { (m.flag, m.face) = (true, face); }
                    self.emit(Ev::WardenStagger, m.x, m.y, 0.);
                }
            }
            MobKind::Harrier => { if spikes { self.deed(Deed::Spiked); } self.die(m); }
            _ => self.die(m),
        }
    }

    pub(crate) fn die(&mut self, m: &mut Mob) { self.die_from(m, None); }

    fn die_from(&mut self, m: &mut Mob, attacker: Option<usize>) {
        if m.mode == Mode::Dead { return; }
        let carrying = m.kind == MobKind::Cutpurse && m.lets_go();
        self.fate_down(m);
        self.fall(m);
        self.codex_died(m);
        self.poison_ends(m);
        m.set(Mode::Dead);
        m.hp = 0;
        if let Some(p) = crate::folk::person(m.kind) { self.folk_died(m, p); }
        else if !self.sim.wild {
            if !m.owes_kin() { self.stats.kills += 1; self.spoils(m); }
            let mut kill = Event { kind: Ev::Kill, x: m.x, y: m.y, ..Default::default() };
            if let Some(seat) = attacker { kill.impact_by(seat); }
            self.events.push(kill);
        }
        // The bones went down armed, some of them.
        if m.kind == MobKind::Bonehand && self.rng().chance(0.55) { let room = self.floor.room_of(m.x, m.y).max(0) as usize; let n = self.rng().int(1, 3); let t = self.floor.add_thing(ThingKind::Charges, m.x, m.y, room); t.n = n; let i = t.id; self.goods_fall(i, crate::tuning::lying::FROM_BOX, gem_matter::V::default()); }
        match m.kind {
            MobKind::Crown => self.crown_falls(m.x, m.y),
            MobKind::Bonehand | MobKind::Husk => self.emit(Ev::BoneDown, m.x, m.y, 0.),
            MobKind::Harrier => { m.h = 0.; self.emit(Ev::HarrierDown, m.x, m.y, 0.); }
            MobKind::Warden => { self.sim.warden.back_at = self.time + WARDEN_RETURNS; self.warden_says = "The Warden is down, for now"; self.say("The Warden comes apart. The pieces are still moving."); }
            MobKind::Cutpurse => {
                self.emit(Ev::ThiefCaught, m.x, m.y, 0.);
                if carrying { self.player.gems += 1; self.taken(gem_matter::Figure::Gem, m.x, m.y); self.emit(Ev::Gem, m.x, m.y, 1.); self.deed(Deed::NotToday); self.say("Got it. And your gem back."); }
            }
            _ => self.being_says(m, crate::beings::FALLS),
        }
    }
}

#[cfg(test)]
mod sneak_tests {
    use super::*;

    fn setup() -> (World, Mob) {
        let mut world = World::lab(5);
        world.player.x = 10.5;
        world.player.y = 6.0;
        world.player.vz = 0.0;
        world.player.weapon = Weapon::Knife;
        world.player.motion.low = true;
        world.player.motion.bend = 1.0;
        world.lab_guard(9.5, 6.0, false);
        let mut mob = world.mobs.pop().unwrap();
        mob.set(Mode::Idle);
        mob.face = PI;
        (world, mob)
    }

    #[test]
    fn a_guard_in_front_sees_you_in_the_dark_and_one_behind_does_not() {
        let (mut world, mob) = setup();
        (world.player.exposure, world.player.face) = (0., PI);
        // One of the two who stand guard, up and on watch.
        world.pair = Some([mob.id, mob.id]);
        world.mobs = vec![mob];
        assert!(!world.eyes_on_player(), "its back is turned");
        world.mobs[0].face = 0.;
        assert!(world.eyes_on_player(), "it looks straight at them");
        world.mobs[0].set(Mode::Seek);
        assert!(world.eyes_on_player(), "it has stopped to look at them");
        world.player.face = 0.;
        assert!(!world.eyes_on_player(), "nobody is told of one they have not turned to");
        world.mobs[0].set(Mode::Chase);
        assert!(world.eyes_on_player(), "it has made itself known");
        world.mobs[0].set(Mode::Sleep);
        world.player.face = PI;
        assert!(!world.eyes_on_player(), "it sleeps");
    }

    #[test]
    fn a_blow_that_its_shield_takes_brings_a_guard_at_once() {
        let (mut world, mut mob) = setup();
        world.pair = Some([mob.id, mob.id]);
        for (mode, by_player, then) in [(Mode::Idle, true, Mode::Chase), (Mode::Seek, true, Mode::Chase), (Mode::Seek, false, Mode::Seek)] {
            (mob.mode, mob.face, mob.hurt_until) = (mode, 0., 0.);
            let mut shield = crate::shields::Held::whole();
            shield.up = 1.;
            mob.shield = Some(shield);
            // Straight at the middle of the board.
            let (mut at, mut spare) = (vec![], Default::default());
            mob.stand_shield(&world, 1., &mut at, &mut spare);
            let board = gem_matter::plan(gem_matter::Figure::Shield);
            let mid = board.slots.iter().fold(V::default(), |a, s| a + at[s.part as usize].put(s.at)) * (1. / board.slots.len() as f32);
            let cut = Cut::Ball { eye: mid + V(1., 0., 0.), dir: V(-1., 0., 0.) };
            let had = mob.hp;
            if by_player { world.wound_from_player(&mut mob, 1, PI, 0., cut); } else { world.wound(&mut mob, 1, PI, 0., cut); }
            assert_eq!((mob.hp, mob.mode), (had, then), "by the player: {by_player}, it was in {mode:?}");
        }
    }

    #[test]
    fn melee_sneak_profiles_respect_facing_and_awareness() {
        let (mut world, mut mob) = setup();
        for (weapon, expected) in [
            (Weapon::Knife, 3), (Weapon::Sword, 2), (Weapon::Spear, 2), (Weapon::Axe, 1),
            (Weapon::Bill, 1), (Weapon::Pick, 1), (Weapon::Staff, 1), (Weapon::Flail, 1),
            (Weapon::Greatsword, 1), (Weapon::Maul, 1), (Weapon::Found, 2),
            (Weapon::Pistol, 0), (Weapon::Blunderbuss, 0), (Weapon::Bow, 0),
            (Weapon::Bailiff, 0), (Weapon::Surveyor, 0), (Weapon::Ram, 0), (Weapon::Caster, 0),
        ] {
            world.player.weapon = weapon;
            assert_eq!(world.sneak_bonus(&mob), expected, "{weapon:?}");
        }
        mob.face = PI + 60_f32.to_radians();
        world.player.weapon = Weapon::Knife;
        assert_eq!(world.sneak_bonus(&mob), 3);
        world.player.weapon = Weapon::Sword;
        assert_eq!(world.sneak_bonus(&mob), 0);
        mob.face = PI;
        for mode in [Mode::Seek, Mode::Chase, Mode::Windup, Mode::Attack, Mode::Stagger, Mode::Rise] {
            mob.set(mode);
            assert_eq!(world.sneak_bonus(&mob), 0);
        }
        mob.set(Mode::Sleep);
        assert_eq!(world.sneak_bonus(&mob), 2);
        world.player.motion.low = false;
        assert_eq!(world.sneak_bonus(&mob), 0);
    }

    #[test]
    fn what_the_sight_promises_is_what_the_blow_does() {
        // Which weapon, which way the guard faces, whether the player is down, how far off they are and what the guard is at.
        for (weapon, face, low, far, mode, sneak) in [
            (Weapon::Knife, PI, true, 0.98, Mode::Idle, true), (Weapon::Sword, PI, true, 0.98, Mode::Idle, true),
            (Weapon::Knife, 0., true, 0.98, Mode::Idle, false), (Weapon::Knife, PI, false, 0.98, Mode::Idle, false),
            (Weapon::Knife, PI, true, 2.8, Mode::Idle, false), (Weapon::Knife, PI, true, 0.98, Mode::Chase, false),
        ] {
            let (mut w, mut mob) = setup();
            (mob.hp, mob.max_hp, mob.face) = (90, 90, face);
            mob.set(mode);
            w.mobs = vec![mob];
            for t in &mut w.floor.things { t.gone = true; }
            w.player.safe_until = 100.;
            w.player.weapon = weapon;
            assert_eq!(w.player.visible_weapon_in(w.player.weapon_hand()), Some(weapon));
            (w.player.x, w.player.px, w.player.motion.low) = (9.5 + far, 9.5 + far, low);
            let still = Input { aim: Some(PI), pitch: 0.15, ..Default::default() };
            for _ in 0..28 { w.step(&still); }
            let what = format!("{weapon:?}, facing {face}, crouched {low}, {far} off, {mode:?}");
            assert_eq!(w.sneak_sight() > 0, sneak, "the sight: {what}");
            let mut heard = false;
            for n in 0..60 { w.step(&Input { attack: n == 0, ..still }); heard |= w.notice == "Sneak strike."; }
            assert_eq!(heard, sneak, "the blow: {what}");
        }
    }

    #[test]
    fn the_sight_does_not_give_away_what_passes_for_furniture() {
        let (mut w, _) = setup();
        for t in &mut w.floor.things { t.gone = true; }
        w.mobs.clear();
        w.spawn(MobKind::Mimic, 9.6, 6.);
        w.mobs[0].set(Mode::Sleep);
        (w.player.face, w.sim.pitch) = (PI, -0.6);
        let Cut::Ball { eye, dir } = w.aimed(PI, true) else { unreachable!() };
        assert!(w.look(eye, dir, 2.).is_some_and(|l| matches!(l.what, crate::inspect::What::Mob(_))), "it is under the sight");
        assert!(w.sneak_bonus(&w.mobs[0]) > 0 && w.sneak_sight() == 0);
    }

    #[test]
    fn melee_sneak_bonus_requires_body_harm_and_cannot_repeat_while_reeling() {
        let (mut world, mut mob) = setup();
        let base_health = mob.hp;
        world.wound_melee(&mut mob, 0, PI, 0.0, Cut::None);
        assert_eq!(mob.hp, base_health);
        assert!(!world.events.iter().any(|e| e.kind == Ev::Notice));

        let (mut world, mut mob) = setup();
        let cut = Cut::Ball { eye: V(10.5, 6.0, 0.8), dir: V(-1.0, 0.0, 0.0) };
        let (mut ordinary, mut unaware) = setup();
        ordinary.wound(&mut unaware, 1, PI, 0.0, cut);
        world.wound_melee(&mut mob, 1, PI, 0.0, cut);
        assert!(mob.hp < unaware.hp);
        assert!(world.events.iter().any(|e| e.kind == Ev::Notice));
        assert_eq!(world.sneak_bonus(&mob), 0);
    }

    #[test]
    fn a_drawn_stab_from_behind_counts_as_unseen() {
        let unseen = |weapon: Weapon, special: bool| {
            let (mut w, mut mob) = setup();
            (mob.hp, mob.max_hp) = (90, 90);
            w.mobs = vec![mob];
            for t in &mut w.floor.things { t.gone = true; }
            w.player.weapon = weapon;
            let still = Input { aim: Some(PI), pitch: 0.15, ..Default::default() };
            if special { w.step(&Input { heavy: true, ..still }); }
            else {
                let ticks = (w.player.charge_time() / DT).ceil() as usize + 2;
                for _ in 0..ticks { w.step(&Input { combat: true, attack: true, ..still }); }
                w.step(&still);
                assert!(w.player.arms.charged(), "{weapon:?} was drawn back");
            }
            for _ in 0..90 {
                if w.events.iter().any(|e| e.kind == Ev::Hit) { return w.notice == "Sneak strike."; }
                w.step(&still);
            }
            panic!("{weapon:?} never landed");
        };
        assert!(unseen(Weapon::Knife, false), "a drawn point goes in unseen");
        assert!(!unseen(Weapon::Sword, false), "a drawn edge is a wide swing");
        assert!(!unseen(Weapon::Knife, true), "and so is the knife's own great blow");
    }

    #[test]
    fn a_knife_in_cloth_wakes_nobody_in_the_next_room_and_a_maul_on_plate_does() {
        let sleeps_on = |weapon: Weapon, stuff: gem_matter::Stuff| {
            let (mut w, mut mob) = setup();
            (mob.hp, mob.max_hp, mob.timer) = (90, 90, 9.);
            mob.set(Mode::Stagger);
            mob.body = crate::ether::Body::of(mob.figure(), true, mob.body.rev);
            for s in &mut mob.body.skin { s.stuff = stuff; }
            w.mobs = vec![mob];
            for t in &mut w.floor.things { t.gone = true; }
            // As far off as whoever sleeps behind the next door.
            w.lab_guard(13.5, 6., false);
            w.mobs[1].set(Mode::Sleep);
            w.player.weapon = weapon;
            let still = Input { aim: Some(PI), pitch: 0.15, ..Default::default() };
            let mut hit = false;
            for n in 0..60 {
                w.step(&Input { attack: n == 0, ..still });
                hit |= w.events.iter().any(|e| e.kind == Ev::Hit);
            }
            assert!(hit, "{weapon:?} never landed");
            w.mobs[1].mode == Mode::Sleep
        };
        assert!(sleeps_on(Weapon::Knife, gem_matter::Stuff::Cloth), "a stab in cloth is heard where it is made");
        assert!(!sleeps_on(Weapon::Maul, gem_matter::Stuff::Iron), "a maul on plate wakes the next one");
    }
}
