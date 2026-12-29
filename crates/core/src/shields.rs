//! What is held in front. A shield is a body of its own, in the left hand of whoever has one, and a blow has to get through it:
//! it is chipped, burnt and split like anything somebody made, and goes from hand to hand with its holes in it.
//!
//! Nobody asks from which side a blow comes. It goes along a line, and either there are boards on that line or there are not.

use crate::wield::Hand;
use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Blow, Body, Cut};
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::ether::{FETCHES, PICKS_UP};
use crate::tuning::shields::*;
use crate::tuning::{BONE_CLAWS, DT};
use crate::wounds::Strike;
use gem_matter::shields::MIDDLE;
use gem_matter::{Act, Can, Figure, Part, Stuff, V, Zone, pitch, plan, pose, yaw};
use std::f32::consts::PI;
use std::sync::OnceLock;

use crate::pack::{In, Out, Pack, Shape};
impl World {
    /// A weapon that hooks or hammers was stopped by the boards. They go aside, and whoever holds them goes `by` tiles after them along
    /// `angle`, or that far back against it.
    pub(crate) fn shield_driven(&mut self, m: &mut Mob, angle: f32, by: f32) {
        // The first step is fitted with the shield still up, and the feet take the rest.
        let step = by.clamp(-crate::tuning::tumble::BACKS * DT, crate::tuning::tumble::BACKS * DT);
        if by != 0. { self.shield_shoves(m, angle, step); m.steps_back(angle, by - step); }
        self.drives_aside(m, ASIDE);
    }
    /// Whoever holds a shield is moved `by` tiles at once, as far as they and the shield have room.
    pub(crate) fn shield_shoves(&mut self, m: &mut Mob, angle: f32, by: f32) {
        if m.mode == Mode::Dead || m.kind == crate::map::MobKind::Keeper || m.rooted() { return; }
        let by = by * self.mire_slows(m);
        self.slide_mob_body(m, angle.cosine() * by, angle.sine() * by, 0.3, false);
        if m.mode == Mode::Stagger { m.timer += SHOVES_FOR; }
    }
}
const F: Figure = Figure::Shield;

/// One in the hand of a creature.
#[derive(Clone, Debug)]
pub struct Held { pub body: Body, /// 0 at its side .. 1 in front of it.
    pub up: f32, /// World time until which it has been driven aside, and when it last stopped something.
    pub aside: f32, pub(crate) took: f32 }
crate::pack::pack!(Held { up, aside, took } body { body: Some(F) });
/// The one on the player's arm. No other body is kept without saying whose it is.
impl Pack for Option<Body> {
    fn put(&self, o: &mut Out) { self.is_some().put(o); if let Some(b) = self { b.save_put(F, o); } }
    fn get(i: &mut In) -> Option<Self> { Some(if bool::get(i)? { Some(Body::save_get(F, i)?) } else { None }) }
    fn shape(s: &mut Shape) { s.named("shields::on the arm", Body::save_shape); }
}
impl Held {
    pub(crate) fn of(body: Body) -> Held { Held { body, up: 0., aside: 0., took: -1. } }
    pub(crate) fn whole() -> Held { Held::of(Body::of(F, true, 0)) }
    /// How much of it is left, 0 to 1.
    pub fn left(&self) -> f32 { left(&self.body) }
}
pub fn left(b: &Body) -> f32 { b.left as f32 / plan(F).slots.len() as f32 }

/// The shoulder and the hand of a figure's left arm, as parts, and all the parts of that arm.
fn arm(f: Figure) -> &'static (u16, u16, Vec<u16>) {
    static ARMS: [OnceLock<(u16, u16, Vec<u16>)>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ARMS[f as usize].get_or_init(|| {
        let mut of: Vec<u16> = plan(f).slots.iter().filter(|s| s.zone == Zone::ArmL).map(|s| s.part).collect();
        of.sort_unstable();
        of.dedup();
        let mut at = vec![];
        pose(f, Act::Idle, 0., &mut at);
        // An arm is drawn from the shoulder down.
        let first = of.first().copied().unwrap_or(0);
        let hand = of.iter().copied().max_by(|a, b| { let d = |k: u16| (at[k as usize].at - at[first as usize].at).len(); d(*a).against(&d(*b)) }).unwrap_or(0);
        (first, hand, of)
    })
}
/// The left arm of a figure that stands at 0 is brought up in front of it, as far as `up` says.
pub(crate) fn lift(f: Figure, up: f32, parts: &mut [Part]) {
    let (shoulder, hand, of) = arm(f);
    if up <= 0. || of.is_empty() { return; }
    let from = parts[*shoulder as usize].at;
    let now = (parts[*hand as usize].at - from).norm();
    let to = (now * (1. - up) + V(0.80, 0.52, -0.14).norm() * up).norm();
    let axis = now.cross(to);
    let (s, c) = (axis.len(), now.dot(to));
    if s < 1e-3 { return; }
    let n = axis * (1. / s);
    let of_v = |p: V| p * c + n.cross(p) * s + n * (n.dot(p) * (1. - c));
    for k in of { let q = &mut parts[*k as usize]; *q = Part { at: from + of_v(q.at - from), turn: gem_matter::R(of_v(q.turn.0), of_v(q.turn.1), of_v(q.turn.2)) }; }
}
/// A shield with its middle at `at`, facing `face` and tipped back by `tip`.
fn set(at: V, face: f32, tip: f32, out: &mut Vec<Part>) {
    pose(F, Act::Idle, 0., out);
    let turn = yaw(face).then(pitch(tip));
    for q in out.iter_mut() { *q = Part { at: at + turn.go(q.at - V(0., 0., MIDDLE)), turn: turn.then(q.turn) }; }
}

