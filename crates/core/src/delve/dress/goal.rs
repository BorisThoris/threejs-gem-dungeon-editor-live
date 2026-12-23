//! Something to walk towards. Whoever steps into a great room sees a fire burn at the far end of it, however dark the rest is.

use super::*;

/// Tiles from which on a room is too large for a lantern to find the end of it.
pub const GREAT: usize = 320;
/// How far off its line of sight a fire may stand and still be the end of it.
const NEAR: f32 = 6.;

/// Where one stands having come in by the way nearest to the stairs down, and the furthest floor in sight of there.
pub fn look(f: &crate::map::Floor, r: usize) -> Option<((f32, f32), (f32, f32))> {
    let walk = f.steps(f.start);
    let of = |x: f32, y: f32| walk[f.idx(x, y)];
    let from = f.doors.iter().filter(|d| d.room == r && d.kind != DoorKind::Crack).filter_map(|d| {
        let (x, y) = d.center();
        DIRS.iter().map(|k| (x + k.0 as f32 * 1.2, y + k.1 as f32 * 1.2)).find(|p| f.room_of(p.0, p.1) == r as i32)
    }).min_by_key(|p| of(p.0, p.1))?;
    let m = &f.rooms[r];
    let far = |p: &(f32, f32)| (p.0 - from.0).hypot(p.1 - from.1);
    let to = (m.y..m.y + m.h).flat_map(|y| (m.x..m.x + m.w).map(move |x| (x as f32 + 0.5, y as f32 + 0.5)))
        .filter(|p| f.room_of(p.0, p.1) == r as i32 && clear(f, from.0, from.1, p.0, p.1, true)).max_by(|a, b| far(a).total_cmp(&far(b)))?;
    Some((from, to))
}
/// Does a fire burn at the far end, in plain sight?
pub fn burns(f: &crate::map::Floor, r: usize, (from, to): ((f32, f32), (f32, f32))) -> bool {
    f.things.iter().any(|t| t.room == r && (t.kind == Torch || t.kind == Brazier && t.on) && (t.x - to.0).hypot(t.y - to.1) < NEAR && clear(f, from.0, from.1, t.x, t.y, false))
}

impl Dresser<'_> {
    pub(super) fn goals(&mut self) {
        for r in 0..self.p.f.rooms.len() {
            if self.kind(r) != Normal || self.floor(r).len() < GREAT { continue; }
            let Some(way) = look(&self.p.f, r) else { continue };
            if burns(&self.p.f, r, way) { continue; }
            let (from, to) = way;
            // One that went out is lit again before another is put there.
            let old = self.p.f.things.iter().position(|t| t.room == r && t.kind == Brazier && (t.x - to.0).hypot(t.y - to.1) < NEAR && clear(&self.p.f, from.0, from.1, t.x, t.y, false));
            if let Some(i) = old { self.p.f.things[i].on = true; continue; }
            let off = |p: &(i32, i32)| (p.0 as f32 + 0.5 - to.0).hypot(p.1 as f32 + 0.5 - to.1);
            let mut at: Vec<(i32, i32)> = self.floor(r).into_iter().filter(|p| off(p) < NEAR && clear(&self.p.f, from.0, from.1, p.0 as f32 + 0.5, p.1 as f32 + 0.5, true)).collect();
            at.sort_by(|a, b| off(a).total_cmp(&off(b)));
            for (x, y) in at { if self.try_put(r, Brazier, x, y) { if let Some(t) = self.p.f.things.last_mut() { t.on = true; } break; } }
        }
    }
}
