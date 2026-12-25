//! What the player holds: arms that are figures of grains like everything else, posed in the eye's own space (x ahead,
//! y right, z up, framed for the 640x360 view) and carried along with the eye. All the weight is in how they move.

use crate::camera::Camera;
use bytemuck::{Pod, Zeroable};
use crate::grains::Grains;
use gem_matter::{Act as Do, Figure, V, plan, pose, span};
use gem_core::ether::Body;
use gem_core::gear::{self, Gear};
use gem_core::takes::{in_grip, in_hand};
use gem_core::wounds::Ail;
use gem_core::{Act, Ev, Event, Weapon, World, tuning::*};
use crate::flame::{Flames, Source};
use gem_core::burning::Fuel;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// One picture for `hand.wgsl`: x, y, w, h in scene pixels; its place on the atlas; nothing, flash, glow gain / 2.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Grip { pub at: [f32; 4], pub rect: [u16; 4], pub extra: [f32; 4] }

pub struct Hands {
    pub grips: Vec<Grip>, held: Option<Weapon>, /// World time the last blow or shot began.
    since: f32, /// 0 out of sight .. 1 raised.
    up: f32, lamp: f32, still: f32, /// The lantern's flame, in scene pixels, while it is up.
    pub flame: Option<(f32, f32)>, /// The arms as worn as they are, and what there was to go by when they were last made.
    arms: Vec<(Figure, Worn, Body)>, revs: u32,
    /// What was taken up, as worn as it is.
    found: Option<(Worn, Figure, Body)>,
    /// How far up the shield is, and how hard it has just been struck.
    shield: f32, jolt: f32, /// The fire on the blade, and where it stands.
    blaze: Flames, bed: Vec<V>,
}
type Worn = (u32, u32, bool, (u32, u32), u32, u64);
impl Default for Hands { fn default() -> Self { Hands { grips: Vec::with_capacity(4), held: None, since: -99., up: 0., lamp: 0., still: 0., flame: None, arms: vec![], revs: 0, found: None, shield: 0., jolt: 0., blaze: Flames::default(), bed: vec![] } } }

/// Skin and sleeve with this many eighths of them wet with what runs in the player: in runs along the arm, not a speckle.
fn bloody(b: &mut Body, eighths: u32, of: gem_matter::Stuff) {
    if eighths == 0 { return; }
    let rgb = of.row().flow.map_or([92, 14, 20], |f| f.rgb);
    for (i, s) in b.skin.iter_mut().enumerate().filter(|(_, s)| matches!(s.stuff, gem_matter::Stuff::Flesh | gem_matter::Stuff::Cloth)) {
        let h = |n: usize| (n as u32).wrapping_mul(0x9e37_79b1) >> 24;
        if (h(i / 9) * 3 + h(i)) / 4 < eighths * 18 { s.rgb = [0, 1, 2].map(|k| ((rgb[k] as u32 * 4 + s.rgb[k] as u32) / 5) as u8); }
    }
}
fn smooth(k: f32) -> f32 { let k = k.clamp(0., 1.); k * k * (3. - 2. * k) }
/// Scene pixels at one unit ahead, for each unit across, as the arms were framed.
const LENS: f32 = 430.;
/// Half of the view they were framed in, in those pixels.
const VIEW: (f32, f32) = (320., 180.);
/// How much larger a thing off the floor is in the fist, where the five are drawn as large.
const NEARER: f32 = 1.3;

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
    /// From where it was framed to the eye's own space: ahead, to the right and up.
    pub(crate) fn put(&self, v: V) -> V { V(v.0, v.1 * self.scale + v.0 * self.by.0, v.2 * self.scale + v.0 * self.by.1) }
    /// Where that is on the screen, -1 to 1 to the right and up.
    pub(crate) fn seen(&self, v: V) -> (f32, f32) { let p = self.put(v); (p.1 / p.0 / self.tan.0, p.2 / p.0 / self.tan.1) }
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