impl Mob {
    /// Whether what it holds is in front of it now.
    pub fn guards(&self) -> bool { self.shield.as_ref().is_some_and(|h| h.up > UP) }
    /// Whether it would have it there: not asleep, nor while it strikes, reels, stoops or runs.
    fn would_guard(&self, time: f32) -> bool { matches!(self.mode, Mode::Chase | Mode::Idle | Mode::Wander | Mode::Seek) && self.shield.as_ref().is_some_and(|h| time >= h.aside) }
    /// Whether its left arm would hold one.
    pub fn bears(&self) -> bool { !arm(self.figure()).2.is_empty() && (self.body.skin.is_empty() || self.body.share(Zone::ArmL) > HOLDS) }
    /// Where its shield is, in the world, as `stand` says where it is itself.
    pub fn stand_shield(&self, world: &World, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        if self.shield.is_none() { return out.clear(); }
        self.stand_in(world, ahead, out, spare);
        self.fit_shield(world, ahead, out);
    }

    /// Fit a drawn shield and its grip against the doors drawn in the same frame.
    pub fn stand_shield_at_doors(&self, world: &World, ahead: f32, doors: &dyn Fn(usize) -> crate::doors::DoorPose, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        if self.shield.is_none() { return out.clear(); }
        self.stand_at_doors(world, ahead, doors, out, spare);
        self.fit_shield_doors(world, ahead, Some(doors), out);
    }

    /// Set the shield onto a creature pose already fitted to the room.
    pub(crate) fn fit_shield(&self, world: &World, ahead: f32, out: &mut Vec<Part>) {
        self.fit_shield_doors(world, ahead, None, out);
    }

    /// The shield from the same accepted movement as the displayed body.
    pub fn stand_shield_drawn(&self, world: &World, drawn: crate::DrawnMob<'_>, doors: &dyn Fn(usize) -> crate::doors::DoorPose, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        if self.shield.is_none() { return out.clear(); }
        if drawn.fitted_parts(true, out) { return; }
        self.stand_drawn(world, drawn, doors, out, spare);
        self.fit_shield_at(world, drawn.at.2, Some(doors), out);
    }

    fn fit_shield_doors(&self, world: &World, ahead: f32, doors: Option<&dyn Fn(usize) -> crate::doors::DoorPose>, out: &mut Vec<Part>) {
        self.fit_shield_at(world, self.pose_root(&world.floor, ahead).2, doors, out);
    }

    pub(crate) fn shield_hand_part(&self) -> usize { arm(self.figure()).1 as usize }
    pub(crate) fn shield_grip(&self, parts: &[Part]) -> V { parts[self.shield_hand_part()].at }

    fn fit_shield_at(&self, world: &World, z: f32, doors: Option<&dyn Fn(usize) -> crate::doors::DoorPose>, out: &mut Vec<Part>) {
        let Some(h) = &self.shield else { return out.clear() };
        let hand = self.shield_grip(out);
        let face = self.face - SIDE_TURN * (1. - h.up);
        let grip = hand + V(0., 0., z);
        let radius = gem_matter::shields::RADIUS;
        let room = crate::wall_pose::Room::around_world_doors(world, grip, radius + 0.16, doors);
        let center = |turn: gem_matter::R| turn.go(V(0.09, 0., 0.));
        let turn = if !room.near_ball(grip, radius + 0.16) { (face, 0.) } else {
            // Turn on the grip. The boards stay in the hand even when the rim gives.
            let meets = |face, tip| {
                let turn = yaw(face).then(pitch(tip));
                let at = grip + center(turn);
                if room.shut_with_floor(at, 0.1) { return 13; }
                (0..12).filter(|k| {
                    let (s, c) = (*k as f32 * std::f32::consts::TAU / 12.).sine_cosine();
                    room.shut_with_floor(at + turn.go(V(0., c * radius, s * radius)), 0.065)
                }).count()
            };
            let mut best = ((face, 0.), meets(face, 0.));
            if best.1 > 0 {
                'fit: for a in SHIELD_GIVES { for (face, tip) in [(face + a, 0.), (face - a, 0.), (face, a), (face, -a)] {
                    let n = meets(face, tip);
                    if n < best.1 { best = ((face, tip), n); }
                    if n == 0 { break 'fit; }
                } }
            }
            best.0
        };
        set(hand + center(yaw(turn.0).then(pitch(turn.1))), turn.0, turn.1, out);
    }
}
impl crate::gear::Gear {
    pub fn shield_in(&self, hand: Hand) -> Option<&Body> {
        match hand { Hand::Left => self.shield.as_ref(), Hand::Right => self.shield_right.as_ref() }
    }

