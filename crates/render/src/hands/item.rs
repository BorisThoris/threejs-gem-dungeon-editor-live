//! An item comes off the belt, is used in view, and goes back out of sight.

use super::{Body, Camera, Do, Figure, Fit, Grains, Hands, V, smooth};
use gem_core::{World, data::Family, item_use::ItemUse};
use gem_matter::{pitch, plan, pose, roll, yaw, R};
use std::sync::OnceLock;

impl Hands {
    pub(crate) fn item_figure(work: ItemUse, tint: &[u8]) -> Figure {
        if work.item.info().family == Family::Scroll && work.progress() > 0.38 { Figure::RCant }
        else { gem_core::lying::look(work.item as usize, tint) }
    }

    pub(super) fn use_item(&mut self, w: &World, work: ItemUse, cam: &Camera, out: &mut Grains) {
        let p = &w.player;
        let progress = work.progress().clamp(0., 1.);
        let raise = smooth(progress / 0.32);
        let turn = smooth((progress - 0.38) / 0.62);
        let lower = smooth(work.recovery());
        let local = if cam.calm { 0.55 } else { 1. };
        let family = work.item.info().family;
        let (x, y, z, tilt, size, support) = match family {
            Family::Potion => (0.78 - 0.14 * turn * local, 0.24 - 0.09 * turn, -0.31 + 0.20 * turn * local, -1.32 * turn * local, 0.53, 1. - smooth((progress - 0.48) / 0.28)),
            Family::Scroll => (0.82, 0.19 - 0.05 * turn, -0.28 + 0.03 * turn, -0.24, 0.75, 1.),
            Family::Device => (0.74 + 0.15 * turn, 0.24, -0.27 - 0.12 * turn, 0.30 * turn, 0.48, 0.),
            Family::Bomb => (0.82 + 0.09 * turn, 0.24, -0.30 - 0.09 * turn, -0.13 * turn, 0.52, 1. - smooth((progress - 0.75) / 0.25)),
        };
        let arm = Figure::ArmSatchelRight;
        let at = V(x, y, z - 0.39 * (1. - raise + lower));
        let shift = smooth(progress / 0.27) * (1. - lower);
        if shift < 0.97 && let Some(weapon) = p.visible_weapon_in(p.weapon_hand()) {
            let f = p.gear.like(weapon).arm();
            let arms = self.arm(f, Some(weapon), p, 0);
            out.held_on(f, arms, Do::Idle, 0., V(-0.19, shift * 0.19, 0.09 - 0.68 * shift), cam, 0., 0., p.weapon_hand() == gem_core::wield::Hand::Left);
        }
        let mut parts = std::mem::take(&mut out.spare[0]);
        pose(arm, Do::Idle, 0., &mut parts);
        let hand = R(V(0.78, -0.15, 0.12), V(0., 0.63, 0.05), V(0., 0., 0.64));
        for q in &mut parts { q.at = hand.go(q.at); q.turn = hand.then(q.turn); }
        out.held_as_on(arm, arm, self.arm(arm, None, p, 0), &parts, at, cam, 0., 0., false);
        if support > 0. {
            let reach = smooth(progress / 0.27) * support;
            let grip = V(x - 0.02, if family == Family::Scroll { 0.11 } else { -0.10 }, at.2 + 0.045 - 0.29 * (1. - reach));
            out.held_as_on(arm, arm, self.arm(arm, None, p, 0), &parts, grip, cam, 0., 0., true);
        }
        if !work.spent() || matches!(family, Family::Potion | Family::Scroll) {
            let f = Self::item_figure(work, &w.lore.tint);
            let r = match f {
                Figure::RCant => yaw(-0.15).then(pitch(0.62)).then(roll(0.14 - 0.2 * turn)),
                Figure::Scroll => yaw(1.38).then(roll(-0.12)),
                _ => yaw(0.16).then(pitch(tilt)),
            };
            let mid = gem_core::lying::side(f).mid;
            pose(f, Do::Idle, 0., &mut parts);
            let neck = if family == Family::Potion { smooth((progress - 0.30) / 0.20) } else { 0. };
            let center = V(0.105, if family == Family::Scroll { -0.14 * turn } else { -0.01 }, 0.09);
            for q in &mut parts {
                let cork = if neck > 0. && q.at.2 > 0.445 {
                    V(-0.04, -0.17, 0.065 - 0.42 * smooth((progress - 0.51) / 0.28)) * neck
                } else { V::default() };
                q.at = center + r.go(q.at - mid) * size + cork;
                q.turn = r.then(R(q.turn.0 * size, q.turn.1 * size, q.turn.2 * size));
            }
            let plain = Body::default();
            let (body, glow) = if f == Figure::RCant { (reading_leaf(), 0.50) } else { (&plain, 0.12) };
            out.held_as_on(arm, f, body, &parts, at, cam, glow, 0., false);
        }
        if family == Family::Bomb && progress > 0.62 && !work.spent() {
            let fit = Fit::of(arm, cam.tan);
            let [eye, right, up, forward] = [cam.eye, cam.right, cam.up, cam.fwd].map(|v| V(v[0], v[1], v[2]));
            let span = if cam.calm { 0.3 } else { 1. };
            for i in 0..5 {
                let age = (progress * 5. + i as f32 * 0.21).fract() * span;
                let local = fit.put(at + V(0.11, (i as f32 - 2.) * 0.028 * age, 0.23 + 0.10 * age));
                let at = eye + forward * local.0 + right * local.1 + up * local.2;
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
