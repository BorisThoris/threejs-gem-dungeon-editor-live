//! Something to walk towards. Whoever steps into a great room, by whichever way, has a fire ahead of them at the far end of it,
//! however dark the rest is.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::map::Floor;
use crate::tuning::LIGHTS;

/// Tiles from which on a room is too large for a lantern to find the end of it.
const GREAT: usize = 320;
/// How far to the side of straight ahead still catches the eye, and how much of the way across is the far end.
const AHEAD: f32 = 0.6;
const FAR: f32 = 0.6;
/// A fire further off than that would burn unseen, so less a step back from the way in; in a longer room it stands this side of the end.
const SEEN: (f32, f32) = (LIGHTS.0 - 1., LIGHTS.1 - 1.);

/// Is it one of those, and nothing but a room?
pub fn great(f: &Floor, r: usize) -> bool { f.rooms[r].kind == Normal && f.made_of(r).is_none() && f.room_at.iter().filter(|x| **x == r as i16).count() >= GREAT }

/// Just inside a way into a room: where one stands, which way one faces, and how far it is to the other side.
#[derive(Clone, Copy, Debug)]
pub struct Way { pub at: (f32, f32), pub face: (f32, f32), across: f32 }
impl Way {
    /// How far off a point at the far end is, if it is there and in sight.
    fn far(&self, f: &Floor, x: f32, y: f32) -> Option<f32> {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        let (on, off) = (dx * self.face.0 + dy * self.face.1, dx * self.face.1 - dy * self.face.0);
        (on >= (self.across * FAR).smaller(SEEN.1 * FAR) && dx.abs() < SEEN.0 && dy.abs() < SEEN.1 && off.abs() < on * AHEAD && clear(f, self.at.0, self.at.1, x, y, false)).then_some(on - off.abs() * 0.7)
    }
    /// Does a fire burn there?
    pub fn lit(&self, f: &Floor, r: usize) -> bool { f.things.iter().any(|t| t.room == r && (t.kind == Torch || t.kind == Brazier && t.on) && self.far(f, t.x, t.y).is_some()) }
}

/// The ways into a room from which one looks a good way across it.
pub fn ways(f: &Floor, r: usize) -> Vec<Way> {
    f.doors.iter().filter(|d| d.room == r && d.kind != DoorKind::Crack).filter_map(|d| {
        let (x, y) = d.center();
        let k = DIRS.iter().map(|k| (k.0 as f32, k.1 as f32)).find(|k| f.room_of(x + k.0 * 1.2, y + k.1 * 1.2) == r as i32)?;
        let at = (x + k.0 * 1.2, y + k.1 * 1.2);
        let across = (1..).map(|n| n as f32).find(|n| f.room_of(at.0 + k.0 * n, at.1 + k.1 * n) != r as i32 || !clear(f, at.0, at.1, at.0 + k.0 * n, at.1 + k.1 * n, false))?;
        (across >= 10.).then_some(Way { at, face: k, across })
    }).collect()
}

/// How near a fire may be to something: nothing that burns is on any of the eight tiles about it.
fn by(k: ThingKind) -> f32 { if matches!(k, Barrel | Crate | Table | Shelf | Cask | Sac | Jar | Banner | Web) { 1.5 } else { 0.9 } }

/// Room for a brazier: dry ground off the doorstep where it parts nothing from anything and leaves no gap one tile wide, and has no
/// company that burns.
fn fits(f: &Floor, x: i32, y: i32, r: usize) -> bool {
    const RING: [(i32, i32); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
    let near = |ox: f32, oy: f32, d: f32| (ox - x as f32 - 0.5).hypotenuse(oy - y as f32 - 0.5) < d;
    let trap = |i: usize| f.things.iter().any(|t| matches!(t.kind, Spikes | Dart | Flag | Plate) && f.idx(t.x, t.y) == i);
    let bare = |dx: i32, dy: i32| { let i = f.idx((x + dx) as f32, (y + dy) as f32); f.room_at[i] == r as i16 && f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && !trap(i) };
    if !bare(0, 0) { return false; }
    let open = RING.map(|d| bare(d.0, d.1));
    // As the dresser's `parts` and `roomy`: one stretch of open ground about it, and beyond each open side more of it.
    let ends = (0..8).filter(|&k| open[k] && !open[(k + 1) % 8] && (k % 2 == 0 || open[k - 1])).count();
    ends <= 1 && (0..4).any(|k| open[k * 2]) && (0..4).all(|k| !open[k * 2] || bare(RING[k * 2].0 * 2, RING[k * 2].1 * 2))
        && !f.things.iter().any(|t| near(t.x, t.y, by(t.kind)))
        && !f.spawns.iter().any(|s| near(s.x, s.y, 1.2)) && !f.doors.iter().any(|d| d.tiles().any(|p| near(p.0 as f32 + 0.5, p.1 as f32 + 0.5, 2.5)))
}

/// Is there bare wall behind this tile for a torch that faces `DIRS[k]`?
fn hangs(f: &Floor, x: i32, y: i32, k: usize) -> bool {
    let (d, c) = (DIRS[k], (x as f32 + 0.5, y as f32 + 0.5));
    // Wall on either side of it too, so that it is on no corner and no doorpost.
    (-1..=1).all(|n| !f.tiles[f.idx(c.0 - (d.0 + d.1 * n) as f32, c.1 - (d.1 + d.0 * n) as f32)].open())
        && !f.things.iter().any(|t| (t.x - c.0).hypotenuse(t.y - c.1) < by(t.kind))
}

/// Lights them on a floor that is done and chosen, so that everything else on it is what it was without. A room made of something has
/// fires enough, or must have none.
pub fn light(f: &mut Floor) {
    for r in 0..f.rooms.len() {
        if !great(f, r) { continue; }
        for way in ways(f, r) {
            if way.lit(f, r) { continue; }
            // One that went out is lit again before another is put there.
            let old = f.things.iter().position(|t| t.room == r && t.kind == Brazier && way.far(f, t.x, t.y).is_some());
            if let Some(i) = old { f.things[i].on = true; continue; }
            let m = &f.rooms[r];
            let mut at: Vec<(f32, (i32, i32))> = (m.y..m.y + m.h).flat_map(|y| (m.x..m.x + m.w).map(move |x| (x, y))).filter(|p| f.room_of(p.0 as f32, p.1 as f32) == r as i32)
                .filter_map(|p| Some((way.far(f, p.0 as f32 + 0.5, p.1 as f32 + 0.5)?, p))).collect();
            at.sort_by(|a, b| b.0.against(&a.0));
            if let Some(&(_, (x, y))) = at.iter().find(|(_, p)| fits(f, p.0, p.1, r)) { f.add_thing(Brazier, x as f32 + 0.5, y as f32 + 0.5, r).on = true; continue; }
            // All water, or too full to stand one in: a torch then, on the wall.
            if let Some((x, y, k)) = at.iter().find_map(|&(_, (x, y))| (0..4).find(|&k| hangs(f, x, y, k)).map(|k| (x, y, k))) {
                let d = DIRS[k];
                f.add_thing(Torch, x as f32 + 0.5 - d.0 as f32 * 0.48, y as f32 + 0.5 - d.1 as f32 * 0.48, r).face = [0., FRAC_PI_2, PI, -FRAC_PI_2][k];
            }
        }
    }
}