    fn shield_body(&mut self, hand: Hand) -> &mut Option<Body> {
        match hand { Hand::Left => &mut self.shield, Hand::Right => &mut self.shield_right }
    }

    pub fn shield_raise(&self, hand: Hand) -> f32 {
        match hand { Hand::Left => self.raise, Hand::Right => self.raise_right }
    }

    pub(crate) fn shield_raise_mut(&mut self, hand: Hand) -> &mut f32 {
        match hand { Hand::Left => &mut self.raise, Hand::Right => &mut self.raise_right }
    }
}

impl Player {
    /// Whether this hand can hold up the shield assigned to it.
    pub fn shield_free(&self, hand: Hand) -> bool {
        (self.shield_selected(hand) && !self.shield_lowered(hand) || hand == Hand::Left && self.held_clear(hand))
            && (hand != self.lamp_hand() || !self.lamp_up) && self.arms.draw == 0.
            && !(self.arms.heavy() && self.act == crate::state::Act::Attack)
            && (!self.has_two_handed_weapon() || self.rests_two_handed_weapon())
    }

    pub fn guards_with(&self, hand: Hand) -> bool {
        self.gear.shield_in(hand).is_some() && self.gear.shield_raise(hand) >= 1. && self.arms.draw == 0.
            && !matches!(self.act, crate::state::Act::Attack | crate::state::Act::Dead)
            && (!self.has_two_handed_weapon() || self.rests_two_handed_weapon())
    }

    pub fn guards(&self) -> bool { Hand::ALL.into_iter().any(|side| self.guards_with(side)) }
}

/// A shield's places near the line through `eye` along `dir`, no further along it than `far`: how many there are, and how many
/// of them are still filled.
fn on_line(b: &Body, parts: &[Part], eye: V, dir: V, far: f32) -> (u32, u32) {
    plan(F).slots.iter().zip(&b.skin).filter(|(s, _)| {
        let d = parts[s.part as usize].put(s.at) - eye;
        let k = d.dot(dir);
        k > 0. && k < far && d.dot(d) - k * k < LINE * LINE
    }).fold((0, 0), |n, (_, s)| (n.0 + 1, n.1 + s.held as u32))
}

impl World {
    /// Whether one who comes down here with this armour has a shield as well. By the floor's own numbers, and no dice.
    pub(crate) fn dealt_shield(&self, clad: bool, x: f32, y: f32) -> Option<Held> { (clad && (x as u32 * 5 + y as u32 * 3).wrapping_add(self.seed).is_multiple_of(DEALT)).then(Held::whole) }

    /// A blow lands on a shield that stands as `sim.pose` says. None if it finds no boards where it goes: over it, under it,
    /// beside it or through a hole. Otherwise whether that was the end of the shield.
    fn meets_shield(&mut self, b: &mut Body, cut: Cut, line: (V, V, f32), worth: f32, whose: Option<crate::map::MobKind>) -> Option<bool> {
        let (eye, dir, far) = line;
        let (all, held) = on_line(b, &self.sim.pose, eye, dir, far);
        if all < LEAST || (held as f32) < all as f32 * HOLE { return None; }
        Some(self.bites_shield(b, cut, eye + dir * far, dir, worth, whose))
    }

    /// The moving grain has already met a board while it was still held.
    pub(crate) fn shield_met(&mut self, m: &mut Mob, damage: i32, cut: Cut, at: V, way: V) {
        let mut pose = std::mem::take(&mut self.sim.pose);
        let mut spare = std::mem::take(&mut self.sim.spare);
        m.stand_shield(self, 1., &mut pose, &mut spare);
        (self.sim.pose, self.sim.spare) = (pose, spare);
        let Some(mut held) = m.shield.take() else { return };
        if !self.bites_shield(&mut held.body, cut, at, way, damage as f32, Some(m.kind)) {
            held.took = self.time;
            m.shield = Some(held);
        }
    }

    fn bites_shield(&mut self, b: &mut Body, cut: Cut, at: V, dir: V, worth: f32, whose: Option<crate::map::MobKind>) -> bool {
        let whole = plan(F).slots.len() as f32;
        let share = worth * BITE * whole / b.left.max(1) as f32;
        let flat = V(dir.0, dir.1, 0.).norm();
        let blow = Blow { share: share.smaller(0.999), cut, push: (flat.0, flat.1), at, iron: false, built: true, apart: false, weight: 0, who: None };
        let ring = crate::bulk::Bulk::of_figure(F, Some(b));
        self.carve(F, b, &blow, |_| false);
        let ends = share >= 1. || left(b) < STANDS;
        // What is left is no shield: it goes every way at once.
        if ends { self.carve(F, b, &Blow { share: 1., ..blow }, |_| true); }
        if let Some(r) = ring { self.rung.tell(if ends { Ev::Splits } else { Ev::Blocked }, at.0, at.1, r); }
        self.events.push(Event { kind: if ends { Ev::Splits } else { Ev::Blocked }, x: at.0, y: at.1, h: at.2, n: left(b), mob: whose, ..Default::default() });
        self.noise(at.0, at.1, crate::tuning::noise::HIT, false);
        ends
    }

