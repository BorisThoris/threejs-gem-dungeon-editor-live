//! What the player holds: arms that are figures of grains like everything else, posed in the eye's own space (x ahead,
//! y right, z up, framed for the 640x360 view) and carried along with the eye. All the weight is in how they move.

use crate::camera::Camera;
use bytemuck::{Pod, Zeroable};
use crate::grains::Grains;
use crate::weapon_mesh::{Strike, grip::HoldAt, own::Stamped};
use gem_matter::{Act as Do, Figure, R, V, aim, plan, pose, span};
use gem_core::ether::Body;
use gem_core::make::Make;
use gem_core::data::Delver;
use gem_core::gear::{self, Gear};
use gem_core::takes::{in_grip, in_hand};
use gem_core::wounds::Ail;
use gem_core::wield::{Hand, Support};
use gem_core::{Act, Ev, Event, Weapon, World, tuning::*};
use gem_core::tuning::contact::NEARER;
use crate::flame::{Flames, Source};
use gem_core::burning::Fuel;
use std::f32::consts::TAU;
use std::sync::OnceLock;

mod crossing;
mod strap;
mod pass;
mod support;
mod floor;
mod fists;
mod power;
pub(crate) mod crossbow;
mod place;
mod returning;
mod sinews;
mod trunk;
pub(crate) mod parry;
pub(crate) mod item;

/// One picture for `hand.wgsl`: x, y, w, h in scene pixels; its place on the atlas; nothing, flash, glow gain / 2.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Grip { pub at: [f32; 4], pub rect: [u16; 4], pub extra: [f32; 4] }

pub struct Hands {
    pub grips: Vec<Grip>, held: Option<Weapon>, /// World time the last blow or shot began.
    since: f32, draw: f32, bow_loosed: Option<(f32, f32)>, lever: f32, /// 0 out of sight .. 1 raised.
    up: f32, rest: f32, tight: [f32; 2], motion: strap::Motion, lamp: f32, still: f32, cast: f32, /// The lantern's flame, in scene pixels, while it is up.
    pub flame: Option<(f32, f32)>, /// The arms as worn as they are, and what there was to go by when they were last made.
    arms: Vec<((Figure, bool), Worn, Stamped)>, revs: u32,
    who: Delver,
    leg: Option<(gem_core::seen::Shows, Body)>,
    /// What was taken up, as worn as it is.
    found: Option<(Worn, Figure, Stamped)>,
    /// How far up the shield is, and how hard it has just been struck.
    shield: [f32; 2], jolt: [f32; 2], torch: [f32; 2],
    support_pass: Option<support::Passing>, torch_key: [u64; 2], /// The fire on the blade, and where it stands.
    blaze: Flames, bed: Vec<V>,
    parried: Option<(Weapon, Hand, f32, f32)>,
    pub(crate) parry_contact: Option<V>,
    fired: Option<(Weapon, Hand, f32)>,
    pickup: Option<floor::Pickup>, /// The power the bare hand has worked last, and when.
    worked: Option<(gem_core::powers::Verb, f32)>,
    returning: [Option<returning::Stroke>; 2],
    crossing: Option<crossing::Crossing>, let_go: f32,
    placement: Option<place::Placement>, last_held: [Option<place::Seen>; 2],
    pub muzzle: Option<[f32; 3]>,
    pub(crate) ready_shaft: Option<crate::scene::ReadyShaft>,
    /// Whether the arm is worked out from its joints where that can be done. Off, everything is drawn as it is posed.
    pub simulated: bool,
    sinews: sinews::Sinews,
}
type Worn = (u32, u32, bool, (u32, u32), u32, u64, Option<Make>);
impl Default for Hands { fn default() -> Self { Hands { grips: Vec::with_capacity(4), held: None, since: -99., draw: 0., bow_loosed: None, lever: 0., up: 0., rest: 0., tight: [0.; 2], motion: strap::Motion::default(), lamp: 0., still: 0., cast: 0., flame: None, arms: vec![], revs: 0, who: Delver::ALL[0], leg: None, found: None, shield: [0.; 2], jolt: [0.; 2], torch: [0.; 2], support_pass: None, torch_key: support::TORCH_KEYS, blaze: Flames::default(), bed: vec![], parried: None, parry_contact: None, fired: None, pickup: None, worked: None, crossing: None, let_go: 0., returning: [None; 2], placement: None, last_held: [None; 2], muzzle: None, ready_shaft: None, simulated: false, sinews: Default::default() } } }

/// Dress only the weapon. Bands run round the actual grip axis, across the joins between parts.
pub(crate) fn inlay(b: &mut Body, f: Figure, m: Make) {
    let (at, turn) = gem_matter::hands::grip(f, Do::Idle, 0.);
    let (metal, rune) = (m.colour(), m.inlay());
    // What there is no other of is its own stuff through and through, and has no bands to count.
    let tiered = matches!(m.grade(), gem_core::make::Grade::Tier(_));
    let mut parts = vec![];
    pose(f, Do::Idle, 0., &mut parts);
    let offset = (m.seed() & 255) as f32 / 255.;
    for (s, grain) in plan(f).slots.iter().zip(&mut b.skin) {
        if s.zone != gem_matter::Zone::Held || !grain.held || s.stuff == gem_matter::Stuff::Cloth { continue; }
        let V(x, y, z) = turn.back(parts[s.part as usize].put(s.at) - at);
        let ring = (z.abs() - 0.15) / 0.039;
        let edge = (z * 7. + (x.abs() + y.abs()) * 4. + offset).rem_euclid(1.);
        let colour = if m.enchant() != 0 && edge < 0.13 {
            rune.map(|c| c.saturating_add(38))
        } else if ring >= 0. && ring < m.tier() as f32 && ring.fract() < 0.42 && tiered {
            [236, 190, 100]
        } else { metal };
        let polish = 0.82 + m.quality() as f32 * 0.003;
        let k = if colour == metal && tiered { 0.57 } else { 0.89 };
        grain.rgb = std::array::from_fn(|i| (grain.rgb[i] as f32 * (1. - k) + colour[i] as f32 * k * polish) as u8);
    }
}

/// A change of section belongs to the blade and its fittings, never the wrist. The arrow still meets the string.
fn shape(parts: &mut [gem_matter::Part], w: Weapon, m: Option<Make>, act: Do, t: f32, arm: bool) {
    shape_at(parts, w, m, gem_matter::hands::grip(w.arm(), act, t), arm);
}

fn shape_at(parts: &mut [gem_matter::Part], w: Weapon, m: Option<Make>, (at, turn): (V, gem_matter::R), arm: bool) {
    static ALL: [OnceLock<Vec<bool>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let f = w.arm();
    // The barrel and solid hafts take the parts before the hand, including the weapon's heart.
    let separate = (arm && (w.info().balls > 0 || crate::weapon_mesh::separate_haft(f)))
        .then(|| gem_matter::hands::limb_anchors(f)[1]).flatten();
    let held = ALL[f as usize].get_or_init(|| {
        // A part can contain both the grip and the fingers. Leave any such joint at its authored size.
        let mut keep = vec![];
        for s in &plan(f).slots {
            let i = s.part as usize;
            if i >= keep.len() { keep.resize(i + 1, true); }
            keep[i] &= s.zone == gem_matter::Zone::Held;
        }
        keep
    });
    let (length, width) = gem_core::make::proportions(w, m);
    let resize = |v: V| {
        let V(x, y, z) = turn.back(v);
        turn.go(V(if w == Weapon::Bow { x } else { x * width }, y * width, z * length))
    };
    let original = if arm && w == Weapon::Bow { crate::weapon_mesh::bow_nock(parts) } else { None };
    for (i, p) in parts.iter_mut().enumerate() {
        if arm && !separate.map_or_else(|| held.get(i).copied().unwrap_or(false), |(palm, _)| i < palm) { continue; }
        p.at = at + resize(p.at - at);
        p.turn = gem_matter::R(resize(p.turn.0), resize(p.turn.1), resize(p.turn.2));
    }
    if arm && matches!(w, Weapon::Maul | Weapon::Greatsword)
        && let [Some((rear, _)), Some((lead, _))] = gem_matter::hands::limb_anchors(f)
    {
        // Follow each resized grip section as a unit so the weapon's proportions never stretch the hand.
        let [back, front] = gem_matter::hands::long_grips(f);
        let (before_rear, after_rear) = parts.split_at_mut(rear);
        for (arm, socket) in [(&mut before_rear[lead..], front), (after_rear, back)] {
            let shift = turn.2 * (socket * (length - 1.));
            for part in arm { part.at = part.at + shift; }
        }
    }
    // A resized stave moves the string. The fingers that draw it follow.
    if let Some(before) = original
        && let (Some(at), Some((palm, _))) = (crate::weapon_mesh::bow_nock(parts), gem_matter::hands::limb_anchors(f)[1])
    {
        for part in &mut parts[palm..] { part.at = part.at + (at - before); }
    }
}

fn idle_phase(still: f32, f: Figure) -> f32 { (still / span(f, Do::Idle).0.max(0.1)).fract() }
fn smooth(k: f32) -> f32 { let k = k.clamp(0., 1.); k * k * (3. - 2. * k) }

/// The authored contact beat divides the approach from the time it takes to bring the weapon home.
pub(crate) use gem_matter::hands::BLOW_LANDS;

pub(crate) fn stroke_phase(age: f32, wind: f32, recover: f32) -> f32 {
    if age < wind { age / wind * BLOW_LANDS }
    else { BLOW_LANDS + (age - wind) / recover * 4. / 7. }
}

/// A blow is held back to the side it will come from. The weapon goes there once its full weight is behind it, since until then it
/// comes down as a plain one. Either is drawn as far as a blow that is let go of goes on from.
pub(crate) fn charge_pose(p: &gem_core::Player, age: f32) -> (Do, f32) {
    use gem_core::tuning::guard::DRAWN;
    let to = p.held_motion();
    let keeps = matches!(p.weapon, Weapon::Greatsword | Weapon::Maul) && to == Do::Charge;
    (if age >= p.charge_time() && !keeps { to } else { Do::Attack }, (age / p.working_arm().windup).min(DRAWN) * BLOW_LANDS)
}

/// Scene pixels at one unit ahead, for each unit across, as the arms were framed.
const LENS: f32 = 430.;
/// Half of the view they were framed in, in those pixels.
const VIEW: (f32, f32) = (320., 180.);

/// How a figure in the hand is fitted into a view of another shape: as large both ways as the view is on the whole, its middle
/// as far across as it was framed, and its foot on the lower edge, which is where an arm comes in.
#[derive(Clone, Copy)]
pub(crate) struct Fit { scale: f32, by: (f32, f32), tan: (f32, f32) }
impl Fit {
    pub(crate) fn of(f: Figure, tan: (f32, f32)) -> Fit {
        let (x, y) = (tan.0 * LENS / VIEW.0, tan.1 * LENS / VIEW.1);
        let scale = (x * y).sqrt();
        Fit { scale, by: (middle(f) * (x - scale), scale * VIEW.1 / LENS - tan.1), tan }
    }
    /// The nearer `live` is to 1, the more it lies where the rules have it, which is the same in every window.
    fn in_blow(self, live: f32) -> Fit {
        Fit { scale: self.scale + (contact::SEEN - self.scale) * live, by: (self.by.0 * (1. - live), self.by.1 * (1. - live)), ..self }
    }
    /// From where it was framed to the eye's own space: ahead, to the right and up.
    pub(crate) fn put(&self, v: V) -> V { V(v.0, v.1 * self.scale + v.0 * self.by.0, v.2 * self.scale + v.0 * self.by.1) }
    fn unput(&self, v: V) -> V { V(v.0, (v.1 - v.0 * self.by.0) / self.scale, (v.2 - v.0 * self.by.1) / self.scale) }
    /// Where that is on the screen, -1 to 1 to the right and up.
    pub(crate) fn seen(&self, v: V) -> (f32, f32) { let p = self.put(v); (p.1 / p.0 / self.tan.0, p.2 / p.0 / self.tan.1) }
}
/// How much of a stroke's fit is the rules' own: all of it as long as the edge can touch somebody, and nothing at rest.
fn live_share(act: Do, u: f32) -> f32 {
    if !matches!(act, Do::Attack | Do::Open | Do::Charge | Do::Reap | Do::Fell | Do::Stir | Do::Dive) { return 0.; }
    let (from, to) = gem_matter::hands::live_span(act);
    let home = (to + 1. / 7.).min(1.);
    smooth(u / from * 2. - 1.) * (1. - smooth((u - to) / (home - to)))
}
/// How far the blow of a weapon reaches, as the rules have it: one in the hand that leads goes as far as the stroke it is in.
fn blow_reach(p: &gem_core::Player, w: Weapon) -> f32 {
    if w != p.weapon { return p.gear.info(w).reach * p.loot.get(w).map_or(1., |m| m.stats(w).reach); }
    if p.arms.charged() { p.working_arm().reach * arms::CHARGE_REACH }
    else if p.arms.heavy() { arms::stroke(w).2 * p.handling().reach }
    else { p.working_arm().reach }
}
/// Bring the point onto the blow's line at extension, then ease the grip back
/// through the authored recovery. The advance and the weapon's proportions stay in the pose.
fn follow_point(fit: Fit, tip: V, left: bool, lean: (f32, f32), u: f32) -> V {
    let (from, land, back) = (2. / 7., 3. / 7., 5. / 7.);
    let blend = smooth((u - from) / (land - from)) * (1. - smooth((u - land) / (back - land)));
    let V(ahead, right, up) = fit.put(tip);
    let side = if left { -1. } else { 1. };
    V(0., (ahead * lean.0.tan() * side - right) / fit.scale, (ahead * lean.1.tan() - up) / fit.scale) * blend
}

/// The barrel tip and its axes in the same frame used to draw the fitted model.
fn muzzle(cam: &Camera, f: Figure, w: Weapon, act: Do, t: f32, shift: V, left: bool, made: Option<Make>, remaining: u8) -> (V, gem_matter::R) {
    let (at, turn) = gem_matter::hands::grip(f, act, t);
    let V(x, y, z) = gem_matter::hands::chamber_mouth(f, remaining);
    let (length, width) = gem_core::make::proportions(w, made);
    let fit = Fit::of(f, cam.tan);
    let [eye, right, up, forward] = [cam.eye, cam.right, cam.up, cam.fwd].map(|v| V(v[0], v[1], v[2]));
    let side = if left { -1. } else { 1. };
    let into = |v| { let v = fit.put(v); forward * v.0 + right * (v.1 * side) + up * v.2 };
    (eye + into(at + turn.go(V(x * width, y * width, z * length)) + shift), gem_matter::R(into(turn.0), into(turn.1), into(turn.2)))
}

fn flash(out: &mut Grains, w: Weapon, at: V, axes: gem_matter::R, age: f32) {
    let (wide, colour) = match w {
        Weapon::Blunderbuss | Weapon::Ram => (1.4, [255, 169, 78]),
        Weapon::Caster => (0.65, [154, 223, 250]),
        Weapon::Surveyor => (0.9, [255, 197, 102]),
        _ => (0.85, [255, 182, 88]),
    };
    let burn = 1. - age;
    for (offset, size, rgb) in [
        (V(0., 0., 0.045), 0.14, [255, 236, 183]),
        (V(-0.055, 0.06, 0.12), 0.10, colour),
        (V(0.052, -0.07, 0.12), 0.10, colour),
        (V(0.02, 0., 0.24), 0.09, colour),
    ] {
        let point = at + axes.go(offset * (wide * (1. + 0.7 * age)));
        out.live.push(crate::grains::dot(point, size * wide * burn, 0, rgb, 255, V::default(), crate::grains::OF_FLAME, 0));
    }
}

/// Turn the weapon onto the point's line. The hand moves with the rigid grip.
fn pointed_grip((at, turn): (V, R), tip: V, by: V) -> Option<(V, R)> {
    if by == V::default() { return None; }
    let reach = tip - at;
    let from = aim(reach, turn.0);
    let to = aim(reach + by, from.0);
    let rotate = |v| to.go(from.back(v));
    Some((tip + by - rotate(reach), R(rotate(turn.0), rotate(turn.1), rotate(turn.2))))
}

/// How far to the right the middle of what is seen of it is, at one unit ahead.
fn middle(f: Figure) -> f32 {
    static ALL: [OnceLock<f32>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let (mut at, mut sum, mut n) = (vec![], 0., 0.);
        // A leg is nowhere to be seen until it does.
        for (act, t) in [(Do::Idle, 0.), (Do::Attack, 0.45)] {
            pose(f, act, t, &mut at);
            for s in &plan(f).slots {
                let v = at[s.part as usize].put(s.at);
                let (x, y) = (v.1 / v.0, v.2 / v.0);
                if v.0 > 0.05 && x.abs() < VIEW.0 / LENS && y.abs() < VIEW.1 / LENS { sum += x; n += 1.; }
            }
        }
        sum / f32::max(n, 1.)
    })
}