/// How far on its way a blow is that the rules have brought to `t`, so long after their last step: between two steps it goes on, and is drawn
/// where everybody else is, up to one step behind.
fn between(t: f32, since: f32) -> f32 { (t + since - DT).clamp(0., t) }
/// The same of the player's. A blade that sticks is drawn where it sticks: one step before that it is still a third of its way off.
fn goes(p: &gem_core::Player, since: f32) -> f32 { if p.swing.hold > 0. { p.act_t } else { let t = between(p.act_t, since); if p.swing.met > 0. && p.swing.met <= p.act_t { t.max(p.swing.met) } else { t } } }

/// Changes with every place on it that takes fire or has burnt bare, and leaves the lowest eight bits to others.
fn alight(g: &Gear, w: Weapon) -> u32 { if g.blaze.on == w { (g.blaze.bare(w) as u32) << 8 | (g.blaze.lit as u32) << 20 } else { 0 } }
impl Hands {
    pub fn forget(&mut self) { self.held = None; self.since = -99.; self.up = 0.; }

    /// The body of an arm, made again when what it holds or has on has changed.
    fn arm(&mut self, f: Figure, w: Option<Weapon>, p: &gem_core::Player, bled: u32) -> &Body {
        let g = &p.gear;
        let now = (w.map_or(0, |w| g.nicked(w)), g.plates.as_ref().map_or(0, |p| p.1.worn), g.cracked && f == Figure::ArmLantern || w == Some(Weapon::Found), (w.map_or(0, |w| g.look_of(w) | alight(g, w)), g.shield.as_ref().filter(|_| f == Figure::ArmShield).map_or(0, |b| b.rev)), bled, p.limbs.look());
        let k = self.arms.iter().position(|a| a.0 == f).unwrap_or_else(|| { self.arms.push((f, (u32::MAX, 0, false, (0, 0), 0, 0), Body::default())); self.arms.len() - 1 });
        if self.arms[k].1 != now { let mut b = if f == Figure::ArmShield { gem_core::shields::hand(g, self.revs) } else { gear::hand(f, w, g, self.revs) }; gem_core::limbs::dress(&mut b, f, &p.limbs); bloody(&mut b, bled, p.limbs.bleeds()); self.revs = b.rev; self.arms[k] = (f, now, b); }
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
    fn piece(&mut self, g: &Gear) -> Option<(Figure, &Body)> {
        let k = g.piece.as_ref()?;
        let left = k.body.skin.iter().enumerate().filter(|(_, s)| s.held).fold(0u32, |h, (i, _)| h.wrapping_mul(31).wrapping_add(i as u32));
        let now = (g.nicked(Weapon::Found), left, false, (g.look_of(Weapon::Found), (g.blades[Weapon::Found as usize].char * 20.) as u32), alight(g, Weapon::Found), 0);
        if self.found.as_ref().is_none_or(|f| (f.0, f.1) != (now, k.figure)) { let (f, b) = in_hand(g, self.revs)?; self.revs = b.rev; self.found = Some((now, f, b)); }
        self.found.as_ref().map(|f| (f.1, &f.2))
    }

    /// `size`: the scene in pixels. `time`: between steps, like the camera.
    pub fn hold(&mut self, w: &World, events: &[Event], cam: &Camera, out: &mut Grains, size: (f32, f32), time: f32, dt: f32, bob: bool) {
        self.grips.clear();
        self.flame = None;
        let p = &w.player;
        // Down with one weapon, up with the next.
        if events.iter().any(|e| e.kind == Ev::Draw) && self.held == Some(p.weapon) { self.up = 0.; }
        if self.held.is_none() { self.held = Some(p.weapon); }
        let away = self.held != Some(p.weapon) || p.act == Act::Dead;
        self.up = (self.up + if away { -dt / 0.13 } else { dt / 0.26 }).clamp(0., 1.);
        if self.up == 0. && p.act != Act::Dead { self.held = Some(p.weapon); self.since = -99.; }
        let Some(weapon) = self.held else { return };
        let act_t = goes(p, time - w.time);
        if p.act == Act::Attack && weapon == p.weapon { self.since = time - act_t.min(time); }

        // The hands trail behind the eyes, and roll with the feet. In pixels, then in units at arm's length.
        self.still += dt;
        let gait = if bob { cam.gait } else { 0. };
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

        let (info, like) = (p.gear.info(weapon), p.gear.like(weapon));
        let t = time - self.since;
        let gun = info.balls > 0;
        let whole = info.windup + info.recovery;
        let f = match like { Weapon::Sword => Figure::ArmSword, Weapon::Spear => Figure::ArmSpear, Weapon::Axe => Figure::ArmAxe, Weapon::Pistol => Figure::ArmPistol, Weapon::Blunderbuss => Figure::ArmBlunderbuss, Weapon::Found => Figure::ArmSword };
        // The figure's own blow lands at 3/7 of its swing and a gun's shot at its start: the weapon's timing is stretched onto them.
        let (act, u) = if t >= whole { (Do::Idle, 0.) }
            else if gun {
                let shot = t - info.windup;
                let kick = span(f, Do::Attack).0;
                if shot < 0. { (Do::Idle, 0.) } else if shot < kick { (Do::Attack, shot / kick) } else { (Do::Open, ((shot - kick) / (info.recovery - kick).max(0.1)).min(1.)) }
            } else if t < info.windup { (Do::Attack, t / info.windup * 3. / 7.) } else { (Do::Attack, 3. / 7. + (t - info.windup) / info.recovery * 4. / 7.) };
        let kicking = p.act == Act::Kick;
        // What the hands hold sinks and swings out while the other end of the body is at work.
        let kicked = if kicking { smooth(act_t / kick::WINDUP) * (1. - smooth((act_t - kick::WINDUP) / (kick::LASTS - kick::WINDUP))) } else { 0. };
        // The arm goes out of its way to what the blow is meant for, as the rules have it, and comes back; what stops it throws it back.
        let goes = if gun || t >= whole { 0. } else if t < info.windup { smooth(t / info.windup) } else { 1. - smooth(((t - info.windup) / info.recovery * 7. / 4. - 1.).clamp(0., 1.)) };
        let cam = &cam.turned(p.swing.lean.0 * goes, p.swing.lean.1 * goes);
        let u = if act == Do::Attack && !gun && p.swing.bounces() && t > p.swing.met {
            // The same way back that it came, fast at first.
            let (met, k) = (if p.swing.met < info.windup { p.swing.met / info.windup * 3. / 7. } else { 3. / 7. + (p.swing.met - info.windup) / info.recovery * 4. / 7. }, ((t - p.swing.met) / (whole - p.swing.met).max(0.1)).min(1.));
            met * (1. - k).powi(3)
        } else { u };
        let low = (1. - smooth(self.up)) * 0.45 + kicked * 0.10;
        let lit = p.blade_lit_until > time && !gun;
        let shift = V(0., (bx + sway.0) * k, -(by + breath + sway.1 + sink) * k - low - sag);
        let (glow, hot) = (if lit { 0.1 } else { 0. }, if gun { 0. } else { p.blade_glows(time) });
        out.held(f, self.arm(f, (!gun).then_some(weapon), p, bled), act, u, shift, cam, glow, hot);
        if let (Weapon::Found, Some(k)) = (weapon, &p.gear.piece) {
            let (at, to) = gem_matter::hands::grip(f, act, u);
            let parts = in_grip(k.figure, k.grip, at, to, NEARER);
            if let Some((of, b)) = self.piece(&p.gear) { out.held_as(f, of, b, &parts, shift, cam, glow, hot); }
        }
        // On whatever was drawn last, which is what the hand holds.
        self.blaze.begin();
        if p.gear.blaze.lit != 0 && !gun { self.burns(f, p, cam, out, dt); }

        // The lantern hangs from the other hand and swings a little behind it. Loading a gun needs that hand.
        let busy = gun && act == Do::Open;
        self.lamp += ((if p.lamp_up && !busy && p.act != Act::Dead { p.raise.clamp(0.12, 1.) } else { 0. }) - self.lamp).clamp(-dt * 6., dt * 6.);
        if self.lamp > 0. {
            let (act, u) = if self.lamp < 1. { (Do::Cast, smooth(self.lamp)) } else { (Do::Idle, (self.still / span(Figure::ArmLantern, Do::Idle).0.max(0.1)).fract()) };
            let shift = V(0., (-bx * 0.7 + sway.0 * 1.25) * k, -(-by * 0.6 + breath * 0.7 + sway.1 * 1.2 + sink) * k);
            if let Some(at) = out.held(Figure::ArmLantern, self.arm(Figure::ArmLantern, None, p, bled), act, u, shift, cam, 0., 0.) {
                // Where its fire is on the screen, for the light it throws and the glass it shines through.
                self.flame = Some((size.0 * (0.5 + at.0 * 0.5), size.1 * (0.5 - at.1 * 0.5)));
            }
        }
        // The shield comes up where the lantern was, and is out of the way of the player's own blow.
        self.jolt = (self.jolt - dt * 5.).max(0.);
        if events.iter().any(|e| e.kind == Ev::Blocked && e.mob.is_none()) { self.jolt = 1.; }
        let to = if p.gear.shield.is_none() || !p.left_hand_free() || busy || p.act == Act::Dead { 0. } else if p.act == Act::Attack { 0.6 } else { 1. };
        self.shield += (to - self.shield).clamp(-dt * 5., dt * 5.);
        if p.gear.shield.is_none() { self.shield = 0.; }
        if self.shield > 0. {
            let (act, u) = if self.shield < 1. { (Do::Cast, self.shield) } else { (Do::Idle, 0.) };
            let shift = V(-0.12 * self.jolt * self.jolt, (-bx * 0.7 + sway.0 * 1.1) * k, -(-by * 0.6 + breath * 0.7 + sway.1 * 1.1 + sink) * k - 0.03 * self.jolt);
            out.held(Figure::ArmShield, self.arm(Figure::ArmShield, None, p, bled), act, u, shift, cam, 0., 0.);
        }
        // It lands halfway through its own time, and when the rules say it does.
        if kicking {
            let u = if act_t < kick::WINDUP { act_t / kick::WINDUP * 0.5 } else { 0.5 + (act_t - kick::WINDUP) / (kick::LASTS - kick::WINDUP) * 0.5 };
            out.held(Figure::LegKick, self.arm(Figure::LegKick, None, p, bled), Do::Attack, u.min(1.), V::default(), cam, 0., 0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// On a screen of 144 a second no picture of a blow is like the one before, and none leaps.
    #[test]
    fn a_blow_goes_on_between_two_steps() {
        let (mut t, mut owed, mut was) = (0f32, 0f32, 0f32);
        for i in 0..200 {
            owed += 1. / 144.;
            while owed >= DT { owed -= DT; t += DT; }
            let now = between(t, owed);
            if i > 4 { assert!((now - was - 1. / 144.).abs() < 1e-4, "{was} to {now}"); }
            was = now;
        }
        assert_eq!((between(0.2, DT), between(0., 0.)), (0.2, 0.));
    }
    /// Where a blade is drawn is where the rules have it: as large, and in the very moment in which it meets somebody.
    #[test]
    fn a_blade_is_drawn_where_it_meets_somebody() {
        let up = 9f32 / 16.;
        let fit = Fit::of(Figure::ArmSword, (1., up));
        assert!((fit.scale - gem_core::tuning::contact::SEEN).abs() < 1e-3 && fit.by.0.abs() < 1e-3 && fit.by.1.abs() < 1e-3);
        let mut p = gem_core::Player { act_t: 0.13, ..Default::default() };
        assert!(goes(&p, 0.) < 0.13);
        p.swing.hold = 0.05;
        assert_eq!(goes(&p, 0.), 0.13);
        // And it goes on from there.
        (p.swing.hold, p.swing.met, p.act_t) = (0., 0.13, 0.14);
        assert_eq!(goes(&p, 0.), 0.13);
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

    /// Upright, wide or as it was framed: a hand is as tall for its width as ever, and comes up from the lower edge.
    #[test]
    fn a_hand_keeps_its_proportions_in_any_window() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        for (w, h) in [(1920f32, 1080f32), (500., 813.), (844., 393.), (390., 844.), (2560., 1080.), (1024., 768.)] {
            let up = 0.7f32;
            let tan = (up * w / h, up);
            for f in [Figure::ArmSword, Figure::ArmLantern, Figure::ArmPistol, Figure::ArmShield, Figure::LegKick] {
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