    /// Something is about to hit the player from (fx, fy). Whether what they hold in front has stopped all of it.
    pub(crate) fn shielded(&mut self, s: &Strike, fx: f32, fy: f32) -> bool {
        let p = &self.player;
        if !p.guards() || (fx - p.x).hypotenuse(fy - p.y) < 0.3 { return false; }
        let side = if (fy - p.y) * p.face.cosine() - (fx - p.x) * p.face.sine() > 0. { Hand::Right } else { Hand::Left };
        [side, side.other()].into_iter().any(|hand| self.player.guards_with(hand) && self.shielded_on(s, fx, fy, hand))
    }

    fn shielded_on(&mut self, s: &Strike, fx: f32, fy: f32, hand: Hand) -> bool {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let Some(mut b) = self.player.gear.shield_body(hand).take() else { return false };
        let eye = V(fx, fy, s.h);
        let to = V(x, y, s.h) - eye;
        let (dir, far) = (to.norm(), to.len());
        // What cuts comes down aslant, now from one side and now from the other.
        let slant = if b.left % 2 == 0 { 0.5f32 } else { -0.5 };
        let cut = if s.force.point > s.force.edge { Cut::Ball { eye, dir } } else { Cut::Blade { eye, normal: V(-dir.1 * slant.sine(), dir.0 * slant.sine(), slant.cosine()) } };
        let mut to = std::mem::take(&mut self.sim.pose);
        let (c, n) = (face.cosine(), face.sine());
        let side = if hand == Hand::Left { 0.10 } else { -0.10 };
        set(V(x + c * 0.42 + n * side, y + n * 0.42 - c * side, 1.02), face, 0., &mut to);
        self.sim.pose = to;
        // What it meets there may be the end of the weapon: see `weapon_gives`.
        let edge = self.sim.edge.replace((1., 0.));
        let first = self.events.len();
        let met = self.meets_shield(&mut b, cut, (eye, dir, far), YOURS, None);
        let seat = self.seated() as u64;
        if let Some(e) = self.events[first..].iter_mut().find(|e| e.kind == Ev::Blocked) {
            e.cells = (seat << 2) | (1 + hand.index() as u64);
        }
        self.sim.rung = std::mem::replace(&mut self.sim.edge, edge).map_or(0., |e| e.1);
        let ends = met == Some(true);
        if ends { self.clear_support(hand); self.say("The shield comes apart on your arm."); } else { *self.player.gear.shield_body(hand) = Some(b); }
        if met.is_none() { return false; }
        if self.player.weapon == crate::Weapon::Greatsword { self.player.gear.crossguard(); }
        self.player.arms.counter = self.time + crate::tuning::arms::RECOVER;
        // Nothing hits twice in the same moment.
        self.player.safe_until = self.player.safe_until.larger(self.time + SPARES);
        true
    }
    /// The player, or something else, is about to hit `m` along `angle`. What gets past what it holds in front: None if nothing.
    pub(crate) fn fended(&mut self, m: &mut Mob, damage: i32, angle: f32, cut: Cut) -> Option<(i32, Cut)> {
        if !m.guards() { return Some((damage, cut)); }
        // The shield is in front of the body. Test the incoming line of aim there,
        // before the edge follows the grain it found on the far side.
        let line = if self.sim.touch.is_some() && matches!(cut, Cut::Blade { .. }) { self.aimed_at(angle, false, m.z) } else { cut };
        let (eye, dir) = match line {
            // Thrown aside, and whoever is behind it is thrown back as anybody is.
            Cut::None => { if damage == 0 && angle_gap(angle + PI, m.face) < FRONT { self.drives_aside(m, ASIDE); } return Some((damage, cut)); }
            Cut::Ball { eye, dir } => (eye, dir),
            // The middle of the swing, in the plane it goes through.
            Cut::Blade { eye, normal } => { let (s, c) = angle.sine_cosine(); (eye, V(c, s, if normal.2.abs() > 0.05 { -(normal.0 * c + normal.1 * s) / normal.2 } else { 0. }).norm()) }
        };
        let far = (m.x - eye.0).hypotenuse(m.y - eye.1) / dir.0.hypotenuse(dir.1).larger(0.1);
        let mut h = m.shield.take()?;
        m.shield = Some(h.clone());
        let mut to = std::mem::take(&mut self.sim.pose);
        let mut spare = std::mem::take(&mut self.sim.spare);
        m.stand_shield(self, 1., &mut to, &mut spare);
        self.sim.spare = spare;
        self.sim.pose = to;
        let met = self.meets_shield(&mut h.body, line, (eye, dir, far), damage as f32, Some(m.kind));
        match met {
            None => Some((damage, cut)),
            Some(true) => { m.shield = None; None }
            Some(false) => {
                h.took = self.time;
                m.shield = Some(h);
                // An axe does not only cut.
                if damage >= HEAVY && matches!(cut, Cut::Blade { .. }) { self.drives_aside(m, REELS); }
                None
            }
        }
    }
    /// The boot has already found a retained board along its path.
    pub(crate) fn shield_kicked(&mut self, m: &mut Mob, grain: usize, damage: i32, cut: Cut, at: V, way: V, lit: bool) {
        if damage > 0 { self.shield_met(m, damage, cut, at, way); }
        if lit && let Some(h) = &mut m.shield && h.body.skin.get(grain).is_some_and(|s| s.held && s.stuff.row().tinder > 0.) {
            h.body.light(grain);
        }
        self.drives_aside(m, ASIDE);
    }

