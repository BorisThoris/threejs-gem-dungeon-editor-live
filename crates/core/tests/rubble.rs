//! What has fallen is seen to move as smoothly as anybody, and keeps the light from the ground it is over.

use gem_core::lost::Lost;
use gem_core::*;
use gem_matter::{Part, V, plan};
use std::collections::HashMap;

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.step(&Input::default()); w.events.clear(); w }
/// Its parts as they are drawn, by their height in the world.
fn drawn(w: &World, l: &Lost, ahead: f32) -> Vec<Part> {
    let (mut out, g) = (vec![], w.floor.ground_at(l.at.0, l.at.1));
    w.lost_parts(l, ahead, &mut out);
    for p in &mut out { p.at.2 += g; }
    out
}
fn apart(a: &[Part], b: &[Part]) -> f32 { a.iter().zip(b).map(|(a, b)| (a.at - b.at).len().max((a.turn.0 - b.turn.0).len()).max((a.turn.2 - b.turn.2).len())).fold(0., f32::max) }
/// A pillar goes over beside a hollow in the floor, and its pieces roll down into that.
fn falls() -> World {
    let mut w = lab();
    w.lab_hollow(9.5, 7.5, 1);
    w.lab_pillar(7.5, 7.5);
    w.lab_bomb(6.7, 7.5);
    w
}

/// Where a step's drawing ends the next one's begins, also over the edge of a hollow; and halfway is in between.
#[test]
fn a_piece_never_jumps_between_steps() {
    let mut w = falls();
    let mut was: HashMap<u32, (Vec<Part>, f32)> = HashMap::new();
    let (mut moved, mut far, mut edges, mut broken) = (0, 0f32, 0, 0);
    for _ in 0..500 {
        (w.player.lives, w.player.x, w.player.y) = (9, 3.5, 10.5);
        w.step(&Input::default());
        for l in &w.lost {
            let Some((before, g)) = was.get(&l.id) else {
                // One that broke off another on the way starts from where that one was.
                let now = drawn(&w, l, 1.);
                let of = was.iter().filter(|(id, (p, _))| p.len() == now.len() && w.lost.iter().all(|l| l.id != **id)).map(|(_, (p, _))| p).min_by(|a, b| apart(a, &now).total_cmp(&apart(b, &now)));
                if let Some(p) = of && apart(p, &now) < 0.3 { assert!(apart(p, &drawn(&w, l, 0.)) < 1e-4, "{} of a broken one jumps", l.id); broken += 1; }
                continue;
            };
            let (from, half, to) = (drawn(&w, l, 0.), drawn(&w, l, 0.5), drawn(&w, l, 1.));
            assert!(apart(before, &from) < 1e-4, "{} jumps {}", l.id, apart(before, &from));
            let step = apart(&from, &to);
            assert!(apart(&from, &half) <= step * 0.75 + 1e-4 && apart(&half, &to) <= step * 0.75 + 1e-4);
            (moved, far) = (moved + (step > 0.005) as u32, far.max(step));
            edges += (*g != w.floor.ground_at(l.at.0, l.at.1)) as u32;
        }
        was = w.lost.iter().map(|l| (l.id, (drawn(&w, l, 1.), w.floor.ground_at(l.at.0, l.at.1)))).collect();
    }
    println!("{moved} moves, {far:.3} the furthest in one step, {edges} over an edge, {broken} off one that broke");
    assert!(broken > 0 && moved > 100 && far > 0.05 && edges > 0);
    // What lies is drawn exactly where it lies.
    let mut out = vec![];
    for l in w.lost.iter().filter(|l| l.rests) { w.lost_parts(l, 0.3, &mut out); assert!(out == l.parts); }
}

/// The dark patch has the whole piece over it and is no larger than it need be; and it knows what is in the air.
#[test]
fn the_dark_under_a_piece_is_as_large_as_the_piece() {
    let mut w = falls();
    let (mut high, mut seen, mut grounded) = (0f32, 0, 0);
    for n in 0..500 {
        (w.player.lives, w.player.x, w.player.y) = (9, 3.5, 10.5);
        w.step(&Input::default());
        if n % 5 > 0 { continue; }
        for l in w.lost.iter().filter(|l| l.shard.is_some()) {
            let g = w.floor.ground_at(l.at.0, l.at.1);
            let plan = plan(l.figure);
            let mut parts = Vec::new();
            for ahead in [0., 0.5, 1.] {
                w.lost_parts(l, ahead, &mut parts);
                let patch = w.lost_patch(l, ahead).unwrap();
                let (sin, cos) = patch.face.sin_cos();
                let (mut lo, mut hi, mut foot) = ([f32::MAX; 3], [f32::MIN; 3], f32::MAX);
                for (_, slot) in l.body.skin.iter().zip(&plan.slots).filter(|(s, _)| s.held) {
                    let r = plan.grain * slot.big * 0.5;
                    for x in [-r, r] { for y in [-r, r] { for z in [-r, r] {
                        let q = parts[slot.part as usize].put(slot.at + V(x, y, z));
                        let (x, y) = (q.0 - patch.x, q.1 - patch.y);
                        let at = [x * cos + y * sin, y * cos - x * sin, q.2];
                        for k in 0..3 { (lo[k], hi[k]) = (lo[k].min(at[k]), hi[k].max(at[k])); }
                        if l.rests && ahead == 1. {
                            foot = foot.min(q.2 + g - w.floor.ground_at(q.0, q.1));
                        }
                    } } }
                }
                let bounds = [(-patch.long, patch.long), (-patch.wide, patch.wide), (patch.low, patch.top)];
                for (k, (low, high)) in bounds.into_iter().enumerate() {
                    assert!((lo[k] - low).abs() < 1e-4 && (hi[k] - high).abs() < 1e-4,
                        "piece {} at {ahead} has grain bounds {:?} under {patch:?}", l.id, (lo, hi));
                }
                assert!(patch.top > patch.low);
                if l.rests { grounded += (foot < 0.5) as usize; } else { high = high.max(patch.low); }
                seen += 1;
            }
        }
    }
    println!("{seen} patches, {grounded} near the ground, the highest falling piece {high:.2} up");
    assert!(seen > 100 && grounded > 0 && high > 0.5);
}
