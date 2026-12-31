//! What the game asks of the arms. The timing and the line are those of `core/src/contact.rs` and `render/src/hands.rs`, which this crate cannot see.
#![allow(dead_code)]
use gem_matter::hands::{BLOW_LANDS, LIVE_SPAN, grip};
use gem_matter::{Act, Figure, Part, V, Zone, plan, pose};
use gem_matter::sinew::guards::{self, Sight, Stance};
use gem_matter::sinew::measure::{STEPS, UNIT};
use gem_matter::sinew::plan::{Beats, Plan, Planning};
use gem_matter::sinew::wields::{Wields, beats};
use gem_matter::sinew::{Arms, Ask, Tool};

pub const SEEN: f32 = 1.34375;
const GUARD: f32 = 0.16;
const END: f32 = 0.16;

#[derive(Clone, Copy)]
pub struct Weapon { pub f: Figure, pub name: &'static str, pub tool: Tool, /// The foot of the edge and the end as the rules have them, which are not
    /// drawn any longer: only the two rays to them count.
    pub ruled: [V; 2], /// Where the butt is.
    pub butt: f32, pub wields: Wields }
/// How long and how wide the drawn weapon is against its figure, `make::proportions`.
fn size(f: Figure) -> (f32, f32) { if f == Figure::ArmMaul { (1.22, 1.28) } else { (1., 1.) } }
pub fn end(f: Figure, act: Act) -> V {
    let mut parts: Vec<Part> = vec![];
    pose(f, act, BLOW_LANDS, &mut parts);
    let (at, turn) = grip(f, act, BLOW_LANDS);
    let held: Vec<V> = plan(f).slots.iter().filter(|s| s.zone == Zone::Held).map(|s| turn.back(parts[s.part as usize].put(s.at) - at)).collect();
    let long = held.iter().map(|v| v.2).fold(0., f32::max);
    let (sum, n) = held.iter().filter(|v| v.2 > long - END).fold((V::default(), 0.), |a, v| (a.0 + *v, a.1 + 1.));
    sum * (1. / f32::max(n, 1.))
}
pub fn weapon(f: Figure) -> Weapon {
    let size = size(f);
    let e = end(f, Act::Attack);
    let ruled = [V(0., 0., GUARD * size.0), V(e.0 * size.1, e.1 * size.1, e.2 * size.0)];
    let wields = Wields::of(f, ruled, 1., 1.).unwrap();
    Weapon { f, name: if f == Figure::ArmMaul { "Maul" } else { "Sword" }, tool: wields.tool, ruled: ruled.map(|v| v * UNIT), butt: wields.butt, wields }
}

/// How far the weapon is off the line of the rules as seen from the eye, one tile ahead: its end from theirs, and the foot of theirs from it.
pub fn astray(w: &Weapon, h: &guards::Haft, act: Act, u: f32) -> (f32, f32) {
    let [foot, end] = slopes(w, act, u);
    let see = |p: V| { let q = h.at + h.turn.go(p); (q.1 / q.0, q.2 / q.0) };
    let (a, b) = (see(w.tool.foot), see(w.tool.end));
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    let k = (((foot.0 - a.0) * x + (foot.1 - a.1) * y) / (x * x + y * y)).clamp(0., 1.);
    ((b.0 - end.0).hypot(b.1 - end.1), (a.0 + x * k - foot.0).hypot(a.1 + y * k - foot.1))
}
/// Where the rules have the line of it: the places of the foot and the end, one tile ahead.
pub fn slopes(w: &Weapon, act: Act, u: f32) -> [(f32, f32); 2] {
    let s = sight(w, act, u);
    [s.foot, s.end].map(|v| (v.1 / v.0.max(0.1), v.2 / v.0.max(0.1)))
}
/// Where a place is seen, one tile ahead. `lens`: what the game widens its hands by.
pub fn seen(v: V, lens: f32) -> (f32, f32) { (v.1 * lens / v.0.max(0.05), v.2 * lens / v.0.max(0.05)) }
/// Whether the middle of a fist is in a picture of 90 degrees and 16 to 9, or not further out than half a fist.
pub fn in_picture(fist: V, lens: f32) -> bool { let ((y, z), half) = (seen(fist, lens), if lens > 1. { 0.047 / UNIT } else { 0.047 } / fist.0.max(0.05)); fist.0 > 0.05 && y.abs() < 1. + half * 0.5 && z.abs() < 9. / 16. + half * 0.5 }
pub fn sight(w: &Weapon, act: Act, u: f32) -> Sight {
    let (at, turn) = grip(w.f, act, u);
    let eye = |v: V| { let v = at + turn.go(v * (1. / UNIT)); V(v.0, v.1 * SEEN, v.2 * SEEN) };
    Sight { foot: eye(w.ruled[0]), end: eye(w.ruled[1]) }
}
fn sm(k: f32) -> f32 { let k = k.clamp(0., 1.); k * k * (3. - 2. * k) }
pub fn live_share(u: f32) -> f32 {
    let (from, to) = LIVE_SPAN;
    sm(u / from * 2. - 1.) * (1. - sm((u - to) * 7.))
}
pub fn stroke_phase(age: f32, wind: f32, recover: f32) -> f32 { if age < wind { age / wind * BLOW_LANDS } else { BLOW_LANDS + (age - wind) / recover * 4. / 7. } }