    fn drives_aside(&mut self, m: &mut Mob, secs: f32) { let t = self.time; if let Some(h) = &mut m.shield { (h.aside, h.up) = (t + secs, 0.); } }
    /// Fire that comes with a blow goes to what stopped it. Says whether anything did.
    pub(crate) fn shield_catches(&mut self, m: &mut Mob) -> bool {
        let time = self.time;
        let Some(h) = m.shield.as_mut().filter(|h| h.took == time) else { return false };
        let mut n = 0;
        // Round where it is already chipped.
        for (i, near) in plan(F).near.iter().enumerate() {
            let s = h.body.skin[i];
            if n < 30 && s.held && s.heat <= 200 && s.stuff.row().tinder > 0. && near.iter().any(|j| h.body.skin.get(*j as usize).is_some_and(|o| !o.held)) { h.body.light(i); n += 1; }
        }
        true
    }

    // ------------------------------------------------------------ up and down, and burning
    pub(crate) fn shields_step(&mut self) {
        // A gun wants both hands until it is loaded again.
        for hand in Hand::ALL {
            let g = &self.player;
            let up = g.gear.shield_in(hand).is_some() && g.shield_free(hand) && !(self.time < g.gear.loads_until && g.weapon.info().balls > 0);
            let raised = self.player.gear.shield_raise_mut(hand);
            *raised = if up { (*raised + DT / RAISES).smaller(1.) } else { 0. };
            if self.player.gear.shield_in(hand).is_some_and(|b| b.hot > 0) {
                let mut b = self.player.gear.shield_body(hand).take().expect("just seen");
                let mut at = std::mem::take(&mut self.sim.pose);
                set(V(self.player.x, self.player.y, 1.), self.player.face, 0., &mut at);
                if self.burns_shield(&mut b, &at, (self.player.x, self.player.y)) {
                    *self.player.gear.shield_body(hand) = Some(b);
                } else { self.clear_support(hand); self.say("What is left of the shield is not worth holding."); }
                self.sim.pose = at;
            }
        }
        if !self.party_leads() { return; }
        if self.mobs.iter().all(|m| m.shield.is_none()) { return; }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.shield.is_some()) {
            if m.mode == Mode::Dead || m.gone || !m.bears() { self.lets_fall(m); continue; }
            let to = if m.would_guard(self.time) { 1. } else { 0. };
            let Some(mut h) = m.shield.take() else { continue };
            h.up += (to - h.up).clamp(-DT / RAISES, DT / RAISES);
            let burns = h.body.hot > 0;
            m.shield = Some(h);
            if !burns { continue; }
            let mut at = std::mem::take(&mut self.sim.pose);
            let mut spare = std::mem::take(&mut self.sim.spare);
            m.stand_shield(self, 1., &mut at, &mut spare);
            self.sim.spare = spare;
            if let Some(mut h) = m.shield.take() && self.burns_shield(&mut h.body, &at, (m.x, m.y)) { m.shield = Some(h); }
            self.sim.pose = at;
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// One that is alight, as bodies are. Says whether it is still a shield.
    fn burns_shield(&mut self, b: &mut Body, at: &[Part], who: (f32, f32)) -> bool {
        if self.doused_at(who.0, who.1) { b.douse(); return true; }
        if self.sim.beat.is_multiple_of(6) { self.catch(plan(F), b); }
        let to = self.within(who.0, who.1);
        if self.sim.beat.is_multiple_of(24) { self.come_down(F, b, at, to); }
        if left(b) >= STANDS { return true; }
        let ends = Blow { share: 1., cut: Cut::Ball { eye: V(who.0, who.1, 1.), dir: V(0., 0., 1.) }, push: (0., 0.), at: V(to.0, to.1, 1.), iron: false, built: true, apart: false, weight: 0, who: None };
        // `carve` goes by the world's own pose.
        self.sim.pose.clear();
        self.sim.pose.extend_from_slice(at);
        self.carve(F, b, &ends, |_| true);
        self.emit(Ev::Splits, to.0, to.1, 0.);
        false
    }

    // ------------------------------------------------------------ from hand to hand
    /// The hand that held it is gone, or will not hold.
    fn lets_fall(&mut self, m: &mut Mob) {
        let Some(h) = m.shield.take() else { return };
        let (x, y) = self.within(m.x + (m.face - 0.9).cosine() * 0.5, m.y + (m.face - 0.9).sine() * 0.5);
        self.events.push(Event { kind: Ev::Disarm, x, y, h: 0.9, n: 1., cells: h.body.left as u64, mob: None });
        self.lay_suit(F, h.body, (x, y), m.face, 0.);
    }
    /// The nearest one on the floor within reach of a walk.
    fn shield_near(&self, x: f32, y: f32) -> Option<(usize, f32)> {
        self.lost.iter().enumerate().filter(|(_, l)| l.figure == F && l.rests && l.body.hot == 0).map(|(i, l)| (i, (l.at.0 - x).hypotenuse(l.at.1 - y))).filter(|(_, d)| *d < FETCHES).min_by(|a, b| a.1.against(&b.1))
    }
    /// It has a left hand and nothing in it, and there is a shield. Says whether it is about that.
    pub(crate) fn shield_errand(&mut self, m: &mut Mob, d: f32, speed: f32) -> bool {
        if m.shield.is_some() || m.ground_support() < crate::tuning::minds::CRAWLS || d <= BONE_CLAWS + 0.3 || m.blind() || self.lost.iter().all(|l| l.figure != F) { return false; }
        if !gem_matter::anatomy(m.figure()).organs.iter().any(|o| o.can == Can::Strike) || !m.bears() { return false; }
        let Some((i, far)) = self.shield_near(m.x, m.y) else { return false };
        let to = (self.lost[i].at.0, self.lost[i].at.1);
        if far < PICKS_UP {
            if self.turn_toward(m, (to.1 - m.y).arctangent2(to.0 - m.x)) { m.wits.wants = None; m.set(Mode::Kneel); }
            return true;
        }
        if !crate::mobs::open_line(&self.floor, m.feet_at(), to, 0.3, &self.sim.walk) { return false; }
        self.go(m, to, speed, 0.3);
        true
    }
    /// Down on its knees by one, with nothing else it came for. Says whether it has it.
    pub(crate) fn takes_shield(&mut self, m: &mut Mob) -> bool {
        if m.shield.is_some() || m.ground_support() < crate::tuning::minds::CRAWLS || m.wits.wants.is_some() || !m.bears() || m.disarmed() && self.mislaid(m).is_some_and(|(_, far)| far < PICKS_UP + 0.3) { return false; }
        let Some((i, _)) = self.shield_near(m.x, m.y).filter(|(_, far)| *far < PICKS_UP + 0.3) else { return false };
        let l = self.lost.swap_remove(i);
        self.events.push(Event { kind: Ev::Rearm, x: m.x, y: m.y, h: m.h + 0.8, n: 1., cells: l.body.left as u64, mob: Some(m.kind) });
        m.shield = Some(Held::of(l.body));
        true
    }
    /// What Use says of one on the floor, if it is any better than what the player has.
    pub(crate) fn offers_shield(&self, l: &crate::lost::Lost) -> Option<&'static str> {
        if l.figure != F || !l.rests { return None; }
        if self.player.gear.shield.is_some() && self.player.gear.shield_right.is_none() { return Some("Take a second shield"); }
        match &self.player.gear.shield { None => Some("Take up the shield"), Some(b) if l.body.left > b.left + plan(F).slots.len() as u32 / 20 => Some("Change your shield for this one"), _ => None }
    }
    pub(crate) fn take_shield(&mut self, id: u32) {
        let Some(k) = self.lost.iter().position(|l| l.id == id) else { return };
        let l = self.lost.swap_remove(k);
        let hand = if self.player.gear.shield.is_some() && self.player.gear.shield_right.is_none() { Hand::Right } else { Hand::Left };
        self.lay_shield_in(hand);
        let (x, y) = (self.player.x, self.player.y);
        self.events.push(Event { kind: Ev::Rearm, x, y, h: 1., n: 1., cells: l.body.left as u64, mob: None });
        self.noise(x, y, crate::tuning::noise::HIT, true);
        *self.player.gear.shield_body(hand) = Some(l.body);
        self.say(if hand == Hand::Right { "Second shield carried. Ready it on the right from the satchel." } else if self.player.lamp_up { "It hangs at your back while the lantern is up. Lower the light and it is in front of you." } else { "It is in front of you while the lantern is down." });
    }
    /// It lies where it is put. Says whether there was one.
    pub(crate) fn lay_shield(&mut self) -> bool {
        self.lay_shield_in(Hand::Left) || self.lay_shield_in(Hand::Right)
    }