/// Changes with every place on it that takes fire or has burnt bare, and leaves the lowest eight bits to others.
fn alight(g: &Gear, w: Weapon) -> u32 { if g.blaze.on == w { (g.blaze.bare(w) as u32) << 8 | (g.blaze.lit as u32) << 20 } else { 0 } }
pub(crate) fn staff_head(p: &gem_core::Player) -> Option<Figure> {
    let (head, coals) = p.staff_head();
    let cup = if coals > 0 { Figure::CoalCup } else { Figure::EmptyCup };
    [Figure::HollowShoe, Figure::CrystalSight, Figure::BellFoot, cup, Figure::RuleBrace].get(head as usize).copied()
}

fn ready_weapon_offset(weapon: Weapon, f: Figure) -> (f32, f32) {
    if weapon.uses_shafts() { (0.02, 0.07) }
    else if matches!(weapon, Weapon::Greatsword | Weapon::Maul) { (0.32, 0.36) }
    else if weapon.needs_both_hands() { (0.32, 0.22) }
    else if crate::weapon_mesh::grip::hold(f).is_some() { (0.24, 0.20) }
    else { (0.24, 0.12) }
}

fn shaft_at(p: &gem_core::Player, weapon: Weapon, act: Do, u: f32) -> Option<(Figure, gem_matter::Part)> {
    if p.arms.arrows == 0 { return None; }
    let (figure, (at, turn)) = match weapon {
        Weapon::Bow => (Figure::Arrow.look(p.arms.head.min(8) as usize), gem_matter::hands::nocked(act, u)),
        Weapon::Crossbow => (Figure::CrossbowBolt, gem_matter::hands::bolt_in_rail(act, u)?),
        _ => return None,
    };
    Some((figure, gem_matter::Part { at, turn }))
}

/// The same profile on the string, in flight, and after striking a surface.
pub(crate) fn shaft(f: Figure, tail: V, turn: gem_matter::R, parts: &mut Vec<gem_matter::Part>) {
    mounted(f, Do::Idle, tail, turn, parts);
    slim_arrow(f, parts);
}

/// Narrow the rendered parts across the shaft. Its tip and nock still match the simulated line.
pub(crate) fn slim_arrow(f: Figure, parts: &mut [gem_matter::Part]) {
    if !crate::weapon_mesh::is_arrow(f) { return; }
    let Some(shaft) = parts.first().copied() else { return; };
    let axis = shaft.turn.2.norm();
    let slim = |v: V| {
        let along = axis * v.dot(axis);
        along + (v - along) * 0.62
    };
    for part in parts {
        part.at = shaft.at + slim(part.at - shaft.at);
        part.turn = gem_matter::R(slim(part.turn.0), slim(part.turn.1), slim(part.turn.2));
    }
}
pub(crate) fn mounted(f: Figure, act: Do, tail: V, turn: gem_matter::R, parts: &mut Vec<gem_matter::Part>) {
    pose(f, act, 0., parts);
    for p in parts { p.at = tail + turn.go(p.at); p.turn = turn.then(p.turn); }
}

/// A fitting follows the grip of the weapon that owns it, in either hand.
fn fitting_parts(p: &gem_core::Player, w: Weapon, act: Do, t: f32, parts: &mut Vec<gem_matter::Part>) -> Option<Figure> {
    fitting_at(p, w, gem_matter::hands::grip(p.gear.like(w).arm(), act, t), parts)
}

fn fitting_at(p: &gem_core::Player, w: Weapon, (at, turn): (V, R), parts: &mut Vec<gem_matter::Part>) -> Option<Figure> {
    let (head, open) = if w == Weapon::Staff { staff_head(p).map(|head| (head, false)) } else { p.gear.attachment(w) }?;
    shaped_fitting((head, open), w, p.shown(w), (at, turn), parts);
    Some(head)
}

fn shaped_fitting((head, open): (Figure, bool), w: Weapon, made: Option<Make>, (at, turn): (V, R), parts: &mut Vec<gem_matter::Part>) {
    mounted(head, if open { Do::Open } else { Do::Idle }, at, turn, parts);
    if made.is_some() || matches!(w, Weapon::Greatsword | Weapon::Maul) { shape_at(parts, w, made, (at, turn), false); }
}


/// How far a bare hand draws back and how far it goes forward.
pub(crate) fn fist_pose(p: &gem_core::Player, side: Hand, age: f32) -> (f32, f32) {
    use gem_core::fists::Blow;
    let leading = p.striking_fist() == Some(side);
    let blow = p.arms.hand_blow().filter(|_| p.act == Act::Attack);
    let (wind, recover) = p.swing_times();
    let reach = smooth(age / wind) * (1. - smooth((age - wind) / recover));
    match blow {
        Some(Blow::Shove) => (0., reach),
        Some(Blow::Power) if leading => ((1. - smooth(age / wind)) * 0.7, reach),
        Some(Blow::Punch) if leading => (0., reach * 0.85),
        _ if leading => (p.fist_charge().unwrap_or(0.), 0.),
        _ => (0., 0.),
    }
}

impl Hands {
    pub fn forget(&mut self) { self.held = None; self.since = -99.; self.draw = 0.; self.bow_loosed = None; self.lever = 0.; self.up = 0.; self.tight = [0.; 2]; self.parried = None; self.parry_contact = None; self.fired = None; self.muzzle = None; self.ready_shaft = None; self.pickup = None; self.worked = None; self.crossing = None; self.let_go = 0.; self.motion.forget_lead(); self.sinews.forget(); self.support_pass = None; self.torch_key = support::TORCH_KEYS; self.prepare_placement(None, &[], 0.); }

    /// The body of an arm, made again when what it holds or has on has changed.
    pub(crate) fn arm(&mut self, f: Figure, w: Option<Weapon>, p: &gem_core::Player, bled: u32) -> &Stamped {
        self.arm_in(f, w, p, bled, Hand::Left)
    }
    fn arm_in(&mut self, f: Figure, w: Option<Weapon>, p: &gem_core::Player, bled: u32, side: Hand) -> &Stamped {
        let g = &p.gear;
        let key = (f, f == Figure::ArmShield && side == Hand::Right);
        let made = w.and_then(|a| p.shown(a));
        let w = w.filter(|a| a.info().balls == 0);
        let loaded = gear::chamber(f, p);
        let now = (w.map_or(0, |w| g.nicked(w)), g.plates.as_ref().map_or(0, |q| q.1.worn) ^ (p.arms.lining as u32) << 24 ^ (loaded as u32) << 28, g.cracked && f == Figure::ArmLantern || w == Some(Weapon::Found), (w.map_or(0, |w| g.look_of(w) | alight(g, w)), g.shield_in(side).filter(|_| f == Figure::ArmShield).map_or(0, |b| b.rev)), bled, p.limbs.look(), made);
        let k = self.arms.iter().position(|a| a.0 == key).unwrap_or_else(|| { self.arms.push((key, (u32::MAX, 0, false, (0, 0), 0, 0, None), Stamped::new(Body::default()))); self.arms.len() - 1 });
        if self.arms[k].1 != now { let mut b = if f == Figure::ArmShield { gem_core::shields::hand_in(g, side, self.revs) } else { gear::hand(f, w, g, self.revs) }; if let Some(m) = made { inlay(&mut b, f, m); } gear::load(&mut b, f, loaded); gem_core::limbs::dress(&mut b, f, &p.limbs); gem_core::seen::clear_grip_limbs(f, &mut b); gear::bloody(&mut b, bled, p.limbs.bleeds()); self.revs = b.rev; self.arms[k] = (key, now, Stamped::new(b)); }
        &self.arms[k].2
    }

    /// Flames from every place on the blade that is alight, and none from where it has burnt off.
    fn burns(&mut self, f: Figure, p: &gem_core::Player, cam: &Camera, out: &mut Grains, dt: f32) {
        let lit = p.gear.blaze.lit;
        // What was taken up burns itself, and the fist around it does not.
        let of = p.gear.piece.as_ref().filter(|_| self.held == Some(Weapon::Found)).map_or(f, |k| k.figure);
        // In order along it, one tongue to a place.
        let along = p.gear.along(of, p.weapon);
        let mut at: Vec<(u8, V)> = plan(of).slots.iter().zip(along.iter()).filter(|(_, a)| **a != gem_core::blaze::NONE && lit >> **a & 1 == 1).step_by(3).map(|(s, a)| (*a, out.in_hand(s.part, s.at))).collect();
        at.sort_by_key(|a| a.0);
        self.bed.clear();
        self.bed.extend(at.iter().map(|a| a.1));
        if self.bed.is_empty() { return; }
        let mid = self.bed.iter().fold(V::default(), |a, b| a + *b) * (1. / self.bed.len() as f32);
        for b in &mut self.bed { *b = *b - mid; }
        let fuel = Fuel { of: p.blade_film(), much: 1., wide: 0.035, on: None };
        self.blaze.burn(&Source { key: 1, fuel, air: 1., at: [mid.0, mid.1, mid.2], bed: &self.bed, draught: (0., 0.), restless: if cam.calm { 0.3 } else { 1. }, fine: 0.7, row: lit.count_ones() as usize, gives: &[] }, dt);
        self.blaze.draw(1, cam.eye, 0.7, &mut out.live);
    }

