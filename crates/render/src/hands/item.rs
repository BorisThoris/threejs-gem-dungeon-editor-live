//! An item comes out of its place, is used in view, and goes back out of sight.

use super::{Body, Camera, Do, Figure, Fit, Grains, Hands, V, smooth};
use gem_core::{Item, World, data::Family, item_use::ItemUse, tuning::{bags::{BELT, WIDE}, item_use::THROW}};
use gem_matter::{pitch, plan, pose, roll, yaw, R};
use std::sync::OnceLock;

pub(crate) struct Reach { left: bool, pocket: bool, depth: f32, spread: f32, grasp: f32, lift: f32 }

impl Reach {
    pub(crate) fn slot(slot: usize) -> Self {
        let pocket = slot >= BELT;
        let place = slot.saturating_sub(BELT);
        let column = if pocket { place % WIDE } else { slot };
        let left = column < WIDE / 2;
        let spread = (column as f32 - (WIDE as f32 - 1.) * 0.5).abs();
        let depth = (place / WIDE) as f32;
        let (grasp, lift) = if pocket { (0.17, 0.41) } else { (0.09, 0.32) };
        Self { left, pocket, depth, spread, grasp, lift }
    }

    pub(crate) fn side(&self) -> usize { usize::from(!self.left) }
    pub(crate) fn reaches(&self, progress: f32) -> f32 { smooth(progress / self.grasp) }
    pub(crate) fn raised(&self, progress: f32) -> f32 { smooth((progress - self.grasp) / (self.lift - self.grasp)) }

    fn near(&self) -> V {
        if self.pocket { V(0.39 - 0.041 * self.depth, 0.57 + 0.09 * self.spread, -0.75 - 0.06 * self.depth) }
        else { V(0.57, 0.33 + 0.19 * self.spread, -0.68) }
    }

    pub(crate) fn from(&self, bag: V, size: f32) -> V {
        let side = if self.left { -1. } else { 1. };
        if self.pocket {
            bag + V(0.06 - self.depth * 0.047, side * (0.26 + 0.045 * self.spread), 0.16 - self.depth * 0.053) * size
        } else {
            V(0.21 - 0.07 * self.spread, side * (0.16 + 0.14 * self.spread), -0.04) * size + V(0., 0., bag.2)
        }
    }

    pub(crate) fn carries(&self, work: ItemUse) -> bool {
        work.progress() >= self.grasp
            && (!work.spent() || matches!(work.item.info().family, Family::Potion | Family::Scroll))
    }

    fn wrist(&self, ready: V, progress: f32, lower: f32) -> V {
        let reaches = self.reaches(progress);
        let low = ready - V(0., 0., 0.39);
        let start = low.lerp(self.near(), reaches);
        start.lerp(ready, self.raised(progress)).lerp(low, lower)
    }
}

/// The last frame holding a star meets the place from which the world sends it.
pub(crate) fn letting_go(work: ItemUse) -> f32 {
    let last = 1. - 1. / f32::from(THROW.0);
    smooth((work.progress() - 0.77) / (last - 0.77)) * (1. - smooth(work.recovery() / 0.28))
}

fn star_grip(cam: &Camera, arm: Figure, at: V, centre: V, left: bool, launch: V, send: f32) -> (V, V) {
    let [right, up, ahead] = cam.local([launch.0, launch.1, launch.2]);
    let right = if left { -right } else { right };
    let fit = Fit::of(arm, cam.tan);
    let star = fit.unput(V(ahead, right, up)) - centre;
    // Keep the forearm in front of the eye when the star leaves below the near edge.
    let wrist = if ahead < 0.20 { fit.unput(V(0.20, right, up - (0.20 - ahead) * 0.45)) - centre } else { star };
    (at.lerp(wrist, send), at.lerp(star, send))
}

impl Hands {
    pub(crate) fn item_figure(work: ItemUse, tint: &[u8]) -> Figure {
        if work.item.info().family == Family::Scroll && work.progress() > 0.38 { Figure::RCant }
        else { gem_core::lying::look(work.item as usize, tint) }
    }