    pub(crate) fn lay_shield_in(&mut self, hand: Hand) -> bool {
        let selected = self.player.shield_selected(hand);
        let Some(b) = self.player.gear.shield_body(hand).take() else { return false };
        *self.player.gear.shield_raise_mut(hand) = 0.;
        if selected { self.clear_support(hand); }
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let at = self.within(x + a.cosine() * 0.6, y + a.sine() * 0.6);
        self.lay_suit(F, b, at, a + PI, 0.);
        self.noise(x, y, crate::tuning::noise::HIT, true);
        true
    }
    pub(crate) fn audit_shields(&self) -> Result<(), String> {
        let ok = |b: &Body, whose: &str| { let n = b.skin.iter().filter(|s| s.held).count() as u32; if b.skin.len() != plan(F).slots.len() || n != b.left || n == 0 { Err(format!("{whose} shield holds {n} of {}, says {}", b.skin.len(), b.left)) } else { Ok(()) } };
        for m in &self.mobs { if let Some(h) = &m.shield { ok(&h.body, "a creature's")?; if !(0. ..=1.).contains(&h.up) { return Err(format!("a shield {} up", h.up)); } } }
        for hand in Hand::ALL {
            if let Some(b) = self.player.gear.shield_in(hand) { ok(b, "the player's")?; }
        }
        Ok(())
    }
}

/// The player's own arm and what is on it: a finer figure of the same thing, so every place in it is as the nearest one in
/// the shield itself. For whoever draws it; `rev` as for any body.
pub fn hand(g: &crate::gear::Gear, rev: u32) -> Body { hand_in(g, Hand::Left, rev) }

