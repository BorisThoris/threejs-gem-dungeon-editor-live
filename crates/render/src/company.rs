//! Whoever else goes down, as the one at this machine sees them: a body like any creature's, what they wear and what is in
//! their hands as bodies of their own, and the flame of their lantern. How they stand is made up here out of what the rules
//! say of them, and nothing of it goes back.

use crate::camera::V3;
use crate::cast::{FAR, Near};
use crate::grains::Grains;
use crate::scene::{ReadyShaft, Shot, laid_weapon::Transfer};
use gem_core::ether::Body;
use gem_core::seen::{self, Shows};
use gem_core::tuning::WALK;
use gem_core::wounds::Ail;
use gem_core::wield::{DrawFrom, Hand, Support};
use gem_core::takes::in_grip;
use gem_core::{Act, Player, Weapon, World};
use gem_matter::moves::{self, Grip, Moves};
use gem_matter::{Figure, Part, R, V, Zone, plan};

mod arms;
mod crossbow;
mod draw;
mod dual;
mod item;
mod melee;
mod support;

/// Bodies are told apart by number, clear of the creatures', the furniture's and the doors'.
const OTHERS: u32 = 1 << 27;
const CARRY: u32 = 1 << 26;
const ARRIVE: f32 = 0.70;
/// So far they get in one round of two steps, walking and running.
const STRIDE: (f32, f32) = (1.55, 2.9);
/// Nearer than this the eyes are inside them, on the way past in a doorway: nothing of them is drawn, only their light and their shadow.
const WITHIN: f32 = 0.5;
/// Below this angle the eyes may see the coat and boots they are above. Nothing of them is in the picture yet when they get there.
const LOOK_AT_BODY: f32 = -0.15;
/// And from here down a kick is their own leg's, not the one held up to the eye.
pub(crate) const LOOK_AT_KICK: f32 = -0.62;
/// Where the top of their own body is cut off, so far below the eye, and further down in the air.
const OPEN_AT: (f32, f32) = (0.34, 0.14);

/// Where one's own coat hangs from as they lean back, how much further behind it is than the legs, so that its hem leaves the
/// boots to be seen, and how much further again when plates are to lie over it.
const HIP: f32 = 0.55;
const HEM: f32 = 0.16;
const UNDER_PLATES: f32 = 0.05;

/// One's own body as its eyes find it: the boots ahead, where a look down finds them, and the higher a part of the legs the
/// further behind its own place. From the hips up it leans back in one piece, so that belt, coat and plates stay together.
/// Who runs, stoops or jumps leans over further, and is leant back for it.
fn lean_back(who: Figure, now: &Moves, under: f32, parts: &mut [Part]) {
    let slope = 0.72 + 0.4 * (now.pace - 1.).clamp(0., 1.) + 0.7 * now.low + 0.26 * now.air;
    let behind = |z: f32| V(slope * z.max(0.) - 0.35, 0., 0.);
    let (hip, lean) = (V(0., 0., HIP), gem_matter::pitch(-slope.atan()));
    let mut leg = vec![false; parts.len()];
    for s in &plan(who).slots {
        let k = s.part as usize;
        leg[k] = matches!(s.zone, Zone::LegL | Zone::LegR) || s.zone == Zone::Loose && parts[k].at.2 < HIP && parts[k].at.1.abs() > 0.1;
    }
    for (q, leg) in parts.iter_mut().zip(leg) {
        if leg { q.at = q.at - behind(q.at.2); continue; }
        q.at = hip - behind(HIP) - V(HEM + under, 0., 0.) + lean.go(q.at - hip);
        q.turn = lean.then(q.turn);
    }
}

type Held = (Figure, Body, Option<(V, R)>);
struct One { id: u32, own: bool, used: bool, arrival: f32, slung: [Option<Slung>; 3], at: (f32, f32), now: Moves, since: f32, weapon: Weapon, shows: Option<Shows>, body: Body, arms: arms::Arms, blades: [Option<Held>; 2], draws: draw::Draws, blades_in_motion: dual::Blades, support: support::Passes, brace: f32, caught: Option<(Weapon, Hand, f32)>, shield_jolt: [f32; 2], moved: [Option<(Weapon, Held)>; 2], held: [Option<(Weapon, Grip)>; 2], putting: Option<Transfer> }
struct Slung { weapon: Weapon, wear: (u32, u32), held: Held }

#[derive(Default)]
pub struct Company { all: Vec<One>, parts: Vec<Part>, /// Newer than any body there was.
    rev: u32, /// Where a lantern burns, whose light reaches how far.
    pub flames: Vec<(V3, f32)>, /// And a blade on fire.
    pub torches: Vec<V3>, /// Where the flame stands on a torch in someone's hand.
    pub(crate) held_torches: Vec<support::Fire>, /// Whose footprint is where.
    pub feet: Vec<(f32, f32, f32)>, pub(crate) placed: Vec<u32>, pub(crate) ready_shafts: [Option<ReadyShaft>; gem_core::party::PARTY_MAX] }

fn near(a: &mut f32, to: f32, by: f32) { *a += (to - *a).clamp(-by, by); }

