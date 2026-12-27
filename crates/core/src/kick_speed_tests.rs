//! The boot reads the speed of the fitted part at its contact.

use super::{KickContact, Meets, shares, unmoved};
use crate::blow::Met;
use crate::map::Floor;
use crate::state::{Ev, Mode, World};
use crate::tumble::Limp;
use gem_matter::V;
use gem_matter::same::Same;

fn along(hit: KickContact) -> V {
    let (s, c) = hit.angle.sine_cosine();
    V(c, s, 0.)
}

fn lever(w: &World, hit: KickContact, point: V) -> V {
    let m = &w.mobs[0];
    point - V(0., 0., m.pose_root(&w.floor, 1.).2) - m.limp.as_ref().unwrap().limbs[hit.bone].at
}

fn fitted(shield: bool) -> (World, KickContact) {
    let mut floor = Floor::lab(5);
    floor.spawns.clear();
    floor.things.clear();
    let mut w = World::lab_on(floor);
    let id = w.lab_guard(9.5, 6., true);
    let down = std::f32::consts::FRAC_PI_2;
    {
        let m = &mut w.mobs[0];
        m.set(Mode::Idle);
        (m.face, m.since, m.t) = (down, 1., 0.7);
    }
    if shield { w.lab_shield(Some(id)); }
    let m = &w.mobs[0];
    let mut pose = Vec::new();
    m.stand_in(&w, 1., &mut pose, &mut Default::default());
    w.mobs[0].limp = Some(Box::new(Limp::of(m.figure(), &m.body, &pose, V::default()).unwrap()));

    for dx in [0., 0.2, -0.2] {
        let (x, y) = (9.5 + dx, 7.2);
        let z = w.floor.ground_at(x, y);
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py, p.z, p.pz) = (x, y, x, y, z, z);
        (p.face, p.vx, p.vy, p.vz) = ((6. - y).arctangent2(9.5 - x), 0., 0., 0.2);
        for pitch in [0., -0.2, 0.2, -0.4, 0.4] {
            w.sim.pitch = pitch;
            let (Meets::Mob(0), Some(hit)) = w.kick_target() else { continue };
            if hit.shield.is_some() != shield { continue; }
            let point = hit.shield.map_or(hit.at, |(_, grip)| grip);
            let axis = lever(&w, hit, point).cross(along(hit));
            // Pick an off-centre hit which distinguishes velocity at the grip from the struck board.
            if axis.dot(axis) < 0.0004 || shield && axis.dot((point - hit.at).cross(along(hit))).abs() < axis.dot(axis) * 0.1 { continue; }
            return (w, hit);
        }
    }
    panic!("seed 5, idle guard: the boot must find a fitted off-centre contact, shield={shield}");
}

fn recoil(mut w: World, hit: KickContact, spin: Option<(usize, V)>, drive: V, v: V) -> f32 {
    let m = &mut w.mobs[0];
    m.drive = (drive.0, drive.1);
    let limbs = &mut m.limp.as_mut().unwrap().limbs;
    limbs[hit.bone].v = v;
    if let Some((bone, spin)) = spin { limbs[bone].spin = spin; }
    let (Meets::Mob(0), Some(now)) = w.kick_target() else { panic!("velocity leaves the current contact pose in place") };
    assert_eq!((now.at, now.bone, now.shield), (hit.at, hit.bone, hit.shield));
    w.kicks();
    let landed = w.events.iter().rev().find(|e| e.kind == Ev::Kick).unwrap();
    assert!(Met::of(landed.cells).is_some(), "the actual kick met the fitted part");
    V(w.player.vx, w.player.vy, 0.).dot(-along(hit))
}

fn expected(w: &World, closes: f32) -> f32 { shares(closes, w.weight_behind(), unmoved(&w.mobs[0])).1 }

#[test]
fn a_kick_uses_spin_at_the_bone_it_meets() {
    let (w, hit) = fitted(false);
    let axis = lever(&w, hit, hit.at).cross(along(hit));
    let spin = axis.norm() * (-0.8 * crate::tuning::tumble::WHIRLS);
    let zero = V::default();
    let other = w.mobs[0].limp.as_ref().unwrap().limbs.iter().enumerate()
        .find(|&(i, bone)| i != hit.bone && bone.mass > 0.).unwrap().0;
    let [soft, hard] = [-spin, spin].map(|spin| {
        let closes = super::LEG - spin.dot(axis);
        let back = recoil(w.clone(), hit, Some((hit.bone, spin)), zero, zero);
        assert!((back - expected(&w, closes)).abs() < 1e-4, "off-centre boot at {:?}: closing speed={closes}, recoil={back}", hit.at);
        back
    });
    assert!(hard > soft + 0.1);
    let still = recoil(w.clone(), hit, None, zero, zero);
    assert_eq!(recoil(w, hit, Some((other, spin)), zero, zero), still, "another bone's rotation cannot add to this impact");
}

#[test]
fn an_absolute_limb_speed_does_not_count_root_drive_twice() {
    let (w, hit) = fitted(false);
    let n = along(hit);
    let v = -n * 2.;
    let no_drive = recoil(w.clone(), hit, None, V::default(), v);
    assert!((no_drive - expected(&w, super::LEG + 2.)).abs() < 1e-4, "the limb centre adds its own closing speed");
    assert_eq!(recoil(w, hit, None, -n * 3., v), no_drive, "the absolute limb velocity already includes its translation");
}

#[test]
fn a_kick_into_a_shield_reads_the_moving_grip() {
    let (w, hit) = fitted(true);
    let (_, grip) = hit.shield.unwrap();
    let axis = lever(&w, hit, grip).cross(along(hit));
    let spin = axis.norm() * (-0.8 * crate::tuning::tumble::WHIRLS);
    let zero = V::default();
    let back = recoil(w.clone(), hit, Some((hit.bone, spin)), zero, zero);
    let closes = super::LEG - spin.dot(axis);
    assert!((back - expected(&w, closes)).abs() < 1e-4, "the grip at {grip:?} sets the closing speed for the board struck at {:?}: recoil={back}", hit.at);
}

#[test]
fn a_fitted_kick_spends_one_impulse_on_the_bone_it_met() {
    let (mut w, hit) = fitted(false);
    let target = &w.mobs[0];
    let mass = unmoved(target);
    let local = hit.at - V(0., 0., target.pose_root(&w.floor, 1.).2);
    let kick = along(hit) * (mass * shares(super::LEG, w.weight_behind(), mass).0 * super::BENDS);
    w.kicks();
    let actual = w.mobs[0].limp.as_ref().expect("the guard has a recovery rig");
    assert_eq!(actual.met as usize, hit.bone, "the fitted bone took the kick");

    // Start from the accepted recovery pose, with the original fixture's stationary bones.
    let mut once = (**actual).clone();
    for limb in &mut once.limbs { (limb.v, limb.spin) = (V::default(), V::default()); }
    once.struck_on(hit.bone, local, kick);
    assert!(once.limbs[hit.bone].spin.len() > 0.1, "the off-centre hit must turn its bone");
    for (bone, (now, one)) in actual.limbs.iter().zip(&once.limbs).enumerate() {
        assert!((now.v - one.v).len() < 1e-4 && (now.spin - one.spin).len() < 1e-4,
            "bone {bone}: the kick adds one impulse, v={:?}/{:?}, spin={:?}/{:?}", now.v, one.v, now.spin, one.spin);
    }
}
