//! What has fallen is seen to move as smoothly as anybody, and keeps the light from the ground it is over.

use gem_core::lost::Lost;
use gem_core::*;
use gem_matter::{GRAIN, Part, plan};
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
    let (mut high, mut seen) = (0f32, 0);
    for n in 0..500 {
        (w.player.lives, w.player.x, w.player.y) = (9, 3.5, 10.5);
        w.step(&Input::default());
        if n % 5 > 0 { continue; }
        for l in w.lost.iter().filter(|l| l.shard.is_some()) {
            let p = w.lost_patch(l, 1.).unwrap();
            let (sin, cos) = p.face.sin_cos();
            let mut most = [0f32; 2];
            let mut low = f32::MAX;
            for (s, slot) in l.body.skin.iter().zip(&plan(l.figure).slots).filter(|(s, _)| s.held) {
                let _ = s;
                let q = l.parts[slot.part as usize].put(slot.at);
                let (x, y) = (q.0 - p.x, q.1 - p.y);
                most = [most[0].max((x * cos + y * sin).abs()), most[1].max((y * cos - x * sin).abs())];
                low = low.min(q.2);
            }
            assert!(most[0] <= p.long + GRAIN && most[1] <= p.wide + GRAIN, "{most:?} under {p:?}");
            assert!(p.long < most[0] * 2. + 0.1 && p.wide < most[1] * 2. + 0.1, "{most:?} under {p:?}");
            assert!(p.low <= low + GRAIN && p.top > p.low);
            if l.rests { assert!(p.low < 0.5, "it lies {} up", p.low); }
            high = high.max(p.low);
            seen += 1;
        }
    }
    println!("{seen} patches, the highest piece {high:.2} up");
    assert!(seen > 100 && high > 0.5);
}
