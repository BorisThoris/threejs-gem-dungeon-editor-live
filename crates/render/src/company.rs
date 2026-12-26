//! Whoever else goes down, as the one at this machine sees them: a body like any creature's, what they wear and what is in
//! their hands as bodies of their own, and the flame of their lantern. How they stand is made up here out of what the rules
//! say of them, and nothing of it goes back.

use crate::camera::V3;
use crate::cast::{FAR, Near};
use crate::grains::Grains;
use crate::scene::Shot;
use gem_core::ether::Body;
use gem_core::seen::{self, Shows};
use gem_core::tuning::WALK;
use gem_core::wounds::Ail;
use gem_core::takes::in_grip;
use gem_core::{Act, Player, Weapon, World};
use gem_matter::moves::{self, Grip, Moves};
use gem_matter::{Figure, Part, R, V, plan};

/// Bodies are told apart by number: four for each of them, clear of the creatures', the furniture's and the doors'.
const OTHERS: u32 = 1 << 27;
const CARRY: u32 = 1 << 26;
const ARRIVE: f32 = 0.70;
/// So far they get in one round of two steps, walking and running.
const STRIDE: (f32, f32) = (1.55, 2.9);
/// Nearer than this the eyes are inside them, on the way past in a doorway: nothing of them is drawn, only their light and their shadow.
const WITHIN: f32 = 0.5;

struct One { id: u32, used: bool, arrival: f32, slung: [Option<Slung>; 2], at: (f32, f32), now: Moves, since: f32, weapon: Weapon, shows: Option<Shows>, body: Body, blade: (Figure, Body, Option<(V, R)>) }
struct Slung { weapon: Weapon, wear: (u32, u32), figure: Figure, body: Body }

#[derive(Default)]
pub struct Company { all: Vec<One>, parts: Vec<Part>, /// Newer than any body there was.
    rev: u32, /// Where a lantern burns, whose light reaches how far.
    pub flames: Vec<(V3, f32)>, /// And a blade on fire.
    pub torches: Vec<V3>, /// Whose footprint is where.
    pub feet: Vec<(f32, f32, f32)> }

fn near(a: &mut f32, to: f32, by: f32) { *a += (to - *a).clamp(-by, by); }

impl Company {
    pub fn forget(&mut self) { self.all.clear(); }
    pub fn begin(&mut self) { self.all.retain(|o| o.used); for o in &mut self.all { o.used = false; } self.flames.clear(); self.torches.clear(); self.feet.clear(); }