pub fn rest(f: Figure) -> Stance { weapon(f).wields.rest }
pub fn beats_of(w: &Weapon, act: Act) -> Beats { let c = clips(w.f).into_iter().find(|c| c.act == act).unwrap(); beats(c.wind, c.back) }
pub fn body(w: &Weapon, act: Act) -> &'static guards::Blow { w.wields.body(act) }
pub fn edge(w: &Weapon, act: Act, u: f32) -> V { let e = grip(w.f, act, u).1.0; V(e.0, e.1 * SEEN, e.2 * SEEN) }
pub fn plan_of(w: &Weapon, act: Act, has: [bool; 2]) -> Plan {
    // A sword in the left hand has the left side of the trunk behind it. With a maul the right shoulder is back already.
    let b = body(w, act);
    if !has[1] && w.tool.other.is_none() { plan_with(w, act, has, &b.lefthanded()) } else { plan_with(w, act, has, b) }
}
pub fn plan_with(w: &Weapon, act: Act, has: [bool; 2], body: &guards::Blow) -> Plan { let mut p = planning(w, act, has, body); while !p.work(64) {} *p.plan() }
pub fn planning(w: &Weapon, act: Act, has: [bool; 2], body: &guards::Blow) -> Planning { Planning::new(&w.tool, &rest(w.f), body, beats_of(w, act), has, |u| ruled(w, act, u)) }
pub fn sound(p: &Planning, w: &Weapon, act: Act) -> bool { p.sound(|u| ruled(w, act, u)) }
/// The line of the rules and how the edge looks.
pub fn ruled(w: &Weapon, act: Act, u: f32) -> (Sight, V) { (sight(w, act, u), edge(w, act, u)) }
pub fn ask(w: &Weapon, plan: &Plan, act: Act, u: f32) -> Ask { ask_with(w, plan, act, u, rest(w.f)) }
pub fn ask_with(w: &Weapon, plan: &Plan, act: Act, u: f32, stance: Stance) -> Ask {
    let held = Wields { rest: stance, ..w.wields };
    let through = LIVE_SPAN.1;
    match act {
        Act::Idle => held.stands(),
        Act::Carry => held.wards(u),
        // Once the edge is through the arms find their own way home, and are there when the rules let the player act again.
        _ if u > through => held.returns((u - through) / (1. - through)),
        _ => held.strikes(plan, u, live_share(u), |u| ruled(w, act, u)),
    }
}
/// After an edge has met something that stops it the arms go home from there: `met` is when that was, in seconds, and `t` is now.
pub fn ask_back(w: &Weapon, c: &Clip, met: f32, t: f32) -> Ask { w.wields.returns((t - met) / (c.long() - met)) }

#[derive(Clone, Copy)]
pub struct Clip { pub act: Act, pub name: &'static str, pub wind: f32, pub back: f32 }
impl Clip {
    pub fn long(&self) -> f32 { self.wind + self.back }
    /// Which act and how far, so many seconds in.
    pub fn at(&self, t: f32) -> (Act, f32) {
        if t < 0. || t >= self.long() { return (Act::Idle, 0.); }
        if self.act == Act::Carry { return (Act::Carry, sm(t / 0.045) * (1. - sm((t - 0.185) / 0.155))); }
        (self.act, stroke_phase(t, self.wind, self.back))
    }
}
pub fn clips(f: Figure) -> Vec<Clip> {
    let c = |act, name, wind, back| Clip { act, name, wind, back };
    if f == Figure::ArmMaul {
        vec![c(Act::Carry, "parry", 0.17, 0.17), c(Act::Attack, "blow 1", 0.34, 0.48), c(Act::Stir, "blow 2 (return)", 0.30, 0.41), c(Act::Open, "special", 0.78, 1.10),
            c(Act::Charge, "charged", 0.549, 0.561), c(Act::Fell, "charged from above", 0.549, 0.561)]
    } else {
        vec![c(Act::Carry, "parry", 0.17, 0.17), c(Act::Attack, "blow 1", 0.23, 0.41), c(Act::Stir, "blow 2 (return)", 0.16, 0.26), c(Act::Open, "special (thrust)", 0.32, 0.62),
            c(Act::Charge, "charged", 0.4005, 0.4785), c(Act::Reap, "charged from its own side", 0.4005, 0.4785)]
    }
}
/// One tick of the rules, four steps, ending at `t`.
pub fn tick(arms: &mut Arms, w: &Weapon, plan: &Plan, c: &Clip, t: f32) {
    for i in (0..4).rev() { let (act, u) = c.at(t - i as f32 / STEPS); arms.step(&w.tool, &ask(w, plan, act, u)); }
}