pub fn hand_in(g: &crate::gear::Gear, side: Hand, rev: u32) -> Body {
    static NEAREST: OnceLock<Vec<u16>> = OnceLock::new();
    let (f, p) = (Figure::ArmShield, plan(Figure::ArmShield));
    let mut b = crate::gear::hand(f, None, g, rev);
    let Some(own) = g.shield_in(side) else { return b };
    let near = NEAREST.get_or_init(|| {
        let (mut fine, mut coarse) = (vec![], vec![]);
        pose(f, Act::Idle, 0., &mut fine);
        pose(F, Act::Idle, 0., &mut coarse);
        let spots: Vec<V> = plan(F).slots.iter().map(|s| coarse[s.part as usize].put(s.at)).collect();
        p.slots.iter().map(|s| {
            if s.zone != Zone::Held { return gem_matter::NONE; }
            let at = gem_matter::shields::on_the_floor(fine[s.part as usize].put(s.at));
            (0..spots.len()).min_by(|a, b| (spots[*a] - at).len().against(&(spots[*b] - at).len())).filter(|i| (spots[*i] - at).len() < 0.09).map_or(gem_matter::NONE, |i| i as u16)
        }).collect()
    });
    for (i, k) in near.iter().enumerate().filter(|(_, k)| **k != gem_matter::NONE) {
        let s = own.skin[*k as usize];
        if !s.held { b.drop(&p.slots[i], i); } else if s.heat > gem_matter::bank::ALIGHT && p.slots[i].stuff == Stuff::Wood { b.light(i); }
    }
    b
}

/// The places still filled, four to a letter; and back. Whatever is not one of these is no shield.
pub(crate) fn to_text(b: Option<&Body>) -> String {
    b.map_or("none".into(), |b| b.skin.chunks(4).map(|c| char::from_digit(c.iter().enumerate().fold(0, |n, (i, s)| n | (s.held as u32) << i), 16).expect("four bits")).collect())
}
pub(crate) fn from_text(s: &str) -> Option<Body> {
    let mut b = Body::of(F, true, 0);
    if s.len() != b.skin.len().div_ceil(4) { return None; }
    let bits: Vec<u32> = s.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
    for (i, slot) in plan(F).slots.iter().enumerate() { if bits[i / 4] >> (i % 4) & 1 == 0 { b.drop(slot, i); } }
    (left(&b) >= STANDS).then_some(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Biome;
    use crate::wall_pose::Room;
    use crate::wounds::{Ail, Bites};

    /// What flies at whoever holds one up stays on the boards, and so does what it would have done to them.
    #[test]
    fn nothing_burns_through_what_it_did_not_get_past() {
        let burnt = |a: f32| {
            let mut w = World::lab(3);
            w.set_bites(Bites::Full);
            w.lab_shield(None);
            (w.player.lamp_up, w.player.gear.raise) = (false, 1.);
            // The lab lets nobody be hurt as it begins.
            w.player.safe_until = 0.;
            let (x, y, face) = (w.player.x, w.player.y, w.player.face + a);
            w.struck_and("a splash", x + face.cosine(), y + face.sine(), Strike::SPLASH, Ail::Burn, 0.5);
            w.player.wounds.of(Ail::Burn)
        };
        assert_eq!(burnt(0.), 0.);
        assert!(burnt(PI) > 0.);
    }
    #[test]
    fn shield_block_names_the_companion_and_their_intercepting_hand() {
        let mut world = World::lab(5);
        let seat = world.joins(crate::Delver::Robber).unwrap();
        world.by(seat, |w| {
            let hand = Hand::Right;
            w.lab_shield(None);
            assert!(w.ready_shield_in(hand).is_empty());
            *w.player.gear.shield_raise_mut(hand) = 1.;
            w.player.face = 0.;
            let (x, y) = (w.player.x, w.player.y);
            assert!(w.shielded(&Strike::SCYTHE, x + 1., y));
        });
        assert_eq!(world.seated(), 0);
        assert!(world.events.iter().any(|e| e.shield_block() == Some((seat, Hand::Right))));
    }

    #[test]
    fn a_guarded_shove_meets_the_carried_shield_before_the_guard() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.floor.rooms[0].biome = Biome::Ember;
        w.lab_leaf(9., 7.);
        let d = &mut w.floor.doors[0];
        (d.barred, d.open) = (false, 0.6);
        let (cx, cy) = d.center();
        let mut door = vec![];
        let f = crate::doors::hang_at(&w.floor, &w.floor.doors[0], 0.6, &mut door);
        let edge = |f: Figure, part: &[Part], body: Option<&Body>, side: f32| {
            let p = plan(f);
            p.slots.iter().enumerate().filter(|(i, _)| body.is_none_or(|b| b.skin[*i].held)).map(|(_, s)| {
                let part = &part[s.part as usize];
                let wide = p.grain * s.big * crate::wall_pose::breadth(part) * crate::tuning::wall_pose::SKIN;
                side * part.put(s.at).0 + wide
            }).fold(f32::NEG_INFINITY, Alike::larger)
        };
        let left = -edge(f, &door, None, -1.);
        w.equip(crate::Weapon::Sword);
        w.lab_shield(None);
        assert!(w.player.guards());

        let id = w.lab_guard(cx - 2., cy + 2.5, false);
        w.lab_shield(Some(id));
        let mut m = w.mobs.pop().unwrap();
        m.strip(&[Zone::Held]);
        m.set(Mode::Idle);
        m.since = 1.;
        m.reel(1.);
        let north = -std::f32::consts::FRAC_PI_2;
        let by = V(north.cosine() * SHOVES, north.sine() * SHOVES, 0.);
        let room = Room::around_world(&w, V(cx - 0.5, cy + 1.8, 1.), 3.);
        let (mut body, mut shield, mut spare) = (vec![], vec![], Default::default());
        let mut contact = None;
        'poses: for face in [-0.5, -0.25, 0., 0.25, 0.5] {
            let (x, y) = (cx - 2., cy + 3.);
            (m.x, m.y, m.px, m.py, m.face) = (x, y, x, y, face);
            m.stand(1., &mut body, &mut spare);
            let shoulder = edge(m.figure(), &body, Some(&m.body), 1.) - x;
            for gap in [0.025, 0.05, 0.075, 0.01] {
                let x = left - shoulder - gap;
                for n in 0..23 {
                    let y = cy + 2.15 + n as f32 * 0.055;
                    (m.x, m.y, m.px, m.py) = (x, y, x, y);
                    let base = V(0., 0., w.floor.ground_at(x, y));
                    m.stand_in(&w, 1., &mut body, &mut spare);
                    if room.pushed_body(m.figure(), &m.body, &body, base, by).0 < 1. { continue; }
                    m.stand_shield(&w, 1., &mut shield, &mut spare);
                    let clear = room.pushed_body(F, &m.shield.as_ref().unwrap().body, &shield, base, by).0;
                    if !(0.03..0.9).contains(&clear) { continue; }
                    let mut bare = m.clone();
                    bare.shield = None;
                    bare.stand_in(&w, 1., &mut body, &mut spare);
                    if room.pushed_body(bare.figure(), &bare.body, &body, base, by).0 == 1. { contact = Some(clear); break 'poses; }
                }
            }
        }
        let contact = contact.expect("the shield can meet the parked leaf before the body does");
        let (start, timer, hp) = (m.y, m.timer, m.hp);
        let held = m.shield.as_ref().unwrap().clone();
        let mut bare = m.clone();
        bare.shield = None;
        w.shield_shoves(&mut bare, north, SHOVES);
        assert!((bare.y - (start + by.1)).abs() < 0.01, "the body alone gets through the lane, at {}", bare.y);

        w.shield_shoves(&mut m, north, SHOVES);
        assert!(m.y < start && m.y >= start + by.1 * contact - 0.01, "the shield stops the shove at {}", m.y);
        assert_eq!((m.timer, bare.timer), (timer + SHOVES_FOR, timer + SHOVES_FOR));
        assert_eq!((m.hp, bare.hp), (hp, hp));
        let now = m.shield.as_ref().unwrap();
        assert_eq!((now.up, now.aside, now.took, now.body.left, now.body.rev), (held.up, held.aside, held.took, held.body.left, held.body.rev));
        assert_eq!(now.body.skin.len(), held.body.skin.len());
        assert!(now.body.skin.iter().zip(&held.body.skin).all(|(a, b)| a.held == b.held && a.stuff == b.stuff));
    }
}