impl Company {
    pub fn forget(&mut self) { self.all.clear(); self.ready_shafts.fill(None); }
    pub fn begin(&mut self) { self.all.retain(|o| o.used); for o in &mut self.all { o.used = false; } self.flames.clear(); self.torches.clear(); self.held_torches.clear(); self.feet.clear(); self.placed.clear(); self.ready_shafts.fill(None); }

    /// Whoever sits at `seat`, at the drawn position and its ground height.
    pub fn draw(&mut self, seat: u32, w: &World, s: &Shot, (x, y, g): (f32, f32, f32), casts: &mut Near, out: &mut Grains) {
        let (p, who, cam, alpha) = (w.seat(seat as usize), w.who(seat as usize), s.cam, s.alpha);
        let own = seat as usize == w.seated();
        if own && s.departing { return; }
        let k = self.all.iter().position(|a| a.id == seat && a.own == own).unwrap_or_else(|| {
            self.all.push(One { id: seat, own, used: true, arrival: if w.on_courtyard() { ARRIVE } else { 0. }, slung: Default::default(), at: (x, y), now: Moves { lamp: if p.lamp_up { 1. } else { 0. }, ..Default::default() }, since: 99., weapon: p.weapon, shows: None, body: Body::default(), arms: arms::Arms::default(), blades: Default::default(), draws: Default::default(), blades_in_motion: Default::default(), support: Default::default(), brace: 0., caught: None, shield_jolt: [0.; 2], moved: Default::default(), held: [None; 2], putting: None });
            self.all.len() - 1
        });
        let one = &mut self.all[k];
        one.used = true;
        if s.events.iter().any(|e| e.crossing().is_some_and(|(_, k)| k == seat as usize)) { one.arrival = 0.; }
        else { one.arrival = (one.arrival + s.dt).min(ARRIVE); }
        one.walk((x, y), p, s.dt, alpha);
        let held = std::mem::take(&mut one.held);
        if !own && !s.still && matches!(p.act, Act::Idle | Act::Walk | Act::Run)
            && p.using.is_none() && !p.climbing() && !p.motion.swim
        {
            if let Some(t) = &mut one.putting && !t.step(w, s.dt) { one.putting = None; }
            if let Some((lay, thrown, grip)) = s.events.iter().rev().filter_map(|e| e.weapon_release()).find_map(|(lay, thrown)| {
                let (weapon, grip) = held[lay.hand.index()]?;
                (lay.seat == seat as usize && lay.weapon == weapon).then_some((lay, thrown, grip))
            }) {
                let release = Transfer::new(lay, grip).for_throw(thrown);
                if release.live(w) { one.putting = Some(release); }
            }
        } else { one.putting = None; }
        if own && (cam.pitch >= if p.act == Act::Kick { LOOK_AT_KICK } else { LOOK_AT_BODY } || p.act == Act::Dead) { return; }
        let f = seen::figure(who);
        let shows = Shows::of(who, p);
        if one.shows != Some(shows) {
            one.body = if own { seen::body_below_eyes(who, p, self.rev) } else { seen::body(who, p, self.rev) };
            self.rev = one.body.rev;
            for h in Hand::ALL.into_iter().filter(|_| !own) {
                let b = seen::blade_in(p, h, self.rev);
                if let Some((_, body, _)) = &b { self.rev = body.rev; }
                one.blades[h.index()] = b;
            }
            one.shows = Some(shows);
        }
        // Sooner than anything else about them: it is how one friend shows another where to look.
        near(&mut one.now.pitch, if p.act == Act::Dead { 0. } else { w.nods(seat as usize) }, s.dt * 6.);
        let far = (x - cam.eye[0]).hypot(y - cam.eye[1]);
        let body_turn = p.swing_view_heading(alpha);
        let face = if own { cam.yaw } else { p.face + body_turn };
        let turn = |parts: &mut [Part]| {
            let r = gem_matter::yaw(face);
            for q in parts {
                q.at = r.go(q.at) + V(x, y, 0.);
                q.turn = r.then(q.turn);
            }
        };
        let offered = w.hand_out(seat as usize);
        let active = p.weapon_hand();
        let mut pose = one.now;
        use crate::hands::parry;
        if s.events.iter().any(|e| e.parry() == Some((seat as usize, active, p.weapon))) {
            one.caught = Some((p.weapon, active, s.time));
        }
        let caught = one.caught.filter(|&(weapon, hand, _)| weapon == p.weapon && hand == active);
        let guard = caught.filter(|&(_, _, at)| {
            matches!(p.act, Act::Idle | Act::Walk | Act::Run) && (0. ..parry::RECOVER).contains(&(s.time - at))
        }).map(|(_, _, at)| parry::catch(s.time - at).0);
        if !own && let Some(raise) = guard {
            (pose.does, pose.u, pose.left) = (moves::Does::Guard, raise, active == Hand::Left);
        }
        // What the arms do is seen in the hands before the eye, and does not swing the coat into it.
        if own && pose.does != moves::Does::Kick { pose.does = moves::Does::Nothing; }
        let bob = (pose.foot * std::f32::consts::TAU * 2.).cos() * pose.pace * 0.017;
        let bag = item::satchel(f, &pose, bob);
        let using = p.using.filter(|_| !p.climbing() && !p.motion.swim
            && !matches!(p.act, Act::Dead | Act::Hurt))
            .map(|work| {
                let launch = (work.item == gem_core::Item::ThrowingStar)
                    .then(|| gem_matter::yaw(face).back(w.star_launch(p) - V(x, y, g)));
                item::Use::pose(work, f, bag, &mut pose, launch)
            });
        if using.is_none() && offered.is_some() { (pose.does, pose.u) = (moves::Does::Carry, 1.); }
        let busy = melee::claimed(p, active) || guard.is_some() && p.has_two_handed_weapon();
        let visible = Hand::ALL.map(|h| p.visible_weapon_in(h));
        let moving = if own { [None; 2] } else {
            let can_reach = !s.still && !busy && offered.is_none() && p.using.is_none() && !p.climbing() && !p.motion.swim;
            let spare_can_reach = !p.weapon.needs_both_hands()
                && matches!(pose.does, moves::Does::Slash | moves::Does::Thrust | moves::Does::Chop | moves::Does::Wind | moves::Does::Return | moves::Does::Shoot);
            let show = Hand::ALL.map(|h| can_reach && (pose.does == moves::Does::Nothing || h != active && spare_can_reach));
            one.draws.step(visible, s.events, seat as usize, s.dt, show);
            one.draws.stows.note(s.events, seat as usize);
            one.draws.stows.step(p, s.dt, show);
            Hand::ALL.map(|h| one.draws.moving(h))
        };
        let bend = moving.iter().flatten().map(|m| m.reach.bending()).fold(0., f32::max);
        if bend > 0. {
            pose.low = pose.low.max(bend);
            (pose.does, pose.u) = (moves::Does::Tend, bend);
        }
        let mounts = draw::Mounts::new(bob, item::satchel(f, &pose, bob), p.wears_satchel());
        let mut fixed = [None; 2];
        if moving.iter().any(Option::is_some) {
            let ready = moves::hand_grips(f, &pose);
            for h in Hand::ALL {
                if let Some(m) = moving[h.index()] {
                    let floor = m.floor.map(|grip| draw::in_body(grip, V(x, y, g), face));
                    pose.reach[h.other().index()] = Some(m.reach.grip(h, ready, mounts, floor));
                    fixed[h.index()] = m.fixed.map(|place| draw::Reach::Place(place, 1.).grip(h, ready, mounts, floor));
                }
            }
        }
        let lifting = moving[active.index()].and_then(draw::Moving::heavy_lift);
        if let Some(lift) = lifting {
            melee::brace_lift(p, f, active, &mut pose, &mut one.brace, lift);
        } else if !own && offered.is_none() && p.using.is_none() {
            let counter = caught.filter(|_| p.act == Act::Attack && p.arms.quick)
                .and_then(|(_, _, at)| parry::riposte(s.time - one.since - at, one.since, p.swing_times().0))
                .map(|(raise, _, share)| (raise, share));
            melee::brace(p, f, active, &mut pose, &mut one.brace, s.dt, (one.since, body_turn), counter);
        }
        if !own {
            crate::shield::impacts(&mut one.shield_jolt, seat as usize, s.events, s.dt);
            let grips = moves::hand_grips(f, &pose);
            for h in Hand::ALL {
                let jolt = one.shield_jolt[h.index()].powi(2);
                if jolt == 0. || p.gear.shield_in(h).is_none() || !p.guards_with(h) || moving[h.index()].is_some() { continue; }
                let index = h.other().index();
                let mut grip = grips[index];
                grip.at = grip.at + V(-0.10, 0., -0.07) * jolt;
                pose.reach[index] = Some(grip);
            }
        }
        let mut putting = [false; 2];
        if let Some(t) = one.putting
            && let Some(frame) = t.frame(w, s.level, alpha, &mut self.parts)
        {
            let hand = t.lay.hand;
            let reach = if t.thrown() { t.follow_through(frame.floor) } else { frame.grip };
            let grip = draw::in_body(reach, V(x, y, g), face);
            let back = t.withdrawal();
            let bend = if t.thrown() { 0. } else { gem_matter::smooth(0., 1., t.progress()) * (1. - back) };
            pose.low = pose.low.max(bend * 0.94);
            (pose.does, pose.u) = (moves::Does::Tend, bend);
            let ready = moves::hand_grips(f, &pose);
            let index = hand.other().index();
            pose.reach[index] = Some(Grip { at: grip.at.lerp(ready[index].at, back), turn: grip.turn.blend(ready[index].turn, back) });
            putting[hand.index()] = true;
            if t.lay.weapon.needs_both_hands() {
                let index = hand.index();
                let side = if hand == Hand::Right { -1. } else { 1. };
                let follow = if t.thrown() { 1. - gem_matter::smooth(0., 0.48, t.progress()) }
                    else { 1. - gem_matter::smooth(0.5, 1., t.progress()) };
                let (along, turn) = if matches!(t.lay.weapon, Weapon::Greatsword | Weapon::Maul) {
                    gem_matter::hands::long_support(t.lay.weapon.arm(), grip.at, grip.turn, side)
                }
                    else { (grip.at - grip.turn.2 * 0.23, grip.turn) };
                pose.reach[index] = Some(Grip { at: ready[index].at.lerp(along, follow), turn: ready[index].turn.blend(turn, follow) });
                putting[hand.other().index()] = true;
            }
            if let Some(id) = frame.draw(&mut self.parts, out) { self.placed.push(id); }
        }
        let free = !own && !s.still && !busy && offered.is_none() && p.using.is_none() && !p.climbing() && !p.motion.swim
            && pose.does == moves::Does::Nothing && moving.iter().all(Option::is_none) && !putting.contains(&true);
        one.support.step(p, s.events, seat as usize, s.dt, free);
        let passing = one.support.frame(p, f, &pose);
        if let Some(frame) = &passing { pose.reach = frame.palms; }
        let crossbow = if !own && offered.is_none() && p.using.is_none() && passing.is_none()
            && moving.iter().all(Option::is_none) && !putting.iter().any(|put| *put)
        {
            crossbow::pose(p, f, active, &mut pose, one.since - p.swing_times().0)
        } else { None };
        let busy = busy || crossbow.is_some() || lifting.is_some();
        if !own && offered.is_none() && using.is_none() && passing.is_none() && !putting.contains(&true)
            && !p.climbing() && !p.motion.swim
        { one.blades_in_motion.pose(p, f, &mut pose, one.since, s.dt); }
        else { one.blades_in_motion.reset(); }
        if !own && p.unarmed() && p.arms.hand_blow().is_some() && matches!(p.act, Act::Charge | Act::Attack)
            && p.using.is_none() && !p.climbing() && !p.motion.swim && !putting.contains(&true)
        {
            pose.does = moves::Does::Nothing;
            let rest = moves::hand_grips(f, &pose);
            for hand in Hand::ALL {
                let index = hand.other().index();
                if !p.free_fist(hand) || pose.reach[index].is_some() { continue; }
                let (draw, outwards) = crate::hands::fist_pose(p, hand, one.since);
                let mut grip = rest[index];
                let side = if hand == Hand::Right { 1. } else { -1. };
                grip.at = grip.at + V(0.52 * outwards - 0.20 * draw, side * (0.08 * draw - 0.13 * outwards),
                    0.16 + 0.20 * outwards + 0.13 * draw);
                pose.reach[index] = Some(grip);
            }
        }
        let hands = moves::stand(f, &pose, &mut self.parts);
        if own { lean_back(f, &one.now, if p.gear.plates.is_some() { UNDER_PLATES } else { 0. }, &mut self.parts); }
        turn(&mut self.parts);
        if own {
            let id = OTHERS | seat << 3 | 6;
            let cut = cam.eye[2] - OPEN_AT.0 - OPEN_AT.1 * pose.air;
            out.body(id, f, &one.body, g, 0., 0., |parts, _| std::mem::swap(parts, &mut self.parts));
            out.trim(cut);
            if let Some((armour, body)) = p.gear.plates.as_ref().filter(|(f, _)| *f == Figure::Ironhand) {
                moves::clad(f, &pose, &mut self.parts);
                lean_back(*armour, &one.now, 0., &mut self.parts);
                turn(&mut self.parts);
                out.body(id | 1, *armour, body, g, 0., 0., |parts, _| std::mem::swap(parts, &mut self.parts));
                out.trim(cut);
            }
            return;
        }
        let coming = if s.still { 1. } else { (one.arrival / ARRIVE).clamp(0., 1.) };
        let id = OTHERS | seat << 3;
        if coming >= 1. {
            if let Some((i, v)) = plan(f).flame.filter(|_| seen::alight(p)) { let at = self.parts[i as usize].put(v); self.flames.push(([at.0, at.1, at.2 + g], p.sees)); }
            self.feet.push((x, y, g));
            if far < FAR { casts.note(id, f, &one.body, &self.parts, g, true); }
        }
        if far < WITHIN && p.act != Act::Dead || !cam.sees([x, y, g + 0.9], 2.) && far > 3. { return; }
        (out.sick, out.wet) = (p.ill, w.wet_on(seat as usize));
        let flash = if p.act == Act::Hurt && p.act_t < 0.12 { 0.3 } else { 0. };
        let trim = |out: &mut Grains| { if coming < 1. { out.trim(g + coming * 2.03); } };
        let fitting = |out: &mut Grains, weapon, grip: Grip| {
            if let Some(look) = p.gear.attachment(weapon) {
                let yaw = gem_matter::yaw(face);
                out.world_fitting(look, yaw.go(grip.at) + V(x, y, g), yaw.then(grip.turn));
                trim(out);
            }
        };
        let sleeved = if far < 5. && coming == 1. && flash == 0. && out.solid_surfaces() && p.act != Act::Dead
            && p.gear.plates.is_none() && p.ill == 0. && w.wet_on(seat as usize) == 0. && p.wounds.of(Ail::Burn) == 0. && p.wounds.of(Ail::Chill) == 0.
            && !p.climbing() && !p.motion.swim && using.is_none() && offered.is_none() && passing.is_none()
        {
            let release = one.putting.filter(|t| putting[t.lay.hand.index()]);
            let holding = visible[active.index()].filter(|_| moving[active.index()].is_none() || lifting.is_some());
            let grip = arms::grips(holding, active, one.brace, release);
            one.arms.draw(who, p, &mut self.rev, &one.body, f, &pose, hands, grip, gem_matter::yaw(face), V(x, y, g), out)
        } else { None };
        // Each alternate skin has its own row, after the slung and waiting weapons.
        let (body_id, body) = sleeved.map_or((id, &one.body), |(mask, body)| (CARRY | seat << 3 | (4 + mask), body));
        out.body(body_id, f, body, g, flash, (1. - coming) * 0.38, |parts, _| std::mem::swap(parts, &mut self.parts));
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
            if p.wears_satchel() {
                let size = gem_matter::scale(f);
                let at = item::satchel(f, &pose, bob);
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
            let [hip, strap] = p.slung_arms();
            let mounted = [(DrawFrom::Hip, hip, mounts.hip), (DrawFrom::Back, strap, mounts.satchel),
                (DrawFrom::Shoulder, p.back_weapon(), mounts.shoulder)];
            for (slot, ((place, w, grip), cached)) in mounted.into_iter().zip(&mut one.slung).enumerate() {
                let Some(w) = w else { *cached = None; continue };
                if moving.iter().flatten().any(|m| m.weapon == Some(w) && m.putting == Some(place)) { continue; }
                let wear = (p.gear.nicked(w), p.gear.look_of(w));
                if cached.as_ref().is_none_or(|a| a.weapon != w || a.wear != wear) {
                    let held = seen::blade_of(p, w, self.rev);
                    self.rev = held.1.rev;
                    *cached = Some(Slung { weapon: w, wear, held });
                }
                let (figure, body, held) = &cached.as_ref().unwrap().held;
                if let Some(way) = held { self.parts = in_grip(*figure, *way, grip.at, grip.turn, 1.); }
                else { moves::hold(*figure, &grip, &mut self.parts); }
                turn(&mut self.parts);
                if coming < 1. || flash > 0. || !out.loose_weapon(*figure, body, &self.parts, g, 1.) {
                    out.body(CARRY | seat << 3 | slot as u32, *figure, body, g, flash, 0., |parts, _| std::mem::swap(parts, &mut self.parts));
                    trim(out);
                }
                fitting(out, w, grip);
            }
        }
        if let Some((f, b)) = p.gear.plates.as_ref().filter(|(f, _)| *f == Figure::Ironhand) {
            moves::clad(seen::figure(who), &pose, &mut self.parts);
            turn(&mut self.parts);
            out.body(id | 1, *f, b, g, flash, 0., |parts, _| std::mem::swap(parts, &mut self.parts));
            trim(out);
        }
        if p.climbing() || p.motion.swim { return; }
        if let Some(using) = using {
            if let Some((figure, grip)) = using.held(&hands, &w.lore.tint) {
                out.body(0, figure, &Body::default(), g, 0., 0., |parts, _| {
                    gem_core::lying::posed(figure, grip.at, grip.turn, parts);
                    turn(parts);
                });
                trim(out);
            }
            return;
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
        for (h, by) in [(Hand::Left, &hands[0]), (Hand::Right, &hands[1])] {
            if putting[h.index()] || passing.as_ref().is_some_and(|pass| h != pass.to) { continue; }
            if h != active && (busy || (one.brace > 0.6 && pose.reach[h.other().index()].is_some() && moving[h.index()].is_none())) { continue; }
            let hand = h.index();
            let weapon = moving[hand].map_or(visible[hand], |m| m.weapon);
            if let Some(w) = weapon.filter(|w| Some(*w) != visible[hand]) {
                if one.moved[hand].as_ref().is_none_or(|(was, _)| *was != w) {
                    let held = seen::blade_of(p, w, self.rev);
                    self.rev = held.1.rev;
                    one.moved[hand] = Some((w, held));
                }
            } else { one.moved[hand] = None; }
            let blade = one.moved[hand].as_ref().map(|(_, held)| held).or(one.blades[hand].as_ref()).filter(|_| weapon.is_some());
            let item = id | (2 + 2 * h.index() as u32);
            if let Some(grip) = moving[hand].and_then(draw::Moving::floor_during_stow)
                && let Some((arm, blade, held)) = &one.blades[hand] {
                let by = draw::in_body(grip, V(x, y, g), face);
                if let Some(way) = held { self.parts = in_grip(*arm, *way, by.at, by.turn, 1.); }
                else { moves::hold(*arm, &by, &mut self.parts); }
                turn(&mut self.parts);
                // The mount slots use the lower three carry IDs for this seat.
                let waiting = CARRY | seat << 3 | (3 + hand as u32);
                out.body(waiting, *arm, blade, g, 0., 0., |parts, _| std::mem::swap(parts, &mut self.parts));
                if let Some(w) = visible[hand] { fitting(out, w, by); }
            }
            if let Some(t) = p.torch_held(h).filter(|_| moving[hand].is_none()) {
                let k = &t.piece;
                let grip = passing.as_ref().map_or_else(|| support::torch_grip(h, *by), |pass| pass.held.grip);
                one.support.held[hand] = Some(support::Held { of: Support::Torch, grip, shield_turn: R::ID });
                self.parts = in_grip(k.figure, crate::weapon_mesh::torch_grip(), grip.at, grip.turn, 1.);
                turn(&mut self.parts);
                if coming >= 1. && let Some(light) = p.torch_light(h)
                    && let Some(&(i, _)) = gem_matter::light::bed(k.figure).first()
                {
                    let slot = &plan(k.figure).slots[i];
                    let at = self.parts[slot.part as usize].put(slot.at);
                    self.held_torches.push(support::Fire { light, at: [at.0, at.1, at.2 + g], key: one.support.torch_key(seat, h) });
                }
                out.body(item | 1, k.figure, &k.body, g, 0., if t.lit { 0.2 } else { 0. }, |parts, _| std::mem::swap(parts, &mut self.parts));
                if coming == 1. { out.torch_surface(&k.body); }
                trim(out);
            } else if let Some(shield) = p.gear.shield_in(h).filter(|_| moving[hand].is_none() && (p.shield_selected(h) || p.shield_free(h))) {
                let f = Figure::Shield;
                let held = if let Some(pass) = &passing {
                    crate::shield::mount_turned(&mut self.parts, pass.held.grip, pass.held.shield_turn);
                    pass.held
                } else {
                    let shield_turn = crate::shield::mount(&mut self.parts, *by, h, p.gear.shield_raise(h), one.shield_jolt[hand].powi(2));
                    support::Held { of: Support::Shield, grip: *by, shield_turn }
                };
                one.support.held[hand] = Some(held);
                turn(&mut self.parts);
                out.body(item | 1, f, shield, g, 0., 0., |parts, _| std::mem::swap(parts, &mut self.parts));
                trim(out);
            } else if let Some((arm, blade, held)) = blade {
                let loaded = crossbow.as_ref().filter(|_| *arm == Figure::WCrossbow && h == active);
                let by = loaded.map(|rig| &rig.stock).or(fixed[hand].as_ref()).unwrap_or(by);
                if let Some(w) = weapon {
                    let yaw = gem_matter::yaw(face);
                    one.held[hand] = Some((w, Grip { at: yaw.go(by.at) + V(x, y, g), turn: yaw.then(by.turn) }));
                }
                if let Some(way) = held { self.parts = in_grip(*arm, *way, by.at, by.turn, 1.); }
                else if let Some(rig) = loaded { moves::hold_during(*arm, by, rig.motion, rig.phase, &mut self.parts); }
                else if *arm == Figure::WFlail && moving[hand].is_none() {
                    let (act, phase) = if h == active { melee::flail(p, one.since) } else { one.blades_in_motion.flail(h) };
                    moves::hold_during(*arm, by, act, phase, &mut self.parts);
                } else { moves::hold(*arm, by, &mut self.parts); }
                turn(&mut self.parts);
                let iron = h == active && weapon == Some(p.weapon) && p.gear.info(p.weapon).balls == 0;
                let lit = p.blade_lit_until > w.time && iron;
                if lit && coming >= 1. { let tip = tip(by, p.face); self.torches.push([x + tip.0, y + tip.1, g + tip.2]); }
                out.hot = if iron { p.blade_heat(w.time) } else { 0. };
                if coming < 1. || lit || out.hot > 0. || !out.loose_weapon(*arm, blade, &self.parts, g, 1.) {
                    out.body(item, *arm, blade, g, 0., if lit { 0.35 } else { 0. }, |parts, _| std::mem::swap(parts, &mut self.parts));
                    trim(out);
                }
                if let Some(w) = weapon { fitting(out, w, *by); }
                if let Some(rig) = loaded && let Some(bolt) = rig.bolt {
                    let yaw = gem_matter::yaw(face);
                    let figure = Figure::CrossbowBolt;
                    let pose = Part { at: yaw.go(bolt.at) + V(x, y, g), turn: yaw.then(bolt.turn) };
                    out.world_shaft(figure, pose);
                    if rig.motion == gem_matter::Act::Carry {
                        self.ready_shafts[seat as usize] = Some(ReadyShaft { seat: seat as usize, figure, pose });
                    }
                }
            }
        }
    }
}
fn tip(g: &Grip, face: f32) -> V { gem_matter::yaw(face).go(g.at + g.turn.2 * 0.6) }

impl One {
    /// Legs go by the ground they cover, so no foot slides; the rest eases from what it was to what it is to be.
    fn walk(&mut self, at: (f32, f32), p: &Player, dt: f32, alpha: f32) {
        let went = (at.0 - self.at.0).hypot(at.1 - self.at.1);
        self.at = at;
        // Whoever was set down somewhere else did not walk there.
        let went = if went > 1.5 { 0. } else { went };
        let fast = p.vx.hypot(p.vy);
        let pace = if went <= 0. || p.act == Act::Dead || p.vz != 0. || p.motion.slide || p.motion.swim || p.climbing() { 0. } else if p.sprinting { 2. } else { (fast / WALK).clamp(0.35, 1.) };
        near(&mut self.now.pace, pace, dt * 7.);
        let stride = STRIDE.0 + (STRIDE.1 - STRIDE.0) * (self.now.pace - 1.).clamp(0., 1.);
        let travelled = if p.climbing() { (p.z - p.pz).abs() * 1.3 } else { went };
        self.now.foot = (self.now.foot + travelled / stride).rem_euclid(1.);
        self.now.low = p.motion.bend;
        near(&mut self.now.slide, p.motion.slide as u8 as f32, dt * 12.);
        near(&mut self.now.air, (p.vz != 0.) as u8 as f32, dt * 12.);
        near(&mut self.now.swim, p.motion.swim as u8 as f32, dt * 10.);
        near(&mut self.now.climb, p.climbing() as u8 as f32, dt * 10.);
        self.now.air_kick = (p.motion.air_kick && p.act == Act::Kick) as u8 as f32;
        self.now.breath = (self.now.breath + dt / 3.).rem_euclid(1.);
        near(&mut self.now.lamp, if p.lamp_up { p.raise.clamp(0.12, 1.) } else { 0. }, dt * 5.);
        (self.now.limp, self.now.arm) = (p.wounds.of(Ail::Leg), p.wounds.of(Ail::Arm));
        self.since += dt;
        if self.weapon != p.weapon { (self.weapon, self.since) = (p.weapon, 99.); }
        if matches!(p.act, Act::Attack | Act::Charge) { self.since = p.swing_view_age(alpha * gem_core::tuning::DT); }
        self.now.gun = p.gear.info(p.weapon).balls > 0;
        (self.now.does, self.now.u) = seen::does(p, self.since);
        self.now.lamp_right = p.lamp_hand() == Hand::Right;
        self.now.left_ready = p.visible_weapon_in(Hand::Left).is_some() || p.torch_selected(Hand::Left);
        self.now.left = self.now.left_ready && p.weapon_hand() == Hand::Left && matches!(self.now.does, moves::Does::Slash | moves::Does::Chop | moves::Does::Thrust | moves::Does::Shoot | moves::Does::Load |
            moves::Does::Wind | moves::Does::Guard | moves::Does::Return | moves::Does::Turn);
        self.now.guard = [Hand::Left, Hand::Right].map(|h| p.gear.shield_raise(h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Delver, Input, tuning::DT};

    #[test]
    fn a_companions_knife_waits_while_the_sword_swings_and_the_sword_keeps_returning() {
        let run = |swap: bool| {
            let mut w = World::lab(7);
            w.mobs.clear();
            let seat = w.joins(Delver::Courier).unwrap();
            w.by(seat, |w| {
                w.lab_stand(9.5, 6.7);
                w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
                w.player.weapon = Weapon::Sword;
                assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
            });
            let mut company = Company::default();
            let mut out = Grains::default();
            let mut cam = crate::camera::Camera::default();
            cam.eye = [9.5, 8.6, 1.6];
            cam.fwd = [0., -1., 0.];
            let mut end = 0;
            let mut frame = |w: &World| {
                let events = &w.events[end..];
                end = w.events.len();
                company.begin();
                out.begin(DT, gem_core::inspect::Lens::Off);
                let shot = Shot { struck: &Default::default(), ready_shaft: None, placing: None, pack: None, pack_motion: &Default::default(),
                    floor: &w.floor, world: Some(w), events, level: &Default::default(), cam: &cam,
                    pools: &Default::default(), glide: &Default::default(), day: None, time: w.time, dt: DT,
                    alpha: 1., even: false, still: false, lamp: None, socket_lit: false, departing: false };
                let p = w.seat(seat);
                company.draw(seat as u32, w, &shot, (p.x, p.y, 0.), &mut Near::default(), &mut out);
                company.all[0].held.map(|item| item.map(|(_, grip)| Grip { at: grip.at - V(p.x, p.y, 0.), ..grip }))
            };
            for _ in 0..65 {
                w.step_party(&[Input::default(), Input::default()]);
                frame(&w);
            }
            let [sword, knife] = frame(&w).map(|g| g.expect("both drawn weapons"));
            w.step_party(&[Input::default(), Input { attack: true, ..Default::default() }]);
            assert_eq!(w.seat(seat).act, Act::Attack);
            let mut sword_travel = 0f32;
            for _ in 0..45 {
                let [right, left] = frame(&w).map(|g| g.expect("both drawn weapons"));
                sword_travel = sword_travel.max((right.at - sword.at).len());
                let travel = (left.at - knife.at).len();
                let angle = (left.turn.2 - knife.turn.2).len();
                assert!(travel < 0.08 && angle < 0.10, "knife joined the sword's attack by moving {travel:.3} and turning {angle:.3}");
                if w.seat(seat).act != Act::Attack { break; }
                w.step_party(&[Input::default(), Input::default()]);
            }
            assert!(sword_travel > 0.20, "sword swung only {sword_travel:.3}");
            std::array::from_fn::<_, 6, _>(|i| {
                w.step_party(&[Input::default(), Input { offhand: swap && i == 0, ..Default::default() }]);
                if swap { assert_eq!(w.seat(seat).weapon_hand(), Hand::Left); }
                frame(&w)[Hand::Right.index()].expect("sword continues its return")
            })
        };
        let [alone, together] = [run(false), run(true)];
        for (frame, (a, b)) in alone.into_iter().zip(together).enumerate() {
            let travel = (a.at - b.at).len();
            let angle = (a.turn.2 - b.turn.2).len();
            assert!(travel < 0.04 && angle < 0.05, "frame {frame}: the knife changed the sword's return by {travel:.3} and {angle:.3}");
        }
    }

    /// How much of the picture their own legs take, their coat, and what is under the coat, and how near the nearest of them comes: looked down on at `pitch`
    /// through a lens so many degrees wide.
    fn looked_down_on(who: Figure, now: &Moves, pitch: f32, fov: f32) -> ([f32; 3], f32) {
        const SIZE: (usize, usize) = (96, 54);
        let mut parts = vec![];
        moves::stand(who, now, &mut parts);
        lean_back(who, now, 0., &mut parts);
        // Both are off the ground in a jump, by as much.
        let eye = gem_core::tuning::EYE_H - gem_core::tuning::traversal::FOLD * now.low;
        let tan = (fov.to_radians() * 0.5).tan() * 9. / 16.;
        let (sin, cos) = pitch.sin_cos();
        let mut seen = vec![(f32::INFINITY, 0); SIZE.0 * SIZE.1];
        for slot in &plan(who).slots {
            let what = match slot.zone { _ if slot.core => 3, Zone::LegL | Zone::LegR => 1, Zone::Torso | Zone::Heart => 2, _ => continue };
            let part = parts[slot.part as usize];
            let V(x, y, z) = part.put(slot.at);
            if z > eye - OPEN_AT.0 - OPEN_AT.1 * now.air { continue; }
            let (ahead, up) = (x * cos + (z - eye) * sin, (z - eye) * cos - x * sin);
            if ahead < 0.05 { continue; }
            let (u, v, r) = (y / ahead / tan * 9. / 16., up / ahead / tan, gem_matter::GRAIN * 0.7 / ahead / tan);
            for (i, seen) in seen.iter_mut().enumerate() {
                let (px, py) = ((i % SIZE.0) as f32 / SIZE.0 as f32 * 2. - 1., 1. - (i / SIZE.0) as f32 / SIZE.1 as f32 * 2.);
                if (px - u).abs() < r * 9. / 16. && (py - v).abs() < r && ahead < seen.0 { *seen = (ahead, what); }
            }
        }
        let share = |k| seen.iter().filter(|s| s.1 == k).count() as f32 / seen.len() as f32;
        ([share(1), share(2), share(3)], seen.iter().map(|s| s.0).fold(f32::INFINITY, f32::min))
    }

    #[test]
    fn a_look_down_finds_the_boots_and_then_the_coat_and_neither_fills_the_view() {
        let still = Moves::default();
        let all = [still, Moves { pace: 1., foot: 0.25, ..still }, Moves { pace: 1., foot: 0.75, ..still }, Moves { pace: 2., ..still }, Moves { pace: 2., foot: 0.4, ..still },
            Moves { low: 1., ..still }, Moves { air: 1., ..still }, Moves { slide: 1., low: 1., ..still }];
        for who in [Figure::Vagrant, Figure::Robber, Figure::Ratcatcher, Figure::Courier, Figure::Pilgrim] {
            for now in &all {
                for fov in [70., 90., 110.] {
                    let ([legs, coat, _], _) = looked_down_on(who, now, LOOK_AT_BODY, fov);
                    // A slide is over before anybody has looked down, and has the boots out ahead.
                    assert!(now.slide > 0. || legs + coat < 0.02, "{who:?} {now:?}: {legs:.3} of legs and {coat:.3} of coat come in at once at {fov}");
                    for pitch in [-0.7, -1., -1.3] {
                        let ([legs, coat, under], near) = looked_down_on(who, now, pitch, fov);
                        assert!(near > 0.2, "{who:?} {now:?} at {pitch}: something is {near:.2} from the eye");
                        assert!(under < 0.002, "{who:?} {now:?} at {pitch}, {fov}: {under:.3} of what the coat should cover");
                        // Whoever squats sees their knees, but never only their coat.
                        assert!(coat < 0.45 && legs + coat < 0.7, "{who:?} {now:?} at {pitch}, {fov}: {legs:.2} of legs and {coat:.2} of coat");
                    }
                }
            }
            let at = |pitch| looked_down_on(who, &still, pitch, 90.).0;
            assert!(at(-0.85).iter().sum::<f32>() > 0.02, "{who:?} sees nothing of themselves: {:?}", at(-0.85));
            assert!(at(-1.15).iter().sum::<f32>() > 0.07, "{who:?} sees little of themselves: {:?}", at(-1.15));
        }
    }
}