    /// The body of what was taken up, made again when it has changed.
    fn piece(&mut self, g: &Gear) -> Option<(Figure, &Stamped)> {
        let k = g.piece.as_ref()?;
        let left = k.body.skin.iter().enumerate().filter(|(_, s)| s.held).fold(0u32, |h, (i, _)| h.wrapping_mul(31).wrapping_add(i as u32));
        let now = (g.nicked(Weapon::Found), left, false, (g.look_of(Weapon::Found), (g.blades[Weapon::Found as usize].char * 20.) as u32), alight(g, Weapon::Found), 0, None);
        if self.found.as_ref().is_none_or(|f| (f.0, f.1) != (now, k.figure)) { let (f, b) = in_hand(g, self.revs)?; self.revs = b.rev; self.found = Some((now, f, Stamped::new(b))); }
        self.found.as_ref().map(|f| (f.1, &f.2))
    }

    pub(crate) fn lower_for_fitting(&mut self) {
        self.grips.clear();
        self.flame = None;
        self.held = None;
        self.up = 0.;
        self.rest = 0.;
        self.tight = [0.; 2];
        self.motion = strap::Motion::default();
        self.pickup = None;
    }

    /// `size`: the scene in pixels. `time`: between steps, like the camera.
    pub fn hold(&mut self, w: &World, events: &[Event], cam: &Camera, out: &mut Grains, size: (f32, f32), time: f32, dt: f32, bob: bool, flashes: bool, casting: Option<(gem_core::Item, u8)>) {
        self.grips.clear();
        self.flame = None;
        self.sinews.begins();
        if self.who != w.delver { self.who = w.delver; self.arms.clear(); }
        let p = &w.player;
        for e in events.iter().copied() {
            if let Some((seat, draw)) = e.bow_release() && seat == w.seated() {
                self.bow_loosed = Some((time, draw));
            }
            if let Some((seat, hand, weapon)) = e.parry() && seat == w.seated() {
                self.parried = Some((weapon, hand, time, e.n));
            }
            if let Some((seat, verb)) = e.bare_power() && seat == w.seated() { self.worked = Some((verb, time)); }
            if e.shooter() == Some(w.seated()) && let Some(weapon) = Weapon::from_index(e.n as usize) {
                self.fired = Some((weapon, if e.left_shot() { Hand::Left } else { Hand::Right }, time));
            }
        }
        if p.climbing() || p.motion.swim {
            self.motion.stows = Default::default();
            self.returning = [None; 2];
            self.pickup = None;
            let bled = (p.wounds.of(Ail::Bleed) * 8.).ceil() as u32;
            let phase = if p.climbing() { p.z * 5. } else { cam.stride * TAU };
            let stroke = phase.sin();
            for (f, side) in [(Figure::ArmSatchelLeft, -1.), (Figure::ArmSatchelRight, 1.)] {
                let grip = if p.climbing() { V(0.65, 0.20 * side, -0.02 + side * stroke * 0.11) }
                    else { V(0.54 + side * stroke * 0.16, 0.25 * side, -0.25 + side * stroke * 0.06) };
                out.held(f, self.arm(f, None, p, bled), Do::Idle, 0., grip, cam, 0., 0.);
            }
            return;
        }
        if let Some(work) = p.using {
            self.motion.stows = Default::default();
            self.returning = [None; 2];
            self.pickup = None;
            self.use_item(w, work, cam, out);
            self.up = 1.;
            self.lamp = 0.;
            return;
        }
        if let Some((item, force)) = casting.or_else(|| w.hand_out(w.seated()).map(|i| (i, 0))) {
            self.motion.stows = Default::default();
            self.returning = [None; 2];
            self.pickup = None;
            let draw = force.saturating_sub(1) as f32 * 0.5;
            self.cast = (self.cast + dt * 10.).min(1.);
            let raise = smooth(self.cast);
            let arm = Figure::ArmSatchelRight;
            let body = self.arm(arm, None, p, 0);
            let mut parts = Vec::new();
            let at = if force == 0 { V(0.80, 0.22, -0.25 - 0.31 * (1. - raise)) }
                else { V(0.68 - 0.22 * draw, 0.30 + 0.10 * draw, -0.28 + 0.15 * draw - 0.33 * (1. - raise)) };
            out.held(arm, body, Do::Idle, 0., at, cam, 0., 0.);
            let figure = gem_core::lying::look(item as usize, &w.lore.tint);
            let item_at = V(0.13, 0., 0.11);
            gem_core::lying::posed(figure, V::default(), gem_matter::yaw(0.3), &mut parts);
            for q in &mut parts {
                let k = 0.68;
                q.at = item_at + q.at * k;
                q.turn = gem_matter::R(q.turn.0 * k, q.turn.1 * k, q.turn.2 * k);
            }
            out.held_as_on(arm, figure, &Body::default(), &parts, at, cam, 0., 0., false);
            return;
        }
        self.cast = 0.;
        let hand = p.weapon_hand();
        let placing_hand = Hand::ALL.map(|side| self.placing(side));
        let placing = placing_hand[hand.index()];
        let staff_planted = w.planted_staff().is_some();
        let visible = p.visible_weapon_in(hand).is_some();
        let working_long = p.has_two_handed_weapon() && !matches!(p.act, Act::Idle | Act::Walk | Act::Run);
        let clear = Hand::ALL.map(|side| !placing_hand[side.index()]
            && !working_long
            && !matches!(p.act, Act::Kick | Act::Hurt | Act::Dead)
            && (p.act != Act::Attack || side != hand));
        self.motion.stows.step(p, dt, clear);
        let stowing = Hand::ALL.map(|side| self.motion.stow_frame(side));
        let putting = Hand::ALL.map(|side| stowing[side.index()].is_some());
        let other = p.visible_weapon_in(hand.other());
        let dual = other.is_some_and(|off| !off.needs_both_hands() && !p.weapon.needs_both_hands());
        let from_floor = events.iter().any(|e| e.mob.is_none()
            && e.floor_pickup().is_none_or(|pickup| pickup.seat == w.seated())
            && (e.kind == Ev::WeaponGet && e.n == p.weapon as usize as f32 || p.weapon == Weapon::Found && e.kind == Ev::Rearm));
        let off = other.filter(|w| (dual || !visible && !w.needs_both_hands()) && p.act != Act::Dead
            && !(*w == Weapon::Staff && staff_planted));
        if let Some((draw, u)) = self.motion.pass(p, dt, !placing_hand.contains(&true) && !staff_planted) {
            (self.held, self.up, self.since) = (Some(p.weapon), 1., -99.);
            self.returning = [None; 2];
            self.pickup = None;
            self.still += dt;
            if draw.weapon.needs_both_hands() { self.pass_long_weapon(draw, u, p, cam, out); }
            else { self.pass_weapons(draw, u, p, cam, out); }
            return;
        }
        if !dual { self.returning = [None; 2]; }
        let already_out = self.motion.observe(p, self.held, from_floor, off, dt);
        if dual && already_out && self.held != Some(p.weapon) {
            // Both are already out. The stroke starts in the hand that took the input.
            (self.held, self.up, self.since) = (Some(p.weapon), 1., -99.);
        }
        if !already_out && visible && self.held == Some(p.weapon) { self.up = 0.; }
        if self.held.is_none() { self.held = Some(p.weapon); }
        let mut away = self.held != Some(p.weapon) || p.act == Act::Dead;
        self.up = (self.up + if away { -dt / 0.17 } else { dt / 0.29 }).clamp(0., 1.);
        if away && self.up == 0. && p.act != Act::Dead { self.held = Some(p.weapon); self.since = -99.; away = false; }
        if visible && let Some(found) = self.motion.take_floor(hand, p.weapon) {
            self.pickup = Some(floor::Pickup::new(found, p, &mut self.revs));
        }
        let mut to_grip = None;
        let mut lifting = None;
        let at_floor = visible && self.pickup.as_ref().is_some_and(|pickup| pickup.matches(w.seated(), hand, p.weapon));
        if let Some(phase) = self.motion.lead_phase() {
            use strap::DrawPhase;
            let (weapon, up, putting) = match phase {
                DrawPhase::Stow(old, _, u) => {
                    if at_floor { lifting = Some((0., 0.)); }
                    (old, 1. - u, true)
                }
                DrawPhase::Reach(u) if at_floor => { lifting = Some((u, 0.)); (p.weapon, 1., false) }
                DrawPhase::Raise(u) if at_floor => {
                    if u < 1. { lifting = Some((1., u)); }
                    (p.weapon, 1., false)
                }
                DrawPhase::Reach(u) => { to_grip = Some(u); (p.weapon, 0., false) }
                DrawPhase::Raise(u) => (p.weapon, u, false),
            };
            if self.held != Some(weapon) { self.since = -99.; }
            (self.held, self.up, away) = (Some(weapon), up, putting);
        }
        let reaching = lifting.is_some();
        if !reaching { self.pickup = None; }
        if placing { self.up = 0.; }
        let (draw_hand, draw_shift, draw_turn, draw_tilt) = self.motion.frame(away, hand, 1. - smooth(self.up));
        let left = draw_hand == Hand::Left;
        let Some(weapon) = self.held else { return };
        let caught = self.parried.filter(|&(of, by, _, _)| of == weapon && by == draw_hand && !away);
        let deflected = caught.filter(|&(_, _, at, _)| {
            matches!(p.act, Act::Idle | Act::Walk | Act::Run) && (0. ..parry::RECOVER).contains(&(time - at))
        });
        let resting = deflected.is_none() && !away && !reaching && p.rests_two_handed_weapon();
        self.rest = (self.rest + if resting { dt * 6. } else { -dt * 11. }).clamp(0., 1.);
        let rest = smooth(self.rest);
        let dropped = away && !p.weapons.contains(&weapon);
        let long_grip = weapon != Weapon::Bow && weapon.needs_both_hands();
        let present = visible && !placing && to_grip.is_none() && (!reaching || away) && !dropped && (long_grip || self.rest < 0.99);
        let held = Hand::ALL.map(|side| present && (side == draw_hand || weapon.needs_both_hands()) || off.is_some() && side == hand.other());
        for (tight, far) in self.tight.iter_mut().zip(w.weapon_clearance(held)) {
            let tucked = 1. - (far - contact::HAND_NEAR) / (contact::HAND_ROOM - contact::HAND_NEAR);
            *tight = tucked.clamp(0., 1.).max(*tight - dt * 8.);
        }
        let pull = |tight| { let n = smooth(tight); V(-0.50 * n, 0., -0.14 * n) };
        let main_tight = self.tight[draw_hand.index()];
        let main_tight = if weapon.needs_both_hands() { main_tight.max(self.tight[draw_hand.other().index()]) } else { main_tight };
        let mut act_t = p.swing_view_age(time - w.time);
        if weapon == p.weapon && !away { act_t = crossing::goes_on(&mut self.let_go, p, act_t); } else { self.let_go = 0.; }
        if p.act == Act::Attack && weapon == p.weapon { self.since = time - act_t.min(time); }

        // The hands trail behind the eyes, and roll with the feet. In pixels, then in units at arm's length.
        self.still += dt;
        let gait = if bob && p.vz == 0. && !p.motion.slide { cam.gait } else { 0. };
        let step = cam.stride * TAU / 2.;
        let (bx, by) = (step.sin() * 11. * gait, (step * 2.).cos() * 5. * gait + 3. * gait);
        let breath = (self.still * 1.7).sin() * 1.6;
        let sway = (-cam.swing.0 * 7., cam.swing.1 * 6.);
        let sink = (cam.pitch * 14.).clamp(-10., 10.);
        let k = 0.75 / LENS;
        // A shaken arm hangs, and will not be held still; a cut one shows it.
        let shaken = p.wounds.of(Ail::Arm);
        let sag = shaken * (0.10 + if bob && !cam.calm { (self.still * 21.).sin() * (self.still * 13.).sin() * 0.004 } else { 0. });
        let bled = (p.wounds.of(Ail::Bleed) * 8.).ceil() as u32;
        // A drawn weapon rests in the same place before and after its hand takes the lead.
        let drift = V(0., (bx + sway.0) * k, -(by + breath + sway.1 + sink) * k - sag);
        let ready_turn = sway.0 * 0.003 + gait * step.sin() * 0.017;
        let ready_tilt = sway.1 * 0.003 - breath * 0.018;
        // An arm that is worked out lags behind the eyes by its own weight, and nothing of that is put on top of it.
        let as_posed = 1. - self.sinews.seen();
        let (ready_turn, ready_tilt) = (ready_turn * as_posed, ready_tilt * as_posed);

        let (info, like) = (p.gear.info(weapon), p.gear.like(weapon));
        let t = time - self.since;
        let gun = info.balls > 0;
        let (wind, recover) = if weapon == p.weapon { p.swing_times() } else { (info.windup, info.recovery) };
        let whole = wind + recover;
        let f = like.arm();
        let planted = weapon == Weapon::Staff && staff_planted;
        let bow = weapon == Weapon::Bow;
        let crossbow = weapon == Weapon::Crossbow;
        if !bow || away || p.act == Act::Hurt || p.arms.draw > 0. { self.bow_loosed = None; }
        let (release, nocking) = self.bow_loosed.map_or((None, None), |(at, draw)| {
            let age = (time - at).max(0.);
            let recovery = (p.ready_at - at).clamp(0.28, 0.65);
            let loose = if p.arms.arrows > 0 { recovery * 0.46 } else { 0.38 };
            if age < loose { (Some((draw, age / loose)), None) }
            else if p.arms.arrows > 0 && age < recovery { (None, Some((age - loose) / (recovery - loose))) }
            else { (None, None) }
        });

        let (guard, jolt, side) = deflected.map_or((0., 0., 0.), |(_, _, at, side)| {
            let (guard, jolt) = parry::catch(time - at);
            (guard, jolt, side)
        });
        let counter = caught.filter(|_| p.act == Act::Attack && p.arms.quick && weapon == p.weapon)
            .and_then(|(_, _, at, side)| parry::riposte(time - t - at, t, wind).map(|(raise, jolt, share)| ((raise, share), (jolt * share, side))));
        if away || p.act == Act::Attack { self.lever = 0.; }
        else if p.arms.beat < 2 && matches!(weapon, Weapon::Maul | Weapon::Bill | Weapon::Flail | Weapon::Pick | Weapon::Axe)
            && events.iter().any(|e| e.levered_piece() && e.swinging_seat() == Some(w.seated()) && e.n as usize == weapon as usize)
        { self.lever = time + arms::LEVER; }
        let (act, u) = if bow {
            // With a shaft on the string, follow the pull. A let-down is slower than a loose.
            if release.is_some() || nocking.is_some() { self.draw = 0.; }
            else if p.arms.draw > 0. && !away { self.draw = p.arms.draw; }
            else { self.draw = (self.draw - dt * 5.).max(0.); }
            (Do::Cast, self.draw)
        } else if crossbow {
            crossbow::phase(p, !away, t - wind)
        } else if p.act == Act::Parry && weapon == p.weapon {
            (Do::Carry, p.parry_raise_at(act_t))
        } else if guard > 0. { (Do::Carry, guard) }
        else if p.act == Act::Charge && weapon == p.weapon {
            charge_pose(p, act_t)
        } else if weapon == Weapon::Bailiff && p.arms.load > 0. { (Do::Open, (1. - p.arms.load / (arms::LOAD * p.handling().recovery)).clamp(0., 1.)) }
        else if weapon == Weapon::Maul && p.arms.wedged { (Do::Kneel, 1.) }
        else if time < self.lever { (Do::Rise, 1. - (self.lever - time) / arms::LEVER) }
        else if weapon == Weapon::Greatsword && p.act == Act::Kick { (Do::Attack, (p.act_t / p.kick_windup() * 3. / 7.).min(1.)) }
        else if t >= whole { (Do::Idle, 0.) }
        else if gun && !p.arms.heavy() {
            let shot = t - wind;
            let kick = span(f, Do::Attack).0;
            let braced = weapon == Weapon::Surveyor && p.arms.steadied;
            if shot < 0. && braced { (Do::Carry, (t / wind).clamp(0., 1.)) }
            else if shot < 0. { (Do::Idle, 0.) }
            else if shot < kick { (if braced { Do::Kneel } else { Do::Attack }, shot / kick) }
            else if matches!(weapon, Weapon::Bailiff | Weapon::Ram | Weapon::Caster) { (Do::Idle, 0.) }
            else {
                let ready = if braced { 0.13 } else { 0. };
                if shot < kick + ready { (Do::Rise, (shot - kick) / ready) }
                else { (Do::Open, ((shot - kick - ready) / (recover - kick - ready).max(0.1)).min(1.)) }
            }
        } else {
            // The figure's own blow lands at 3/7. Stretch the windup and follow-through separately.
            let action = p.blow_motion(weapon);
            (action, stroke_phase(t, wind, recover))
        };
        let kicking = p.act == Act::Kick;
        let stowed = bow && kicking;
        // What the hands hold sinks and swings out while the other end of the body is at work.
        let plant = p.kick_windup();
        let kicked = if kicking { smooth(act_t / plant) * (1. - smooth((act_t - plant) / (kick::LASTS - plant))) } else { 0. };
        // The arm goes out of its way to what the blow is meant for, as the rules have it, and comes back; what stops it throws it back.
        let drawing = p.act == Act::Charge && !away && weapon == p.weapon;
        let view = cam;
        let goes = if gun || crossbow || drawing { 0. } else { returning::reach(t, wind, recover) };
        let settle_age = if drawing { u / BLOW_LANDS * wind } else { t };
        let mut settled = 1. - returning::away_from_ready(settle_age, wind, recover);
        if p.act == Act::Attack && weapon == p.weapon && matches!(weapon, Weapon::Greatsword | Weapon::Maul)
            && let Some(left) = p.swing.rebound_left(t, wind, recover)
        {
            // The grip comes back to the shoulder as soon as the edge recoils.
            settled = 1. - returning::away_from_ready(p.swing.met, wind, recover) * left.powi(2);
        }
        let u = if matches!(act, Do::Attack | Do::Open | Do::Stir | Do::Dive | Do::Charge | Do::Reap | Do::Fell) && !gun && !crossbow && !drawing {
            p.swing.rebound(t, wind, recover, BLOW_LANDS).unwrap_or(u)
        } else { u };
        // A hand that changes its mind while it holds a blow back carries the weapon across, and lets go from wherever that is.
        self.crossing = if away || weapon != p.weapon { None } else { crossing::Crossing::follow(self.crossing, p, f, (act, u), (time, act_t)) };
        let left_u = u;
        let u = power::gathers(p, f, act, u, t - wind, recover);
        // While the edge can touch somebody the hand neither sways nor keeps anything of its place at rest.
        let live = if gun || crossbow || kicking { 0. } else { live_share(act, u) };
        let fit = Fit::of(f, view.tan).in_blow(live);
        settled *= 1. - live;
        let (jolt, side) = counter.map_or((jolt, side), |(_, knock)| knock);
        let turn = draw_turn + settled * ready_turn - side * jolt * 0.14;
        // Long barrels settle toward the firing side when the other hand brings up a light.
        let (rest_low, rest_side, rest_tilt) = if gun && long_grip { (0.18, 0.19, 0.10) }
            else if long_grip { (0.66, 0.12, 0.30) } else { (0.86, 0.12, 0.30) };
        let tilt = draw_tilt + settled * ready_tilt - rest * rest_tilt - 0.11 * jolt;
        let low = kicked * 0.10 + rest * rest_low;
        let lit = p.blade_lit_until > time && !gun;
        let (closer, lift) = ready_weapon_offset(weapon, f);
        let shift = drift * (1. - live) + V(-closer * settled - 0.15 * jolt, rest * rest_side, settled * lift - low) + draw_shift + pull(main_tight);
        let thrust = (weapon == p.weapon && matches!(act, Do::Attack | Do::Open | Do::Charge) && t < whole && !drawing)
            .then(|| p.thrust_shape()).flatten();
        let aligned = thrust.filter(|_| counter.is_none()).and_then(|thrust| {
            let tip = thrust.tip(u);
            let by = follow_point(fit, tip + shift, left, p.swing.lean, u);
            pointed_grip(gem_matter::hands::grip(f, act, u), tip, by)
        });
        let aligned = aligned.or_else(|| power::staff(f, act, u, p.craft.spell));
        let blade = !gun && !crossbow && !bow && !kicking;
        let crosses = self.crossing.and_then(|c| c.under_way(time)).or_else(|| crossing::homing(f, act, u)).filter(|_| blade && counter.is_none());
        let aligned = crosses.map(|c| crossing::grip(f, c, left_u, aligned.unwrap_or_else(|| gem_matter::hands::grip(f, act, u)))).or(aligned);
        let grip = aligned.or_else(|| counter.map(|(guard, _)| gem_matter::hands::melee_grip(f, act, u, Some(guard))));
        let lean = if thrust.is_some() { (0., 0.) } else { p.swing.lean };
        self.returning[draw_hand.index()] = (dual && present && !away && !gun && t < whole
            && matches!(act, Do::Attack | Do::Open | Do::Charge | Do::Reap | Do::Fell | Do::Stir | Do::Dive) && p.act != Act::Charge)
            .then_some(returning::Stroke { weapon, motion: act, began: self.since, timing: (wind, recover), contact: p.swing,
                lean: p.swing.lean, thrust });
        let cam = &view.turned(lean.0 * goes + turn - view.swing_heading, lean.1 * goes + tilt);
        if dropped && !placing {
            let f = Figure::ArmSatchelRight;
            let grip = V(0.72, 0.25, -0.28) + draw_shift;
            out.held_on(f, self.arm(f, None, p, bled), Do::Idle, 0., grip, cam, 0., 0., left);
        }
        let (glow, hot) = (if lit { 0.1 } else { 0. }, if gun { 0. } else { p.blade_glows(time) });
        let made = p.shown(weapon);
        if let Some((pickup, phase)) = self.pickup.take().zip(lifting) {
            let dressed = (!away).then(|| (self.arm(f, Some(weapon), p, bled), made));
            pickup.draw(away, f, act, u, shift, cam, left, out, phase, dressed);
            self.pickup = Some(pickup);
        }
        if let Some(u) = to_grip.filter(|_| !placing) {
            let mut parts = std::mem::take(&mut out.spare[0]);
            pose(f, Do::Idle, 0., &mut parts);
            if weapon.needs_both_hands() { strap::release_grip(f, &mut parts, 1., draw_shift); }
            let arc = 4. * u * (1. - u);
            let reach = shift + V(0.08, 0., 0.20) * arc;
            out.held_grip_limbs_open(f, &parts, reach, cam, left, [1., 1. - smooth(u)]);
            out.spare[0] = parts;
        }
        let shaped = made.is_some() || matches!(weapon, Weapon::Greatsword | Weapon::Maul);
        let mut string = None;
        let mut carried = None;
        let shows = present && !planted && !stowed;
        let bones = (self.simulated && shows && weapon == Weapon::Sword && f == Figure::ArmSword && weapon == p.weapon && !away && !dual && out.sleeved(1)).then(|| {
            use sinews::{Does, Now};
            let now = |does, age| Some(Now { does, age, wind, recover });
            let now = if counter.is_some() || kicking || reaching || p.act == Act::Dead { None }
                else if p.act == Act::Parry { now(Does::Wards, act_t) }
                else if guard > 0. { now(Does::Caught(guard), 0.) }
                else if drawing {
                    let (wind, recover) = if act == Do::Attack { p.plain_times() } else { p.charged_times() };
                    matches!(act, Do::Attack | Do::Charge | Do::Reap).then_some(Now { does: Does::Draws(act), age: act_t, wind, recover })
                }
                else if t >= whole { now(Does::Rests, 0.) }
                // What is answered with is still drawn as it is posed.
                else if matches!(act, Do::Attack | Do::Stir | Do::Charge | Do::Reap | Do::Open) && !p.arms.quick { now(Does::Strikes(act), t) }
                else { None };
            let strikes = (p.act == Act::Attack).then_some((t, wind));
            let seat = w.seated();
            let felt = sinews::Felt { struck: w.blow_met(), caught: events.iter().find_map(|e| e.parry().filter(|q| *q == (seat, draw_hand, weapon)).map(|_| e.n.clamp(-1., 1.) * if left { -1. } else { 1. })),
                hurt: events.iter().find(|e| e.kind == gem_core::Ev::Hurt && p.act == Act::Hurt).map(|e| {
                    let (x, y) = (e.x - p.x, e.y - p.y);
                    let (s, c) = p.face.sin_cos();
                    (y * c - x * s) / x.hypot(y).max(0.1) * if left { -1. } else { 1. }
                }) };
            let goes = trunk::Goes { eyes: (view.yaw - view.swing_heading, view.pitch), goes: V(p.vx, p.vy, p.vz), stride: view.stride, gait: if view.calm { 0. } else { gait }, since: time - w.time, left };
            self.sinews.step(p, f, weapon, made, now, strikes, (time, dt), 1. - 0.5 * shaken, felt, (goes, thrust.map(|t| (t, p.swing.lean, left))))
        }).flatten();
        if shows && bones.is_none() { self.sinews.posed(); }
        let posed = (fit, grip, shift);
        let own = bones.map(|own| {
            // The arm hangs by itself where it is hurt and stays behind by its weight. What it breathes, and how low it is held, moves it as well.
            let moved = V(0., 0., -(breath + sink) * k) * (1. - live) + V(0., 0., -low) + draw_shift + pull(main_tight);
            sinews::Shown::new(own, (fit, grip.unwrap_or_else(|| gem_matter::hands::grip(f, act, u)), shift), moved)
        });
        let (fit, grip, shift) = own.map_or(posed, |own| (own.fit, Some((own.at, own.turn)), V::default()));
        out.fit = Some(fit);
        // One that is only held back is at rest. The less room there is, the more it stays in front of the wall.
        let deep = if p.act == Act::Charge && weapon == p.weapon { 0. } else { live * (1. - main_tight) };
        out.strike = Strike::of(f, act, grip.unwrap_or_else(|| gem_matter::hands::grip(f, act, u)),
            gem_core::make::proportions(weapon, made).0, blow_reach(p, weapon), deep);
        if present && !planted && !stowed {
            if guard > 0. && events.iter().any(|e| e.parry() == Some((w.seated(), draw_hand, weapon))) {
                self.parry_contact = parry::contact(f, weapon, u, own.and(grip), shift, (cam, if own.is_some() { fit } else { Fit::of(f, cam.tan) }), left, side, made);
            }
            let drawn = floor::HandPose { f, act, u, shift: posed.2, left };
            let fitted = grip.or_else(|| (live > 0.).then(|| gem_matter::hands::grip(f, act, u)));
            self.last_held[draw_hand.index()] = Some(if let Some((at, turn)) = fitted {
                let part = Grains::fitted_part(fit, gem_matter::Part { at, turn }, shift, cam, left);
                place::Seen::at(w.seated(), weapon, drawn, part, made)
            } else { place::Seen::new(w.seated(), weapon, drawn, cam, made) });
            let support_stowing = putting[draw_hand.other().index()];
            let open = if !long_grip { 0. }
                else if support_stowing { 1. }
                else { self.motion.support_open(away, self.up, rest) };
            let b = self.arm(f, Some(weapon), p, bled);
            if bow || shaped || grip.is_some() || long_grip {
                let mut parts = std::mem::take(&mut out.spare[0]);
                let mut fingers = 0.;
                if let Some((draw, age)) = release { gem_matter::hands::bow_release(draw, age, &mut parts); }
                else if let Some(phase) = nocking { (carried, fingers) = gem_matter::hands::bow_nocking(phase, &mut parts); }
                else if gun && made.is_some() {
                    gem_matter::hands::shaped_gun(f, act, u, gem_core::make::proportions(weapon, made), &mut parts);
                } else if let Some((c, grip)) = crosses.zip(aligned) { crossing::pose(f, (c, left_u), act, u, grip, &mut parts); }
                else if let Some(grip) = aligned { gem_matter::hands::regripped(f, act, u, grip, &mut parts); }
                else if let Some((guard, _)) = counter { gem_matter::hands::riposte(f, act, u, guard, &mut parts); }
                else { pose(f, act, u, &mut parts); }
                let before = carried.and_then(|_| crate::weapon_mesh::bow_nock(&parts));
                if shaped {
                    if let Some(grip) = posed.1 { shape_at(&mut parts, weapon, made, grip, true); }
                    else { shape(&mut parts, weapon, made, act, u, true); }
                }
                if bow { string = crate::weapon_mesh::bow_nock(&parts); }
                if let (Some(shaft), Some(from), Some(to)) = (&mut carried, before, string) { shaft.at = shaft.at + to - from; }
                if long_grip {
                    let shift = draw_shift + V(0., 0., if support_stowing { 1. } else { 0. });
                    strap::release_grip(f, &mut parts, open, shift);
                }
                if let Some(own) = own {
                    let (at, turn, joints) = own.arm(if own.whole() { None } else { out.posed_arm(f, &parts, 1) });
                    let hold = crate::weapon_mesh::grip::Hold::Sword;
                    out.holds(HoldAt { hold, grip: gem_matter::moves::Grip { at, turn }, side: 1, open: own.open() }, joints, crate::weapon_mesh::grip_width(f, &parts), cam, left);
                    own.carry(posed.1.unwrap_or_else(|| gem_matter::hands::grip(f, act, u)), &mut parts);
                    out.grown = Some(own.grown());
                    out.held_mesh(f, f, b, &parts, shift, cam, glow, hot, left, 0);
                    out.grown = None;
                } else if crossbow { out.held_crossbow_on(b, &parts, shift, cam, left, open, (act, u), (glow, hot)); }
                else if nocking.is_some() {
                    out.held_bow_nocking_on(b, &parts, shift, cam, left, (fingers, carried.map(|p| p.at)), (glow, hot));
                } else { out.held_gripping_on(f, f, b, &parts, shift, cam, glow, hot, left, open); }
                out.spare[0] = parts;
            } else { out.held_on(f, b, act, u, shift, cam, glow, hot, left); }
            if gun && let Some((of, by, at)) = self.fired && (of, by) == (weapon, draw_hand)
                && (0. ..0.065).contains(&(time - at))
            {
                let (V(x, y, z), axes) = muzzle(cam, f, weapon, act, u, shift, left, made, p.arms.loaded);
                self.muzzle = Some([x, y, z]);
                if flashes && !cam.calm { flash(out, weapon, V(x, y, z), axes, (time - at) / 0.065); }
            }
        }
        if present && let (Weapon::Found, Some(k)) = (weapon, &p.gear.piece) {
            let (at, to) = grip.unwrap_or_else(|| gem_matter::hands::grip(f, act, u));
            let parts = in_grip(k.figure, k.grip, at, to, NEARER);
            if let Some((of, b)) = self.piece(&p.gear) { out.held_as_on(f, of, b, &parts, shift, cam, glow, hot, left); }
        }
        // On whatever was drawn last, which is what the hand holds.
        self.blaze.begin();
        if present && p.gear.blaze.lit != 0 && !gun && !planted && !stowed && weapon == p.weapon { self.burns(f, p, cam, out, dt); }

        if present && !planted {
            let mut parts = std::mem::take(&mut out.spare[0]);
            if let Some(head) = fitting_at(p, weapon, grip.unwrap_or_else(|| gem_matter::hands::grip(f, act, u)), &mut parts) {
                out.held_as_on(f, head, self.arm(head, None, p, 0), &parts, shift, cam, glow, hot, left);
            }
            out.spare[0] = parts;
        }
        let arrow = if nocking.is_some() {
            carried.map(|pose| (Figure::Arrow.look(p.arms.head.min(8) as usize), pose))
        } else {
            shaft_at(p, weapon, act, u).map(|(figure, mut pose)| {
                if let Some(at) = string { pose.at = at; }
                (figure, pose)
            })
        };
        if present && !stowed && release.is_none() && let Some((figure, pose)) = arrow {
            let mut parts = std::mem::take(&mut out.spare[0]);
            shaft(figure, pose.at, pose.turn, &mut parts);
            out.held_as_on(f, figure, self.arm(figure, None, p, 0), &parts, shift, cam, 0., 0., left);
            if nocking.is_none() {
                self.ready_shaft = Some(crate::scene::ReadyShaft { seat: w.seated(), figure,
                    pose: Grains::held_part(f, pose, shift, cam, left) });
            }
            out.spare[0] = parts;
        }
        (out.fit, out.strike) = (None, None);
        let working = self.worked.filter(|_| !reaching).and_then(|(verb, at)| power::bare(p, verb, time - at))
            .filter(|(side, _)| !placing_hand[side.index()] && !putting[side.index()]);
        if let Some((side, bare)) = working {
            fists::draw(out, view, side, self.arm(fists::figure(side), None, p, bled), drift, bare);
        }
        if p.unarmed() && p.act != Act::Dead && !reaching {
            let age = p.swing_view_age(time - w.time);
            for side in Hand::ALL {
                if working.is_some_and(|(by, _)| by == side) || !p.free_fist(side) || placing_hand[side.index()] || putting[side.index()] { continue; }
                let (draw, outwards) = fist_pose(p, side, age);
                let shove = p.act == Act::Attack && p.arms.hand_blow() == Some(gem_core::fists::Blow::Shove);
                let body = self.arm(fists::figure(side), None, p, bled);
                fists::draw(out, view, side, body, drift - V(0., 0., kicked * 0.15), fists::guard((draw, outwards, shove)));
            }
        }
        for off_hand in Hand::ALL {
            let stow = stowing[off_hand.index()];
            let carried = off.filter(|_| off_hand != hand && !placing_hand[off_hand.index()])
                .and_then(|weapon| self.motion.off_frame(off_hand, weapon));
            let Some((other, slide, turn, tilt)) = stow.or(carried) else { continue; };
            let off_left = off_hand == Hand::Left;
            let f = p.gear.like(other).arm();
            let busy = if gun && act == Do::Open { smooth(u * 8.) * (1. - smooth((u - 0.76) / 0.24)) } else { 0. };
            let (closer, lift) = ready_weapon_offset(other, f);
            let returning = self.returning[off_hand.index()].filter(|stroke| stroke.weapon == other && slide == V::default())
                .and_then(|stroke| stroke.frame(time));
            let returning::Frame { motion, u, settled, lean, point } = returning.unwrap_or_default();
            let live = live_share(motion, u);
            let fit = Fit::of(f, view.tan).in_blow(live);
            let settled = settled * (1. - live);
            let heading = returning.map_or(0., |_| view.swing_heading);
            let cam = &view.turned(turn + ready_turn * settled + lean.0 - heading, tilt + ready_tilt * settled + lean.1);
            let shift = drift * (1. - live) + V(-closer * settled, 0., lift * settled - 1.15 * busy - kicked * 0.10) + slide + pull(self.tight[off_hand.index()]);
            let aligned = point.and_then(|(tip, aim)| {
                let by = follow_point(fit, tip + shift, off_left, aim, u);
                pointed_grip(gem_matter::hands::grip(f, motion, u), tip, by)
            });
            let crosses = crossing::homing(f, motion, u);
            let aligned = crosses.map(|c| crossing::grip(f, c, u, aligned.unwrap_or_else(|| gem_matter::hands::grip(f, motion, u)))).or(aligned);
            let drawn = floor::HandPose { f, act: motion, u, shift, left: off_left };
            let made = p.shown(other);
            if stow.is_none() {
                let fitted = aligned.or_else(|| (live > 0.).then(|| gem_matter::hands::grip(f, motion, u)));
                self.last_held[off_hand.index()] = Some(if let Some((at, turn)) = fitted {
                    let part = Grains::fitted_part(fit, gem_matter::Part { at, turn }, shift, cam, off_left);
                    place::Seen::at(w.seated(), other, drawn, part, made)
                } else { place::Seen::new(w.seated(), other, drawn, cam, made) });
            }
            out.fit = Some(fit);
            out.strike = Strike::of(f, motion, aligned.unwrap_or_else(|| gem_matter::hands::grip(f, motion, u)),
                gem_core::make::proportions(other, made).0, blow_reach(p, other), live * (1. - self.tight[off_hand.index()]));
            let b = self.arm(f, Some(other), p, bled);
            if made.is_some() || aligned.is_some() {
                let mut parts = std::mem::take(&mut out.spare[0]);
                if let Some((c, grip)) = crosses.zip(aligned) { crossing::pose(f, (c, u), motion, u, grip, &mut parts); }
                else if let Some(grip) = aligned { gem_matter::hands::regripped(f, motion, u, grip, &mut parts); }
                else if p.gear.info(other).balls > 0 {
                    gem_matter::hands::shaped_gun(f, motion, u, gem_core::make::proportions(other, made), &mut parts);
                } else { pose(f, motion, u, &mut parts); }
                if made.is_some() {
                    if let Some(grip) = aligned { shape_at(&mut parts, other, made, grip, true); }
                    else { shape(&mut parts, other, made, motion, u, true); }
                }
                out.held_as_on(f, f, b, &parts, shift, cam, 0., 0., off_left);
                out.spare[0] = parts;
            } else { out.held_on(f, b, motion, u, shift, cam, 0., 0., off_left); }
            if let (Weapon::Found, Some(k)) = (other, &p.gear.piece) {
                let (at, to) = gem_matter::hands::grip(f, motion, u);
                let parts = in_grip(k.figure, k.grip, at, to, NEARER);
                if let Some((of, b)) = self.piece(&p.gear) { out.held_as_on(f, of, b, &parts, shift, cam, 0., 0., off_left); }
            }
            let mut parts = std::mem::take(&mut out.spare[0]);
            if let Some(head) = fitting_at(p, other, aligned.unwrap_or_else(|| gem_matter::hands::grip(f, motion, u)), &mut parts) {
                out.held_as_on(f, head, self.arm(head, None, p, 0), &parts, shift, cam, 0., 0., off_left);
            }
            out.spare[0] = parts;
            (out.fit, out.strike) = (None, None);
        }
        // A support item follows its own hand and stays clear of the lead weapon's swing.
        let cam = view;
        // A load, a draw or the long swing wants the lantern hand.
        let busy = visible && (weapon.needs_both_hands() && (!resting || self.rest < 0.70) || gun && act == Do::Open)
            || stowing.iter().flatten().any(|(weapon, ..)| weapon.needs_both_hands());
        // It hangs on the same trunk, and feels there what the other arm has met.
        let hangs = self.sinews.shifts(if p.lamp_hand() == Hand::Right { 1. } else { -1. });
        self.lamp += ((if p.lamp_hand_free() && p.lamp_up && !busy && p.act != Act::Dead { p.raise.clamp(0.12, 1.) } else { 0. }) - self.lamp).clamp(-dt * 6., dt * 6.);
        let shield_shift = V(0., (-bx * 0.7 + sway.0 * 1.1) * k, -(-by * 0.6 + breath * 0.7 + sway.1 * 1.1 + sink) * k);
        let torch_shift = V(0., (-bx * 0.5 + sway.0) * k, -(by + breath + sway.1 + sink) * k + 0.045 - kicked * 0.1);
        let passed = self.pass_support(p, cam, out, [shield_shift, torch_shift], dt, bled, !busy && !placing_hand.contains(&true) && !putting.contains(&true));
        if passed.is_some() || placing_hand[p.lamp_hand().index()] || putting[p.lamp_hand().index()] { self.lamp = 0.; }
        if self.lamp > 0. {
            let (act, u) = if self.lamp < 1. { (Do::Cast, smooth(self.lamp)) } else { (Do::Idle, idle_phase(self.still, Figure::ArmLantern)) };
            let shift = V(0., (-bx * 0.7 + sway.0 * 1.25) * k, -(-by * 0.6 + breath * 0.7 + sway.1 * 1.2 + sink) * k) + hangs;
            if let Some(at) = out.held_on(Figure::ArmLantern, self.arm(Figure::ArmLantern, None, p, bled), act, u, shift, cam, 0., 0., p.lamp_hand() == Hand::Right) {
                // Where its fire is on the screen, for the light it throws and the glass it shines through.
                self.flame = Some((size.0 * (0.5 + at.0 * 0.5), size.1 * (0.5 - at.1 * 0.5)));
            }
        }
        for side in Hand::ALL {
            if passed == Some((side, Support::Torch)) { continue; }
            let at = &mut self.torch[side.index()];
            if placing_hand[side.index()] || putting[side.index()] { *at = 0.; continue; }
            let Some(torch) = p.gear.torch_in(side) else { *at = 0.; continue; };
            let shown = p.torch_held(side).is_some() && (!busy || side == hand);
            *at = (*at + if shown { dt * 6. } else { -dt * 10. }).clamp(0., 1.);
            if *at == 0. { continue; }
            let down = 1. - smooth(*at);
            let piece = &torch.piece;
            let f = Figure::ArmSword;
            let left = side == Hand::Left;
            let phase = if left { 0.23 } else { 0. };
            let u = (self.still / span(f, Do::Idle).0.max(0.1) + phase).fract();
            let shift = torch_shift + V(-0.16 * down, 0.37 * down, -0.94 * down);
            let cam = &cam.turned(if left { -0.18 * down } else { 0.18 * down }, -0.36 * down);
            let arm = self.arm(f, Some(Weapon::Found), p, bled);
            let mut arm_parts = std::mem::take(&mut out.spare[0]);
            pose(f, Do::Idle, u, &mut arm_parts);
            out.held_torch_arm(arm, &arm_parts, shift, cam, left);
            out.spare[0] = arm_parts;
            let (at, turn) = gem_matter::hands::grip(f, Do::Idle, u);
            let parts = in_grip(piece.figure, crate::weapon_mesh::torch_grip(), at, turn, NEARER);
            out.held_as_on(f, piece.figure, &piece.body, &parts, shift, cam, if torch.lit { 0.11 } else { 0. }, 0., left);
            if torch.lit { self.torch_flame(side, piece.figure, cam, out, dt); }
        }
        // The shield comes up where the lantern was, and is out of the way of the player's own blow.
        crate::shield::impacts(&mut self.jolt, w.seated(), events, dt);
        for side in Hand::ALL {
            if passed == Some((side, Support::Shield)) { continue; }
            let jolt = self.jolt[side.index()];
            let at = &mut self.shield[side.index()];
            if placing_hand[side.index()] || putting[side.index()] { *at = 0.; continue; }
            let held = p.gear.shield_in(side).is_some();
            let to = if !held || busy || p.act == Act::Dead { 0. } else if p.shield_selected(side) && p.shield_lowered(side) { 0.32 } else if !p.shield_free(side) { 0. } else if p.act == Act::Attack { 0.6 } else { 1. };
            *at = if held { *at + (to - *at).clamp(-dt * 5., dt * 5.) } else { 0. };
            if *at > 0. {
                let up = *at;
                let shift = shield_shift;
                let mut parts = std::mem::take(&mut out.spare[0]);
                let f = Figure::ArmShield;
                gem_matter::hands::shield_deflect(up, jolt * jolt, &mut parts);
                out.held_as_on(f, f, self.arm_in(f, None, p, bled, side), &parts, shift, cam, 0., 0., side == Hand::Right);
                out.spare[0] = parts;
            }
        }
        // It lands halfway through its own time, and when the rules say it does.
        if kicking {
            let u = gem_core::kick::pose_with(act_t, p.kick_windup());
            let shift = if p.motion.air_kick { V(0.10, 0., 0.13) * (1. - (2. * u - 1.).abs()) } else { V::default() };
            if view.pitch >= crate::company::LOOK_AT_KICK {
                let shows = gem_core::seen::Shows::of(self.who, p);
                if self.leg.as_ref().is_none_or(|(was, _)| *was != shows) {
                    let body = gem_core::seen::limb_of(self.who, p, self.revs, gem_matter::Zone::LegR);
                    self.revs = body.rev;
                    self.leg = Some((shows, body));
                }
                let mut parts = std::mem::take(&mut out.spare[0]);
                gem_matter::moves::kick_in_view(u, &mut parts);
                out.held_limb(Figure::LegKick, Figure::OwnLimbs, &self.leg.as_ref().unwrap().1, &parts, shift, view, false, 2);
                out.spare[0] = parts;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heavy_weapon_keeps_its_draw_on_a_tap_or_charged_release() {
        for weapon in [Weapon::Greatsword, Weapon::Maul] {
            for (hand, held) in [(Hand::Right, 0.18), (Hand::Right, 0.58), (Hand::Right, 1.12),
                (Hand::Left, 0.18), (Hand::Left, 0.58), (Hand::Left, 1.12)] {
                let mut w = World::lab(5);
                w.mobs.clear();
                w.player.weapons.push(weapon);
                if hand == Hand::Left { assert!(w.equip_in(hand, w.player.weapon).is_empty()); }
                assert!(w.equip_in(hand, weapon).is_empty());
                while w.time < w.player.ready_at { w.step(&gem_core::Input::default()); }
                let f = weapon.arm();
                let anchors = |(act, u)| {
                    let (at, turn) = gem_matter::hands::grip(f, act, u);
                    [at, at + turn.2 * 1.4]
                };
                let drawn = |p: &gem_core::Player, age| anchors(charge_pose(p, age));
                let span = w.player.charge_time();
                let mut prev = drawn(&w.player, 0.);
                // Look between simulation ticks as well as at the moment the input is released.
                for i in 1..=240 {
                    let age = span * i as f32 / 240.;
                    let next = drawn(&w.player, age);
                    let gap = (next[0] - prev[0]).len().max((next[1] - prev[1]).len());
                    assert!(gap < 0.035, "{weapon:?} jumped {gap:.3} while drawing at {age:.3}s");
                    prev = next;
                }
                let limit = w.player.charge_time() * held;
                let hold = gem_core::Input { attack: hand == Hand::Right, combat: hand == Hand::Right,
                    offhand: hand == Hand::Left, offhand_draw: hand == Hand::Left, ..Default::default() };
                w.step(&hold);
                assert_eq!(w.player.act, Act::Charge);
                while w.player.act_t < limit { w.step(&hold); }
                let before = drawn(&w.player, w.player.act_t + DT);
                w.step(&gem_core::Input::default());
                assert_eq!(w.player.act, Act::Attack);
                assert_eq!(w.player.arms.charged(), held >= 1.);
                let (wind, recover) = w.player.swing_times();
                let u = stroke_phase(w.player.act_t, wind, recover);
                let after = anchors((w.player.blow_motion(weapon), u));
                let gap = (before[0] - after[0]).len().max((before[1] - after[1]).len());
                assert!(gap < 0.001, "{hand:?} {weapon:?} jumped {gap:.3} on release after drawing to {held:.2}");
            }
        }
    }

    /// The same for every weapon, as `Hands::hold` puts it on the screen, and until it is at rest again.
    #[test]
    fn no_weapon_leaps_in_the_hands_when_it_is_drawn_back_and_let_go() {
        const LOOKS: usize = 8;
        let mut tried = vec![];
        for &weapon in Weapon::ALL.iter().filter(|&&w| w != Weapon::Found) { for hand in Hand::ALL {
            let mut w = World::lab(5);
            w.mobs.clear();
            if !w.player.weapons.contains(&weapon) { w.player.weapons.push(weapon); }
            if hand == Hand::Left && w.player.weapon != weapon { w.equip_in(hand, w.player.weapon); }
            w.equip_in(hand, weapon);
            while w.time < w.player.ready_at { w.step(&gem_core::Input::default()); }
            if w.player.weapon != weapon || w.player.weapon_hand() != hand || !w.player.can_parry() { continue; }
            tried.push(weapon);
            // It stays where it is, as only the hand is asked for.
            let mut camera = Camera::default();
            camera.follow(&w, 0., gem_core::View::default(), 0., DT, false);
            camera.tan = (1., 9. / 16.);
            let hold = gem_core::Input { attack: hand == Hand::Right, combat: hand == Hand::Right, offhand: hand == Hand::Left, offhand_draw: hand == Hand::Left, ..Default::default() };
            // A tap, one let go on its way to the other stroke, and the full weight. Then the heavier move.
            let holds = [None, Some(0.85), Some(0.05), Some(1.12)];
            for &held in &holds[..if hand == Hand::Right { 4 } else { 2 }] {
                let mut w = w.clone();
                let (mut hands, mut out) = (Hands::default(), Grains::default());
                let mut was: Option<[V; 2]> = None;
                let mut steps: Vec<(f32, Act, f32)> = vec![];
                let mut play = |w: &mut World, input: &gem_core::Input, looks: bool| {
                    w.step(input);
                    for i in 0..if looks { LOOKS } else { 1 } {
                        out.begin(DT / LOOKS as f32, gem_core::inspect::Lens::Off);
                        let time = w.time + DT * i as f32 / LOOKS as f32;
                        hands.hold(w, if i == 0 { &w.events } else { &[] }, &camera, &mut out, (640., 360.), time, DT / LOOKS as f32, false, false, None);
                        let grip = hands.last_held[hand.index()].unwrap().grip();
                        let now = [grip.at, grip.at + grip.turn.2 * 1.4];
                        if let Some(was) = was.filter(|_| looks) {
                            let gap = (now[0] - was[0]).len().max((now[1] - was[1]).len());
                            steps.push((gap, w.player.act, w.player.swing_view_age(time - w.time)));
                        }
                        was = Some(now);
                    }
                };
                let none = gem_core::Input::default();
                if let Some(held) = held {
                    for _ in 0..12 { play(&mut w, &none, false); }
                    play(&mut w, &hold, true);
                    assert_eq!(w.player.act, Act::Charge);
                    let limit = w.player.charge_time() * held;
                    while w.player.act_t < limit { play(&mut w, &hold, true); }
                } else {
                    let guard = gem_core::Input { combat: true, ..Default::default() };
                    for _ in 0..120 { if w.player.act == Act::Attack { break; } play(&mut w, &guard, true); }
                }
                play(&mut w, &none, true);
                assert_eq!(w.player.act, Act::Attack);
                // The picture of a blow goes on after the player is ready again.
                let (wind, recover) = w.player.swing_times();
                let home = w.time + wind + recover + 0.1;
                while w.time < home { play(&mut w, &none, true); }
// However fast a stroke is, the step before or the one after is nearly as long. A leap stands alone.
                for at in steps.windows(3) {
                    let (gap, act, age) = at[1];
                    assert!(gap < 0.03 + 2. * at[0].0.max(at[2].0), "{hand:?} {weapon:?} leaps {gap:.3} in {act:?} at {age:.3}, held back to {held:?}");
                }
            }
        } }
        for weapon in [Weapon::Sword, Weapon::Axe, Weapon::Flail, Weapon::Staff, Weapon::Bill, Weapon::Pick, Weapon::Knife, Weapon::Spear, Weapon::Greatsword, Weapon::Maul] {
            assert_eq!(tried.iter().filter(|w| **w == weapon).count(), 2, "{weapon:?} was not tried in both hands");
        }
    }

    /// A heavier move whose hand has given up the lead comes home all the same.
    #[test]
    fn a_heavier_move_does_not_leap_while_the_other_hand_strikes() {
        const LOOKS: usize = 8;
        let mut w = World::lab(5);
        w.mobs.clear();
        w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
        assert!(w.equip_in(Hand::Right, Weapon::Sword).is_empty());
        assert!(w.equip_in(Hand::Left, Weapon::Knife).is_empty());
        let none = gem_core::Input::default();
        while w.time < w.player.ready_at { w.step(&none); }
        let mut camera = Camera::default();
        camera.follow(&w, 0., gem_core::View::default(), 0., DT, false);
        camera.tan = (1., 9. / 16.);
        for _ in 0..120 { if w.player.act == Act::Attack { break; } w.step(&gem_core::Input { combat: true, ..Default::default() }); }
        assert_eq!((w.player.weapon, w.player.blow_motion(Weapon::Sword)), (Weapon::Sword, Do::Open));
        let (mut hands, mut out) = (Hands::default(), Grains::default());
        let (mut was, mut steps, mut passed) = (None, vec![], false);
        let whole = { let (a, b) = w.player.swing_times(); a + b };
        let home = w.time + whole + 0.1;
        while w.time < home {
            let ready = w.player.act != Act::Attack && !passed;
            w.step(&gem_core::Input { offhand: ready, ..Default::default() });
            passed |= w.player.weapon == Weapon::Knife;
            for i in 0..LOOKS {
                out.begin(DT / LOOKS as f32, gem_core::inspect::Lens::Off);
                hands.hold(&w, if i == 0 { &w.events } else { &[] }, &camera, &mut out, (640., 360.), w.time + DT * i as f32 / LOOKS as f32, DT / LOOKS as f32, false, false, None);
                let grip = hands.last_held[Hand::Right.index()].unwrap().grip();
                let now = [grip.at, grip.at + grip.turn.2 * 1.4];
                if let Some(was) = was.replace(now) { steps.push((passed, (now[0] - was[0]).len().max((now[1] - was[1]).len()))); }
            }
        }
        assert!(passed, "the knife never took the lead");
        for at in steps.windows(3).filter(|at| at[0].0) {
            assert!(at[1].1 < 0.03 + 2. * at[0].1.max(at[2].1), "the sword leaps {:.3} on its way home", at[1].1);
        }
    }

    #[test]
    fn arrow_profile_is_narrower_without_moving_the_nock_or_tip() {
        let tail = V(3., -2., 1.);
        let turn = gem_matter::aim(V(0.7, -0.5, 0.2), V(0., 0., 1.));
        for f in [Figure::Arrow, Figure::Bodkin, Figure::WaterArrow] {
            let mut original = Vec::new();
            mounted(f, Do::Idle, tail, turn, &mut original);
            let mut narrowed = Vec::new();
            shaft(f, tail, turn, &mut narrowed);
            let coordinates = |part: gem_matter::Part, sample| turn.back(part.put(sample) - tail);
            assert_eq!(narrowed.len(), original.len());
            for (&before, &after) in original.iter().zip(&narrowed) {
                for sample in [V::default(), V(0.01, 0.02, 0.03)] {
                    let V(x, y, z) = coordinates(before, sample);
                    let actual = coordinates(after, sample);
                    assert!((actual - V(x * 0.62, y * 0.62, z)).len() < 0.00001);
                }
            }
        }
    }

    #[test]
    fn only_the_local_person_levering_a_piece_moves_the_held_maul() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.player.weapons.push(Weapon::Maul);
        assert!(w.equip_in(Hand::Right, Weapon::Maul).is_empty());
        for _ in 0..60 { w.step(&gem_core::Input::default()); }
        let mut cam = Camera::default();
        cam.tan = (1., 9. / 16.);
        let time = w.time;
        for (cells, moves) in [(1 << 2, false), ((2 << 2) | 2, false), ((1 << 2) | 2, true)] {
            let mut hands = Hands::default();
            let swing = Event { kind: Ev::Swing, n: Weapon::Maul as usize as f32, cells, ..Default::default() };
            hands.hold(&w, &[swing], &cam, &mut Grains::default(), (640., 360.), time, DT, false, false, None);
            assert_eq!(hands.lever > time, moves);
        }
    }

    /// On a screen of 144 a second no picture of a blow is like the one before, and none leaps.
    #[test]
    fn a_blow_goes_on_between_two_steps() {
        let (mut t, mut owed, mut was) = (0f32, 0f32, 0f32);
        for i in 0..200 {
            owed += 1. / 144.;
            while owed >= DT { owed -= DT; t += DT; }
            let now = gem_core::Player { act_t: t, ..Default::default() }.swing_view_age(owed);
            if i > 4 { assert!((now - was - 1. / 144.).abs() < 1e-4, "{was} to {now}"); }
            was = now;
        }
        assert_eq!(gem_core::Player { act_t: 0.2, ..Default::default() }.swing_view_age(DT), 0.2);
        assert_eq!(gem_core::Player::default().swing_view_age(0.), 0.);
    }
    /// Where a blade is drawn is where the rules have it: as large, and in the very moment in which it meets somebody.
    #[test]
    fn a_blade_is_drawn_where_it_meets_somebody() {
        let up = 9f32 / 16.;
        let fit = Fit::of(Figure::ArmSword, (1., up));
        assert!((fit.scale - gem_core::tuning::contact::SEEN).abs() < 1e-3 && fit.by.0.abs() < 1e-3 && fit.by.1.abs() < 1e-3);
        let mut p = gem_core::Player { act_t: 0.13, ..Default::default() };
        assert!(p.swing_view_age(0.) < 0.13);
        p.swing.hold = 0.05;
        assert_eq!(p.swing_view_age(0.), 0.13);
        // And it goes on from there.
        (p.swing.hold, p.swing.met, p.act_t) = (0., 0.13, 0.14);
        assert_eq!(p.swing_view_age(0.), 0.13);
    }
    /// A sword's cut from one hand, frame by frame, with nobody there. Each frame has how far through the blow it is.
    fn cut(hand: Hand, tan: (f32, f32), stirred: bool, mut look: impl FnMut(f32, &World, &Camera, &Hands, &Grains)) {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.player.weapons = vec![Weapon::Sword, Weapon::Knife];
        w.player.weapon = Weapon::Sword;
        if hand == Hand::Left { assert!(w.equip_in(hand, Weapon::Sword).is_empty()); }
        assert!(w.equip_in(hand.other(), Weapon::Knife).is_empty());
        let (mut hands, mut out, mut camera) = (Hands::default(), Grains::default(), Camera::default());
        let mut frame = |w: &World| {
            out.begin(DT, gem_core::inspect::Lens::Off);
            camera.follow(w, 0., gem_core::View::default(), 0., DT, false);
            camera.tan = tan;
            if stirred { (camera.swing, camera.gait, camera.stride) = ((6., -4.), 1., 0.25); }
            hands.hold(w, &w.events, &camera, &mut out, (640., 360.), w.time, DT, stirred, false, None);
            if w.player.act == Act::Attack {
                assert_eq!((w.player.weapon, w.player.weapon_hand()), (Weapon::Sword, hand));
                let (wind, recover) = w.player.swing_times();
                let age = w.player.swing_view_age(0.);
                let u = w.player.swing.rebound(age, wind, recover, BLOW_LANDS).unwrap_or_else(|| stroke_phase(age, wind, recover));
                look(u, w, &camera, &hands, &out);
            }
        };
        for _ in 0..65 { w.step(&gem_core::Input::default()); frame(&w); }
        w.step(&gem_core::Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, ..Default::default() });
        for _ in 0..65 { frame(&w); w.step(&gem_core::Input::default()); }
    }
    /// The rules know nothing of the window. As long as the edge can touch somebody it is seen where they have it, whatever the window.
    #[test]
    fn a_blade_is_drawn_where_it_meets_somebody_at_every_field_of_view() {
        for hand in Hand::ALL { for degrees in [70f32, 90., 110.] { for wide in [1., 21. / 16.] {
            let half = (degrees / 2.).to_radians().tan();
            let mut met = 0;
            cut(hand, (half * wide, half * 9. / 16.), false, |u, w, camera, hands, out| {
                let act = w.player.blow_motion(Weapon::Sword);
                let (from, to) = gem_matter::hands::live_span(act);
                if !(from..=to).contains(&u) { return; }
                assert_eq!((hands.tight, w.player.swing.lean), ([0.; 2], (0., 0.)), "nothing is in the way and nobody is aimed at");
                let [eye, right, up, ahead] = [camera.eye, camera.right, camera.up, camera.fwd].map(|v| V(v[0], v[1], v[2]));
                let side = if hand == Hand::Left { -contact::SEEN } else { contact::SEEN };
                let (at, turn) = gem_matter::hands::grip(Figure::ArmSword, act, u);
                let ruled = |V(x, y, z): V| eye + ahead * x + right * (y * side) + up * (z * contact::SEEN);
                let held = hands.last_held[hand.index()].unwrap().grip().at;
                assert!((held - ruled(at)).len() < 0.001, "{hand:?} at {degrees} degrees, {wide:.2} wide: the hand is {:.3} off at {u:.2}", (held - ruled(at)).len());
                // The point of the steel is so far from the hand.
                let point = ruled(at + turn.2 * 1.174);
                let off = out.held_corners(camera).iter().map(|v| (V(v.at[0], v.at[1], v.at[2]) - point).len()).fold(f32::MAX, f32::min);
                assert!(off < 0.03, "{hand:?} at {degrees} degrees, {wide:.2} wide: the point is {off:.3} off at {u:.2}");
                met += 1;
            });
            assert!(met > 2, "only {met} frames of the blow were looked at");
        } } }
    }
    /// Feet, breath and a turning head move what is held, but not while it can touch somebody.
    #[test]
    fn a_hand_does_not_sway_while_its_blow_lands() {
        for hand in Hand::ALL {
            let places = |stirred| {
                let mut places = vec![];
                cut(hand, (1., 9. / 16.), stirred, |u, _, camera, hands, _| {
                    let at = hands.last_held[hand.index()].unwrap().grip().at;
                    places.push((u, at - V(camera.eye[0], camera.eye[1], camera.eye[2])));
                });
                places
            };
            let (from, to) = gem_matter::hands::live_span(Do::Attack);
            let (mut still, mut moved) = (0, 0f32);
            for ((u, a), (v, b)) in places(false).into_iter().zip(places(true)) {
                assert_eq!(u, v);
                let gap = (a - b).len();
                if (from..=to).contains(&u) { still += 1; assert!(gap < 0.001, "{hand:?} swayed by {gap:.3} at {u:.2}"); }
                else { moved = moved.max(gap); }
            }
            assert!(still > 2 && moved > 0.01, "{hand:?}: {still} frames of the blow, and a sway of {moved:.3} beside it");
        }
    }
    /// The card is only sent what is newer than what it has.
    #[test]
    fn an_arm_made_again_is_newer_than_the_one_before() {
        let (mut h, mut p) = (Hands::default(), gem_core::Player::default());
        let seen = h.arm(Figure::ArmSword, Some(Weapon::Sword), &p, 0).rev;
        p.gear.dull[Weapon::Sword as usize] = 1.;
        let b = h.arm(Figure::ArmSword, Some(Weapon::Sword), &p, 0);
        assert_eq!(b.changed(seen).map(|r| r.len()).sum::<usize>(), b.skin.len());
        let seen = h.arm(Figure::ArmLantern, None, &p, 0).rev;
        p.gear.cracked = true;
        assert!(h.arm(Figure::ArmLantern, None, &p, 0).changed(seen).count() > 0);
    }

    /// None of its grains is asked while the weapon is the one it was, so whatever is done to it has to be seen by its number.
    #[test]
    fn what_is_done_to_a_weapon_is_seen_in_the_next_picture() {
        use crate::weapon_mesh::{cut::Cuts, draw_near};
        // What it looks like, and which cutting of it that is. It is held against one whose grains are all looked at.
        let look = |h: &mut Hands, p: &gem_core::Player, w: Weapon, bled: u32| {
            let (f, cam) = (w.arm(), Camera::default());
            let (mut parts, mut none, mut all, mut cuts) = (vec![], vec![], vec![], Cuts::default());
            pose(f, Do::Idle, 0., &mut parts);
            let body = h.arm(f, Some(w), p, bled);
            assert!(draw_near(&mut none, Some(&mut cuts), f, body, &parts, 0., 0.) > 0 && none.is_empty());
            let plain: &Body = body;
            draw_near(&mut all, None, f, plain, &parts, 0., 0.);
            let [seen, all] = [cuts.corners(&cam), all].map(|c| c.iter().map(|v| (v.local, v.color)).collect::<Vec<_>>());
            assert!(!seen.is_empty() && seen == all, "{w:?} is not seen as it is");
            (seen, cuts.which())
        };
        let mut w = World::lab(7);
        w.player.weapons = vec![Weapon::Sword, Weapon::Axe];
        assert!(w.equip(Weapon::Sword).is_empty());
        let mut h = Hands::default();
        let clean = look(&mut h, &w.player, Weapon::Sword, 0);
        let mut last = clean.clone();
        let mut then = |h: &mut Hands, w: &World, of: Weapon, bled: u32, what: &str| {
            let now = look(h, &w.player, of, bled);
            assert!(now.0 != last.0, "{what} is not seen");
            assert_eq!(look(h, &w.player, of, bled), now, "nothing was done to it since {what}");
            last = now;
        };
        then(&mut h, &w, Weapon::Sword, 6, "blood");
        w.player.gear.dull[Weapon::Sword as usize] = 0.7;
        then(&mut h, &w, Weapon::Sword, 0, "a chip");
        w.lab_edge(gem_matter::Stuff::Oil);
        then(&mut h, &w, Weapon::Sword, 0, "a wet coat");
        let runes = (0..256).map(|s| Make::roll(s, 6, Weapon::Sword)).find(|m| {
            let mut b = Body::whole(Figure::ArmSword);
            let was: Vec<_> = b.skin.iter().map(|g| g.rgb).collect();
            inlay(&mut b, Figure::ArmSword, *m);
            b.skin.iter().zip(was).any(|(g, was)| g.rgb != was)
        }).expect("some make is inlaid");
        w.player.loot.put(Weapon::Sword, runes);
        then(&mut h, &w, Weapon::Sword, 0, "a rune");
        then(&mut h, &w, Weapon::Axe, 0, "another weapon");
        then(&mut h, &w, Weapon::Sword, 0, "the first one again");
        // A game that is taken up again begins to count from nothing, and so does the next one with another sword.
        let (saved, _) = World::save_unpack(&w.save_pack());
        let saved = saved.expect("it is read again");
        let worn = look(&mut h, &w.player, Weapon::Sword, 0).0;
        for _ in 0..2 {
            assert!(look(&mut Hands::default(), &saved.player, Weapon::Sword, 0).0 == worn, "a loaded game has the same sword");
            assert!(look(&mut Hands::default(), &World::lab(7).player, Weapon::Sword, 0).0 == clean.0, "a new game has a new sword");
        }
    }

    #[test]
    fn changing_the_make_leaves_the_hand_alone() {
        let (mut h, mut p) = (Hands::default(), gem_core::Player::default());
        let w = Weapon::Sword;
        let f = w.arm();
        let colours = |b: &Body| b.skin.iter().map(|g| g.rgb).collect::<Vec<_>>();
        let before = colours(h.arm(f, Some(w), &p, 0));
        let m = (0..256).map(|s| Make::roll(s, 6, w)).find(|m| (m.stats(w).reach - 1.).abs() > 0.05).unwrap();
        p.loot.put(w, m);
        let after = colours(h.arm(f, Some(w), &p, 0));
        let mut parts = vec![];
        pose(f, Do::Idle, 0., &mut parts);
        let plain = parts.clone();
        shape(&mut parts, w, Some(m), Do::Idle, 0., true);
        let (mut dyed, mut moved) = (0, 0);
        for (i, slot) in plan(f).slots.iter().enumerate() {
            let at = slot.part as usize;
            let d = (parts[at].put(slot.at) - plain[at].put(slot.at)).len();
            if slot.zone == gem_matter::Zone::Held {
                dyed += (before[i] != after[i]) as usize;
                moved += (d > 0.01) as usize;
            } else { assert_eq!(before[i], after[i]); assert!(d < 0.00001); }
        }
        assert!(dyed > 10 && moved > 10);
    }

    #[test]
    fn forged_sidearm_grips_read_the_width_of_the_drawn_weapon() {
        for weapon in [Weapon::Sword, Weapon::Axe, Weapon::Knife, Weapon::Spear,
            Weapon::Bill, Weapon::Pick, Weapon::Staff, Weapon::Flail] {
            let f = weapon.arm();
            let make = (0..256).map(|seed| Make::roll(seed, 6, weapon))
                .find(|&make| (gem_core::make::proportions(weapon, Some(make)).1 - 1.).abs() > 0.04).unwrap();
            let (palm, cuff) = gem_matter::hands::limb_anchors(f)[1].unwrap();
            for (act, phase) in [(Do::Idle, 0.), (Do::Attack, 3. / 7.), (Do::Charge, 3. / 7.), (Do::Open, 4. / 7.)] {
                let mut parts = vec![];
                pose(f, act, phase, &mut parts);
                let before = (parts[palm], parts[cuff]);
                assert!((crate::weapon_mesh::grip_width(f, &parts) - 1.).abs() < 0.001);
                shape(&mut parts, weapon, Some(make), act, phase, true);
                let width = gem_core::make::proportions(weapon, Some(make)).1;
                assert!((crate::weapon_mesh::grip_width(f, &parts) - width).abs() < 0.001,
                    "{weapon:?} {act:?} needs to fit the resized handle");
                assert_eq!((parts[palm].at, parts[palm].turn), (before.0.at, before.0.turn));
                assert_eq!((parts[cuff].at, parts[cuff].turn), (before.1.at, before.1.turn));
            }
        }
    }

    #[test]
    fn both_hands_keep_their_grip_through_the_turn() {
        for (w, sockets, radius) in [(Weapon::Maul, [-0.36, 0.10], 0.045), (Weapon::Greatsword, [-0.245, 0.], 0.034)] {
            let f = w.arm();
            let made = (0..256).map(|s| Make::roll(s, 6, w)).find(|m| (m.stats(w).reach - 1.).abs() > 0.05).unwrap();
            let anchors = gem_matter::hands::limb_anchors(f);
            for (act, steps) in [(Do::Idle, 1), (Do::Open, 14), (Do::Carry, 14), (Do::Stir, 42), (Do::Dive, 42)] {
                for step in 0..=steps {
                    let t = step as f32 / steps as f32;
                    let (at, turn) = gem_matter::hands::grip(f, act, t);
                    let mut plain = vec![];
                    pose(f, act, t, &mut plain);
                    for make in [None, Some(made)] {
                        let mut parts = plain.clone();
                        shape(&mut parts, w, make, act, t, true);
                        let (length, _) = gem_core::make::proportions(w, make);
                        for (side, (anchor, socket)) in anchors.into_iter().zip(sockets).enumerate() {
                            let (palm, cuff) = anchor.unwrap();
                            let sign = if side == 0 { -1. } else { 1. };
                            let root = parts[palm].put(V(0.012, -(radius + 0.045) * sign, 0.));
                            let section = at + turn.2 * (socket * length);
                            assert!((root - section).len() < 0.001, "{w:?} {act:?} {t:.2} side {side} missed its grip");
                            assert_eq!(parts[palm].turn, plain[palm].turn);
                            let wrist = parts[cuff].at - parts[palm].at;
                            assert!((wrist - (plain[cuff].at - plain[palm].at)).len() < 0.001);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_forged_long_gun_meets_both_hands_and_keeps_its_loading_tools_the_same_size() {
        for w in [Weapon::Blunderbuss, Weapon::Surveyor, Weapon::Ram, Weapon::Caster] {
            let f = w.arm();
            let made = (0..256).map(|s| Make::roll(s, 6, w)).find(|m| (gem_core::make::proportions(w, Some(*m)).0 - 1.).abs() > 0.05).unwrap();
            let size = gem_core::make::proportions(w, Some(made));
            let (mut original, mut parts) = (vec![], vec![]);
            let [Some((support, _)), Some((lead, _))] = gem_matter::hands::limb_anchors(f) else { panic!("{w:?}") };
            for (act, phase) in [(Do::Idle, 0.), (Do::Open, 3. / 7.), (Do::Attack, 0.3)] {
                pose(f, act, phase, &mut original);
                gem_matter::hands::shaped_gun(f, act, phase, size, &mut parts);
                assert!((original[support].at - parts[support].at).len() > 0.009, "{w:?} {act:?}");
                assert!((original[lead].at - parts[lead].at).len() > 0.002, "{w:?} {act:?}");
                assert!(parts.iter().zip(&original).skip(lead).all(|(p, q)| (p.turn.2.len() - q.turn.2.len()).abs() < 0.002));
                let same = parts.clone();
                shape(&mut parts, w, Some(made), act, phase, true);
                assert_eq!(&parts[lead..], &same[lead..]);
                assert!((parts[0].at - same[0].at).len() > 0.001);
                strap::release_grip(f, &mut parts, 1., V::default());
                assert_eq!(&parts[lead..support], &same[lead..support]);
                assert!((parts[support].at - same[support].at).len() > 0.6);
            }
        }
    }

    #[test]
    fn a_thrust_aims_either_hand_without_distorting_the_weapon_or_grip() {
        for weapon in [Weapon::Spear, Weapon::Knife, Weapon::Pick, Weapon::Greatsword] {
            let mut p = gem_core::Player { weapon, ..Default::default() };
            p.weapons.push(weapon);
            let f = weapon.arm();
            let act = p.blow_motion(weapon);
            let land = BLOW_LANDS;
            let tip = p.thrust_tip(land).unwrap();
            let old = gem_matter::hands::grip(f, act, land);
            let (mut original, mut parts) = (Vec::new(), Vec::new());
            pose(f, act, land, &mut original);
            for tan in [(1., 0.56), (0.72, 0.58), (1.7, 0.63)] {
                let fit = Fit::of(f, tan);
                let lean = (0.11f32, -0.07f32);
                for left in [false, true] {
                    let by = follow_point(fit, tip, left, lean, land);
                    let new = pointed_grip(old, tip, by).unwrap();
                    let moved = |v| new.0 + new.1.go(old.1.back(v - old.0));
                    let end = moved(tip);
                    let (x, y) = fit.seen(end);
                    let x = if left { -x } else { x };
                    assert!((x - lean.0.tan() / tan.0).abs() < 1e-5 && (y - lean.1.tan() / tan.1).abs() < 1e-5);
                    assert!((end.0 - tip.0).abs() < 1e-5, "the fitted pose keeps its reach");
                    assert!(((end - new.0).len() - (tip - old.0).len()).abs() < 1e-5);
                    gem_matter::hands::regripped(f, act, land, new, &mut parts);
                    for slot in plan(f).slots.iter().filter(|s| s.zone == gem_matter::Zone::Held).step_by(97) {
                        let i = slot.part as usize;
                        assert!((parts[i].put(slot.at) - moved(original[i].put(slot.at))).len() < 0.001, "{weapon:?} warped at part {i}");
                    }
                    let radius = if weapon == Weapon::Spear { 0.030 } else { 0.034 };
                    for (side, anchor) in gem_matter::hands::limb_anchors(f).into_iter().enumerate() {
                        let Some((palm, _)) = anchor else { continue; };
                        let sign = if side == 0 { -1. } else { 1. };
                        let wrist = parts[palm].put(V(0.012, -(radius + 0.045) * sign, 0.));
                        let socket = new.0 + new.1.2 * gem_matter::hands::long_grips(f)[side];
                        assert!((wrist - socket).len() < 0.001, "{weapon:?} lost the grip");
                    }
                    assert_eq!(follow_point(fit, tip, left, lean, 2. / 7.), V::default());
                    assert_eq!(follow_point(fit, tip, left, lean, 5. / 7.), V::default());
                }
            }
        }
    }

    #[test]
    fn a_returning_spear_follows_the_same_point_when_the_other_hand_strikes() {
        use gem_core::Input;
        let mut camera = Camera::default();
        camera.tan = (1., 0.56);
        let pose = |hand, switch| {
            let mut w = World::lab(5);
            w.mobs.clear();
            w.player.weapon = Weapon::Sword;
            w.player.weapons = vec![Weapon::Sword, Weapon::Spear, Weapon::Knife];
            if hand == Hand::Left { assert!(w.equip_in(hand, Weapon::Sword).is_empty()); }
            assert!(w.equip_in(hand, Weapon::Spear).is_empty());
            assert!(w.equip_in(hand.other(), Weapon::Knife).is_empty());
            let mut hands = Hands::default();
            let mut out = Grains::default();
            let mut play = |input, w: &mut World| {
                w.step(&input);
                hands.hold(w, &w.events, &camera, &mut out, (640., 360.), w.time, DT, false, false, None);
                hands.last_held[hand.index()].map(|seen| seen.grip())
            };
            for _ in 0..60 { play(Input::default(), &mut w); }
            play(Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, ..Default::default() }, &mut w);
            for _ in 0..60 {
                if w.player.act != Act::Attack { break; }
                play(Input::default(), &mut w);
            }
            let grip = play(Input { attack: switch && hand == Hand::Left, offhand: switch && hand == Hand::Right,
                ..Default::default() }, &mut w).unwrap();
            assert_eq!(w.player.weapon, if switch { Weapon::Knife } else { Weapon::Spear });
            let frame = hands.returning[hand.index()].unwrap().frame(w.time).unwrap();
            assert!(frame.point.is_some() && (BLOW_LANDS..5. / 7.).contains(&frame.u), "the point was still settling");
            grip
        };
        for hand in Hand::ALL {
            let alone = pose(hand, false);
            let switched = pose(hand, true);
            assert!((alone.at - switched.at).len() < 0.001, "{hand:?} moved the spear's grip at the handoff");
            assert!((alone.turn.2 - switched.turn.2).len() < 0.001, "{hand:?} moved the spear's point at the handoff");
        }
    }

    #[test]
    fn a_hand_keeps_its_proportions_in_any_window() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        for (w, h) in [(1920f32, 1080f32), (500., 813.), (844., 393.), (390., 844.), (2560., 1080.), (1024., 768.)] {
            let up = 0.7f32;
            let tan = (up * w / h, up);
            for f in [Figure::ArmLantern, Figure::ArmShield, Figure::LegKick].into_iter().chain(Weapon::ALL.iter().copied().map(Weapon::arm)) {
                let fit = Fit::of(f, tan);
                let px = |v: V| { let s = fit.seen(v); (s.0 * w / 2., s.1 * h / 2.) };
                let (o, r, u) = (px(V(1., 0., 0.)), px(V(1., 0.1, 0.)), px(V(1., 0., 0.1)));
                assert!(close((r.0 - o.0) / (u.1 - o.1), 1.), "{f:?} at {w}x{h}");
                assert!(close(fit.seen(V(1., 0., -VIEW.1 / LENS)).1, -1.) && close(fit.seen(V(0.6, 0., -0.6 * VIEW.1 / LENS)).1, -1.), "{f:?} at {w}x{h}");
                // Where the middle of it was, it is.
                let m = middle(f);
                assert!(close(fit.seen(V(1., m, 0.)).0, m * LENS / VIEW.0), "{f:?} at {w}x{h}");
                if w / h == 16. / 9. { for v in [V(1., 0.3, 0.2), V(0.5, -0.1, -0.1)] { let s = fit.seen(v); assert!(close(s.0, v.1 / v.0 * LENS / VIEW.0) && close(s.1, v.2 / v.0 * LENS / VIEW.1)); } }
            }
        }
    }
}