impl World {
    /// Set the same shield across a lane on a short timber support. Like any dropped shield, either side can pick it up.
    pub(crate) fn stand_guard(&mut self) {
        use crate::tuning::arms::BRACE;
        let p = &self.player;
        let (x, y, a) = (p.x, p.y, p.face);
        if p.gear.shield.is_none() {
            if let Some((i, d)) = self.shield_near(x, y) && d < crate::tuning::USE_REACH && crate::nav::clear(&self.floor, x, y, self.lost[i].at.0, self.lost[i].at.1, false) {
                return self.take_shield(self.lost[i].id);
            }
            return self.say("No shield within reach.");
        }
        if p.kits == 0 { return self.say("A plank will hold it upright."); }
        if crate::nav::ray(&self.floor, x, y, a, BRACE) < BRACE { return self.say("Leave room to stand the shield."); }
        let at = V(x + a.cosine(), y + a.sine(), crate::tuning::traps::DART_H);
        let b = p.gear.shield.as_ref().unwrap();
        let held: Vec<_> = b.skin.iter().enumerate().filter(|(_, s)| s.held).map(|(i, _)| i).collect();
        let mut parts = vec![];
        set(at, a, 0., &mut parts);
        let Some((mut shard, mid)) = crate::shards::Shard::of(F, b, &held, &parts, yaw(a)) else { return self.say("Too little of the shield is left."); };
        shard.rooted = true;
        self.player.kits -= 1;
        let body = self.player.gear.shield.take().unwrap();
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(crate::lost::Lost { id, figure: F, body, parts, at: mid, v: V::default(), spin: V::default(), rests: true, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(shard)), wear: None, limp: None });
        self.noise(at.0, at.1, crate::tuning::noise::HIT, true);
    }
}
