//! What a joint can do, measured apart from the arms so that they are not judged by what they were made with. Lengths in metres.
#![allow(dead_code)]
use gem_matter::{R, V};
pub fn deg(a: V, b: V) -> f32 { a.cross(b).len().atan2(a.dot(b)).to_degrees() }
#[derive(Clone, Copy, Debug, Default)]
pub struct Joints { pub flexion: f32, pub twist: Option<f32>, pub extends: f32, pub radial: f32, pub wrist: f32, pub lifted: f32, pub outward: f32 }
pub fn sign(side: usize) -> f32 { if side == 0 { -1. } else { 1. } }
pub fn joints(side: usize, shoulder: V, elbow: V, palm: V, wrist: V, hand: R) -> Joints {
    let s = sign(side);
    let hand = R(hand.0.norm(), hand.1.norm(), hand.2.norm());
    let (up, fore) = ((elbow - shoulder).norm(), (wrist - elbow).norm());
    let way = hand.back(fore * -1.);
    let flexion = deg(up, palm - elbow);
    let axis = hand.0.cross(fore);
    let (sn, cs) = (axis.len(), hand.0.dot(fore));
    let thumb = if sn < 1e-5 { hand.2 } else { let k = axis * (1. / sn); hand.2 * cs + k.cross(hand.2) * sn + k * (k.dot(hand.2) * (1. - cs)) };
    let level = |v: V| v - fore * v.dot(fore);
    let (zero, thumb) = (level(up * -1.), level(thumb));
    let twist = (flexion > 15. && flexion < 165.).then(|| -s * zero.cross(thumb).dot(fore).atan2(zero.dot(thumb)).to_degrees());
    Joints { flexion, twist, extends: (way.1 * s).atan2(-way.0).to_degrees(), radial: way.2.atan2(-way.0).to_degrees(), wrist: deg(hand.0, fore),
        lifted: deg(up, V(0., 0., -1.)), outward: (up.1 * s).atan2(up.0).to_degrees() }
}
pub fn past(j: &Joints) -> [f32; 5] {
    let over = |x: f32, lo: f32, hi: f32| (x - hi).max(lo - x).max(0.);
    let shoulder = if j.lifted < 30. { 0. } else { over(j.outward, -45., if j.lifted > 60. { 135. } else { 180. }) };
    [over(j.flexion, 0., 145.), j.twist.map_or(0., |t| over(t, -80., 80.)), over(j.extends, -70., 65.), over(j.radial, -35., 20.), shoulder]
}
/// Which way round the line from shoulder to hand the elbow is, from hanging down. None where it hardly has a side.
pub fn swivel(shoulder: V, elbow: V, palm: V) -> Option<f32> {
    let line = (palm - shoulder).norm();
    let off = (elbow - shoulder) - line * (elbow - shoulder).dot(line);
    let down = V(0., 0., -1.) - line * -line.2;
    (off.len() > 0.05 && down.len() > 0.1).then(|| down.cross(off).dot(line).atan2(down.dot(off)).to_degrees())
}
pub fn turned(a: Option<f32>, b: Option<f32>) -> f32 { match (a, b) { (Some(a), Some(b)) => { let d = (b - a).rem_euclid(360.); d.min(360. - d) } _ => 0. } }