    pub(super) fn use_item(&mut self, w: &World, work: ItemUse, cam: &Camera, out: &mut Grains) {
        let p = &w.player;
        let progress = work.progress().clamp(0., 1.);
        let reach = Reach::slot(work.slot as usize);
        let raise = reach.raised(progress);
        let turn = smooth((progress - 0.38) / 0.62);
        let lower = smooth(work.recovery());
        let local = if cam.calm { 0.55 } else { 1. };
        let family = work.item.info().family;
        let (x, y, z, tilt, size, support) = match family {
            Family::Potion => (0.78 - 0.14 * turn * local, 0.24 - 0.09 * turn, -0.31 + 0.20 * turn * local, -1.32 * turn * local, 0.53, 1. - smooth((progress - 0.48) / 0.28)),
            Family::Scroll => (0.82, 0.19 - 0.05 * turn, -0.28 + 0.03 * turn, -0.24, 0.75, 1.),
            Family::Device => (0.74 + 0.15 * turn, 0.24, -0.27 - 0.12 * turn, 0.30 * turn, 0.48, 0.),
            Family::Bomb => (0.82 + 0.09 * turn, 0.24, -0.30 - 0.09 * turn, -0.13 * turn, 0.52, 1. - smooth((progress - 0.75) / 0.25)),
            Family::Throw => {
                let ready = smooth((progress - 0.32) / 0.43) * (1. - lower);
                let send = letting_go(work);
                (0.82 - 0.55 * ready, 0.23 + 0.03 * ready, -0.31 + 0.13 * ready * local,
                    -0.66 * ready + 0.53 * send, 0.7, 0.)
            }
        };
        let arm = Figure::ArmSatchelRight;
        let ready = reach.wrist(V(x, y, z), progress, lower);
        let star_centre = V(0.06, -0.035, 0.205);
        let send = letting_go(work);
        let (at, item_at) = if work.item == Item::ThrowingStar && send > 0. {
            star_grip(cam, arm, ready, star_centre, reach.left, w.star_launch(p), send)
        } else { (ready, ready) };
        let shift = reach.reaches(progress) * (1. - smooth((lower - 0.62) / 0.38));
        if shift < 0.97 && let Some(weapon) = p.visible_weapon_in(p.weapon_hand()) {
            let f = p.gear.like(weapon).arm();
            let arms = self.arm(f, Some(weapon), p, 0);
            out.held_on(f, arms, Do::Idle, 0., V(-0.19, shift * 0.19, 0.09 - 0.68 * shift), cam, 0., 0., p.weapon_hand() == gem_core::wield::Hand::Left);
        }
        let mut parts = std::mem::take(&mut out.spare[0]);
        pose(arm, Do::Idle, 0., &mut parts);
        let hand = R(V(0.78, -0.15, 0.12), V(0., 0.63, 0.05), V(0., 0., 0.64));
        for q in &mut parts { q.at = hand.go(q.at); q.turn = hand.then(q.turn); }
        out.held_as_on(arm, arm, self.arm(arm, None, p, 0), &parts, at, cam, 0., 0., reach.left);
        if support * raise > 0. {
            let support = raise * support;
            let grip = V(x - 0.02, if family == Family::Scroll { 0.11 } else { -0.10 }, at.2 + 0.045 - 0.29 * (1. - support));
            out.held_as_on(arm, arm, self.arm(arm, None, p, 0), &parts, grip, cam, 0., 0., !reach.left);
        }
        if reach.carries(work) {
            let f = Self::item_figure(work, &w.lore.tint);
            let r = match f {
                Figure::RCant => yaw(-0.15).then(pitch(0.62)).then(roll(0.14 - 0.2 * turn)),
                Figure::Scroll => yaw(1.38).then(roll(-0.12)),
                Figure::ThrowingStar => roll(0.20 - turn * 0.5).then(pitch(1.12 + tilt * 0.36)),
                _ => yaw(0.16).then(pitch(tilt)),
            };
            let mid = gem_core::lying::side(f).mid;
            pose(f, Do::Idle, 0., &mut parts);
            let neck = if family == Family::Potion { smooth((progress - 0.30) / 0.20) } else { 0. };
            let center = if family == Family::Throw { star_centre }
                else { V(0.105, if family == Family::Scroll { -0.14 * turn } else { -0.01 }, 0.09) };
            for q in &mut parts {
                let cork = if neck > 0. && q.at.2 > 0.445 {
                    V(-0.04, -0.17, 0.065 - 0.42 * smooth((progress - 0.51) / 0.28)) * neck
                } else { V::default() };
                q.at = center + r.go(q.at - mid) * size + cork;
                q.turn = r.then(R(q.turn.0 * size, q.turn.1 * size, q.turn.2 * size));
            }
            let plain = Body::default();
            let (body, glow) = if f == Figure::RCant { (reading_leaf(), 0.50) } else { (&plain, 0.12) };
            out.held_as_on(arm, f, body, &parts, item_at, cam, glow, 0., reach.left);
        }
        if family == Family::Bomb && progress > 0.62 && !work.spent() {
            let fit = Fit::of(arm, cam.tan);
            let [eye, right, up, forward] = [cam.eye, cam.right, cam.up, cam.fwd].map(|v| V(v[0], v[1], v[2]));
            let span = if cam.calm { 0.3 } else { 1. };
            for i in 0..5 {
                let age = (progress * 5. + i as f32 * 0.21).fract() * span;
                let local = fit.put(at + V(0.11, (i as f32 - 2.) * 0.028 * age, 0.23 + 0.10 * age));
                let hand = if reach.left { -1. } else { 1. };
                let at = eye + forward * local.0 + right * (local.1 * hand) + up * local.2;
                out.live.push(crate::grains::dot(at, 0.012 * (1. - age * 0.65), 0, [255, 170 + i * 12, 74], 3, up, 0, 0));
            }
        }
        out.spare[0] = parts;
    }
}

