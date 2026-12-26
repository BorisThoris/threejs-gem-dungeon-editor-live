//! The wall before a way that is hidden, once its joints are open: every stone of `gem_core::cracks` by itself, and the dark between them.

use crate::level::{CEILING, CEILINGS, FLOOR, Slab, WALL};
use crate::masonry::RAW;
use gem_core::cracks::Thin;
use gem_core::map::{DoorKind, Floor};
use gem_core::building::SIDES;
use gem_matter::GRAIN;

/// How far one sees into a joint, in grains; and all round a face there is something before it, so it lies in the dark.
const DEEP: i32 = 7;
const DARK: u8 = 15;

/// A revealed wall replaces its two broad faces. Side walls and other doors stay put.
pub fn covers(f: &Floor, shown: &[usize], x: i32, y: i32, k: usize) -> bool {
    if shown.is_empty() || x < 0 || y < 0 || x >= f.w || y >= f.h { return false; }
    let i = f.door_at[(y * f.w + x) as usize] as usize;
    shown.contains(&i) && f.doors[i].across == (k % 2 == 0)
}

/// Both sides have their own courses. Read their materials from the rooms that face them.
pub fn lay(f: &Floor, i: usize, to: &mut Vec<Slab>) {
    let d = &f.doors[i];
    if d.kind != DoorKind::Crack || d.open > 0. { return; }
    for kind in if d.across { [0, 2] } else { [1, 3] } {
        let out = SIDES[kind];
        let at = if d.across { d.x as f32 } else { d.y as f32 } + (kind < 2) as u8 as f32;
        let foot = ((d.y + out.1) * f.w + d.x + out.0) as usize;
        face(f, &f.thin_stones(i, out), at, kind, f.built_at(foot) as u8, f.ground[foot], to);
    }
}

fn face(f: &Floor, all: &[Thin], at: f32, kind: usize, raw: u8, ground: f32, to: &mut Vec<Slab>) {
    let g = |v: i32| v as f32 * GRAIN;
    // Along x or along y, and which way is out.
    let (x, out) = (kind % 2 == 1, if kind < 2 { 1. } else { -1. });
    let spot = |along: i32, back: i32| { let b = at - out * g(back); if x { [g(along), b] } else { [b, g(along)] } };
    let flat = |a: i32, b: i32, back: i32, h: i32, slab: u8, layer: u8| {
        let (p, q) = (spot(a, back), spot(b, DEEP));
        Slab { pos: [p[0].min(q[0]), p[1].min(q[1]), g(h), g(h)], size: [(p[0] - q[0]).abs(), (p[1] - q[1]).abs()], meta: [slab, layer, DARK, RAW], ..Default::default() }
    };
    for s in all {
        let ((a, b), (low, high)) = (s.along, s.high);
        // Half a joint is the stone's own: it ends a grain short of the next one and of the one over it.
        let (b1, h1) = (b - 1, high - 1);
        let p = spot(a, s.back);
        let mid = spot((a + b) / 2, 0);
        let look = f.faced_at(mid[0], mid[1], g((low + high) / 2), SIDES[kind]) as u8;
        to.push(Slab { pos: [p[0], p[1], g(low), ground], size: [g(b1 - a), g(h1 - low)], meta: [WALL + kind as u8, look, 0, 0], ..Default::default() });
        // Its top, and the underside of what lies on it; the end of it, and that of the next.
        to.push(flat(a, b, s.back, h1, FLOOR, raw));
        to.push(flat(a, b, s.back, high, CEILING, CEILINGS + raw));
        for (along, turned) in [(b1, true), (b, false)] {
            let (p, q) = (spot(along, s.back), spot(along, DEEP));
            let side = match (x, turned) { (true, true) => 0, (true, false) => 2, (false, true) => 1, (false, false) => 3 };
            to.push(Slab { pos: [p[0].min(q[0]), p[1].min(q[1]), g(low), g(low)], size: [g(DEEP - s.back), g(high - low)], meta: [WALL + side, raw, DARK, RAW], ..Default::default() });
        }
        // What is behind the joint over it and the one beside it.
        for (from, upto, lo, hi) in [(a, b, h1, high), (b1, b, low, h1)] {
            let p = spot(from, DEEP);
            to.push(Slab { pos: [p[0], p[1], g(lo), g(lo)], size: [g(upto - from), g(hi - lo)], meta: [WALL + kind as u8, raw, DARK, RAW], ..Default::default() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;
    use gem_core::{Input, World};

    #[test]
    fn lowering_the_lamp_reveals_real_joints_until_the_wall_is_broken() {
        let (mut w, i) = (0..64).find_map(|seed| {
            let w = World::lab_on(Floor::generate(seed, 2, Default::default()));
            let i = w.floor.doors.iter().position(|d| d.kind == DoorKind::Crack && d.open == 0. && !w.door_overgrown(d))?;
            Some((w, i))
        }).expect("a dry-laid wall");
        w.mobs.clear();
        let mut level = Level::default();
        let mut stones = vec![];
        lay(&w.floor, i, &mut stones);
        let faces = stones.iter().filter(|s| s.meta[3] == 0).collect::<Vec<_>>();
        assert!(faces.len() > 12);
        let have = |l: &Level| faces.iter().filter(|face| l.slabs.iter().any(|a| a.meta == face.meta && a.pos == face.pos && a.size == face.size)).count();
        let draw = |l: &mut Level, w: &World| { l.reveal(Some(w)); l.build(&w.floor).1 };
        w.floor.doors[i].seen = false;
        (w.player.oil, w.player.lamp_up, w.player.raise) = (90., true, 1.);
        assert!(draw(&mut level, &w));
        assert_eq!(have(&level), 0);
        w.player.lamp_up = false;
        assert!(draw(&mut level, &w));
        assert_eq!(have(&level), faces.len());
        assert!(!draw(&mut level, &w), "unchanged joints rebuilt the floor");
        let d = &w.floor.doors[i];
        assert!(d.tiles().all(|(x, y)| w.floor.shut(x, y)), "seeing a joint opened the way");
        let (x, y) = d.center();
        w.player.lamp_up = true;
        assert!(draw(&mut level, &w));
        assert_eq!(have(&level), 0);
        w.floor.doors[i].seen = true;
        assert!(draw(&mut level, &w));
        assert_eq!(have(&level), faces.len());
        w.lab_bomb(x, y);
        for _ in 0..45 { w.step(&Input::default()); }
        assert!(w.floor.doors[i].tiles().all(|(x, y)| !w.floor.shut(x, y)));
        assert!(draw(&mut level, &w));
        assert_eq!(have(&level), 0, "a broken wall still stands");
    }
}