    /// Whoever sits at `seat`. `s.world` has somebody else seated. `g`: how high they stand.
    pub fn draw(&mut self, seat: u32, w: &World, s: &Shot, g: f32, casts: &mut Near, out: &mut Grains) {
        let (p, who, cam, alpha) = (w.seat(seat as usize), w.who(seat as usize), s.cam, s.alpha);
        let (x, y) = (p.px + (p.x - p.px) * alpha, p.py + (p.y - p.py) * alpha);
        let k = self.all.iter().position(|a| a.id == seat).unwrap_or_else(|| {
            self.all.push(One { id: seat, used: true, arrival: 0., slung: Default::default(), at: (x, y), now: Moves { lamp: if p.lamp_up { 1. } else { 0. }, ..Default::default() }, since: 99., weapon: p.weapon, shows: None, body: Body::default(), blade: (Figure::WSword, Body::default(), None) });
            self.all.len() - 1
        });
        let one = &mut self.all[k];
        one.used = true;
        one.arrival += s.dt;
        let shows = Shows::of(who, p);
        if one.shows != Some(shows) {
            one.body = seen::body(who, p, self.rev);
            one.blade = seen::blade(p, one.body.rev);
            (self.rev, one.shows) = (one.blade.1.rev, Some(shows));
        }
        one.walk((x, y), p, s.dt);
        let far = (x - cam.eye[0]).hypot(y - cam.eye[1]);
        let f = seen::figure(who);
        let turn = |parts: &mut [Part]| { let r = gem_matter::yaw(p.face); for q in parts.iter_mut() { q.at = r.go(q.at) + V(x, y, 0.); q.turn = r.then(q.turn); } };
        let offered = w.hand_out(seat as usize);
        let mut pose = one.now;
        if offered.is_some() { (pose.does, pose.u) = (moves::Does::Carry, 1.); }
        let hands = moves::stand(f, &pose, &mut self.parts);
        turn(&mut self.parts);
        if let Some((i, v)) = plan(f).flame.filter(|_| seen::alight(p)) { let at = self.parts[i as usize].put(v); self.flames.push(([at.0, at.1, at.2 + g], p.sees)); }
        self.feet.push((x, y, g));
        let id = OTHERS | seat << 2;
        if far < FAR { casts.note(id, f, &one.body, &self.parts, g, true); }
        if far < WITHIN && p.act != Act::Dead || !cam.sees([x, y, g + 0.9], 2.) && far > 3. { return; }
        out.sick = p.ill;
        let flash = if p.act == Act::Hurt && p.act_t < 0.12 { 0.3 } else { 0. };
        let coming = if s.still { 1. } else { (one.arrival / ARRIVE).clamp(0., 1.) };
        let trim = |out: &mut Grains| { if coming < 1. { out.trim(g + coming * 2.03); } };
        out.body(id, f, &one.body, g, flash, (1. - coming) * 0.38, |parts, _| std::mem::swap(parts, &mut self.parts));
        trim(out);
        if coming < 1. {
            let h = coming * 2.03;
            for k in 0..28 {
                let t = k as f32 * 2.4 + one.arrival * 11.;
                let r = 0.54 - coming * 0.10;
                let rise = (((k % 7) as f32 - 3.) * 0.074 + h).max(0.02);
                let at = V(x + t.cos() * r, y + t.sin() * r, g + rise);
                out.live.push(crate::grains::dot(at, 0.034, 0, [93, 231, 207], 1, V(0., 0., 1.), 0, 0));
            }
        }
        if p.act != Act::Dead {
            let bob = (one.now.foot * std::f32::consts::TAU * 2.).cos() * one.now.pace * 0.017;
            if p.wears_satchel() {
                let size = gem_matter::scale(f);
                let at = V(-0.26, 0., 0.82 + bob) * size;
                let size = size * 0.83;
                out.body(0, Figure::WornSatchel, &Body::default(), g, flash, 0., |parts, _| {
                    let mut rest = Vec::new();
                    gem_matter::pose(Figure::WornSatchel, gem_matter::Act::Idle, 0., &mut rest);
                    parts.clear();
                    parts.extend(rest.into_iter().map(|q| Part { at: at + q.at * size, turn: R(q.turn.0 * size, q.turn.1 * size, q.turn.2 * size) }));
                    turn(parts);
                });
                trim(out);
            }
            for (slot, (w, cached)) in p.slung_arms().into_iter().zip(&mut one.slung).enumerate() {
                let Some(w) = w else { *cached = None; continue };
                let wear = (p.gear.nicked(w), p.gear.look_of(w));
                if cached.as_ref().is_none_or(|a| a.weapon != w || a.wear != wear) {
                    let (figure, body, _) = seen::blade_for(p, w, self.rev);
                    self.rev = body.rev;
                    *cached = Some(Slung { weapon: w, wear, figure, body });
                }
                let arm = cached.as_ref().unwrap();
                let (at, direction) = if slot == 0 { (V(-0.10, 0.32, 0.82), V(-0.20, 0.04, -1.)) }
                    else { (V(-0.46, -0.23, 1.36), V(0., 0.64, -1.)) };
                let grip = Grip { at: at + V(0., 0., bob), turn: gem_matter::aim(direction, V(-1., 0., 0.)) };
                out.body(CARRY | seat << 2 | slot as u32, arm.figure, &arm.body, g, flash, 0., |parts, _| {
                    moves::hold(arm.figure, &grip, parts);
                    turn(parts);
                });
                trim(out);
            }
        }
        if let Some((f, b)) = p.gear.plates.as_ref().filter(|(f, _)| *f == Figure::Ironhand) {
            moves::clad(seen::figure(who), &one.now, &mut self.parts);
            turn(&mut self.parts);
            out.body(id | 1, *f, b, g, flash, 0., |parts, _| std::mem::swap(parts, &mut self.parts));
            trim(out);
        }
        if let Some(item) = offered {
            let figure = gem_core::lying::look(item as usize, &w.lore.tint);
            out.body(0, figure, &Body::default(), g, 0., 0., |parts, _| {
                gem_core::lying::posed(figure, hands[1].at + V(0.10, 0., 0.12), R::ID, parts);
                turn(parts);
            });
            trim(out);
            return;
        }
        let (arm, blade, held) = &one.blade;
        match held {
            Some(way) => self.parts = in_grip(*arm, *way, hands[1].at, hands[1].turn, 1.),
            None => moves::hold(*arm, &hands[1], &mut self.parts),
        }
        turn(&mut self.parts);
        let iron = p.gear.info(p.weapon).balls == 0;
        let lit = p.blade_lit_until > w.time && iron;
        if lit { let tip = tip(&hands[1], p.face); self.torches.push([x + tip.0, y + tip.1, g + tip.2]); }
        out.hot = if iron { p.blade_heat(w.time) } else { 0. };
        out.body(id | 2, *arm, blade, g, 0., if lit { 0.35 } else { 0. }, |parts, _| std::mem::swap(parts, &mut self.parts));
        trim(out);
    }
}
fn tip(g: &Grip, face: f32) -> V { gem_matter::yaw(face).go(g.at + g.turn.2 * 0.6) }

impl One {
    /// Legs go by the ground they cover, so no foot slides; the rest eases from what it was to what it is to be.
    fn walk(&mut self, at: (f32, f32), p: &Player, dt: f32) {
        let went = (at.0 - self.at.0).hypot(at.1 - self.at.1);
        self.at = at;
        // Whoever was set down somewhere else did not walk there.
        let went = if went > 1.5 { 0. } else { went };
        let fast = p.vx.hypot(p.vy);
        let pace = if went <= 0. || p.act == Act::Dead { 0. } else if p.sprinting { 2. } else { (fast / WALK).clamp(0.35, 1.) };
        near(&mut self.now.pace, pace, dt * 7.);
        let stride = STRIDE.0 + (STRIDE.1 - STRIDE.0) * (self.now.pace - 1.).clamp(0., 1.);
        self.now.foot = (self.now.foot + went / stride).rem_euclid(1.);
        self.now.breath = (self.now.breath + dt / 3.).rem_euclid(1.);
        near(&mut self.now.lamp, if p.lamp_up { p.raise.clamp(0.12, 1.) } else { 0. }, dt * 5.);
        (self.now.limp, self.now.arm) = (p.wounds.of(Ail::Leg), p.wounds.of(Ail::Arm));
        self.since += dt;
        if self.weapon != p.weapon { (self.weapon, self.since) = (p.weapon, 99.); }
        if p.act == Act::Attack { self.since = p.act_t; }
        self.now.gun = p.gear.info(p.weapon).balls > 0;
        (self.now.does, self.now.u) = seen::does(p, self.since);
    }
}