/// The writing catches the light as the paper opens, without changing how a found scroll looks.
fn reading_leaf() -> &'static Body {
    static LEAF: OnceLock<Body> = OnceLock::new();
    LEAF.get_or_init(|| {
        let f = Figure::RCant;
        let mut b = Body::whole(f);
        for (slot, grain) in plan(f).slots.iter().zip(&mut b.skin) {
            if slot.stuff != gem_matter::Stuff::Bone { continue; }
            let V(x, y, _) = slot.at;
            let col = ((x + 0.2) / gem_matter::GRAIN).round() as i32;
            let row = ((y + 0.24) / gem_matter::GRAIN).round() as i32;
            let edge = x.abs() > 0.177 || y.abs() > 0.208;
            let ink = x.abs() < 0.133 && y.abs() < 0.158 && (row % 3 == 0 && col % 4 != 0 || row % 3 == 1 && (col + row) % 4 == 2);
            (grain.rgb, grain.glow) = if edge { ([143, 97, 60], 45) }
                else if ink { ([75, 43, 36], 28) }
                else { ([239, 211, 157], 114) };
        }
        b
    })
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_first_person_hands_put_the_star_on_its_world_launch_point() {
        let arm = Figure::ArmSatchelRight;
        let centre = V(0.06, -0.035, 0.205);
        let mut cam = Camera::default();
        cam.eye = [9.5, 2.24, 1.35];
        cam.fwd = [0., -1., 0.];
        cam.right = [1., 0., 0.];
        cam.up = [0., 0., 1.];
        for (w, h) in [(1280, 720), (844, 390)] {
            cam.lens(90., w, h);
            for left in [false, true] { for distance in [0.07, 0.35] {
                let launch = V(9.53, 2.24 - distance, 1.15);
                let (wrist, star) = star_grip(&cam, arm, V::default(), centre, left, launch, 1.);
                let part = gem_matter::Part { at: centre, turn: R::ID };
                let drawn = Grains::held_part(arm, part, star, &cam, left);
                assert!((drawn.at - launch).len() < 0.0001, "{w} {left} {distance}");
                let wrist = Grains::held_part(arm, part, wrist, &cam, left);
                assert!(cam.local([wrist.at.0, wrist.at.1, wrist.at.2])[2] >= 0.1999);
            } }
        }
    }

    #[test]
    fn the_hand_reaches_the_chosen_loop_or_pocket_before_lifting_the_item() {
        let ready = V(0.78, 0.24, -0.31);
        let left = Reach::slot(0);
        let right = Reach::slot(BELT - 1);
        let top = Reach::slot(BELT);
        let bottom = Reach::slot(BELT + WIDE);
        assert!(left.left && !right.left && top.left);
        assert_eq!(left.wrist(ready, left.grasp, 0.), right.wrist(ready, right.grasp, 0.));
        assert!(top.grasp > left.grasp && top.lift > left.lift);
        assert!(bottom.near().0 < top.near().0 && bottom.near().2 < top.near().2);
        for reach in [left, right, top, bottom] {
            assert!((reach.wrist(ready, reach.grasp, 0.) - reach.near()).len() < 0.00001);
            assert!((reach.wrist(ready, reach.lift, 0.) - ready).len() < 0.00001);
        }
    }
}
