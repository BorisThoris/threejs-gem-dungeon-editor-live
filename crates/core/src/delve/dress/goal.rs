//! Something to walk towards. Whoever steps into a great room, by whichever way, has a fire ahead of them at the far end of it,
//! however dark the rest is.

use super::*;
use crate::map::Floor;
use crate::tuning::LIGHTS;

/// Tiles from which on a room is too large for a lantern to find the end of it.
pub const GREAT: usize = 320;
/// How far to the side of straight ahead still catches the eye, and how much of the way across is the far end.
const AHEAD: f32 = 0.6;
const FAR: f32 = 0.6;
/// A fire further off than that would burn unseen, so less a step back from the way in; in a longer room it stands this side of the end.
const SEEN: (f32, f32) = (LIGHTS.0 - 1., LIGHTS.1 - 1.);

/// Just inside a way into a room: where one stands, which way one faces, and how far it is to the other side.
#[derive(Clone, Copy, Debug)]
pub struct Way { pub at: (f32, f32), pub face: (f32, f32), across: f32 }
impl Way {
    /// How far off a point at the far end is, if it is there and in sight.
    fn far(&self, f: &Floor, x: f32, y: f32) -> Option<f32> {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        let (on, off) = (dx * self.face.0 + dy * self.face.1, dx * self.face.1 - dy * self.face.0);
        (on >= (self.across * FAR).min(SEEN.1 * FAR) && dx.abs() < SEEN.0 && dy.abs() < SEEN.1 && off.abs() < on * AHEAD && clear(f, self.at.0, self.at.1, x, y, false)).then_some(on - off.abs() * 0.7)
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

impl Dresser<'_> {
    /// With dice of its own, so that the rest of the floor is what it was without.
    pub(super) fn goals(&mut self) {
        let dice = std::mem::replace(&mut self.rng, Rng::named(self.p.f.seed ^ self.depth, "goal"));
        for r in 0..self.p.f.rooms.len() {
            if self.kind(r) != Normal || self.floor(r).len() < GREAT { continue; }
            for way in ways(&self.p.f, r) {
                if way.lit(&self.p.f, r) { continue; }
                // One that went out is lit again before another is put there.
                let old = self.p.f.things.iter().position(|t| t.room == r && t.kind == Brazier && way.far(&self.p.f, t.x, t.y).is_some());
                if let Some(i) = old { self.p.f.things[i].on = true; continue; }
                let mut at: Vec<(f32, (i32, i32))> = self.floor(r).into_iter().filter_map(|p| Some((way.far(&self.p.f, p.0 as f32 + 0.5, p.1 as f32 + 0.5)?, p))).collect();
                at.sort_by(|a, b| b.0.total_cmp(&a.0));
                for (_, (x, y)) in at { if self.try_put(r, Brazier, x, y) { if let Some(t) = self.p.f.things.last_mut() { t.on = true; } break; } }
            }
        }
        self.rng = dice;
    }
}
