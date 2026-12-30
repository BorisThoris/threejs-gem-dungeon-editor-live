//! What a hand has hold of where no round haft would do: the body of a gun, as the rings its mesh is drawn from.

use super::firearms::Ring;
use gem_matter::{R, V, lerp};

/// A thing in the frame of the hand on it. `at` and `turn` go from there to the frame its rings are in, and the left hand is
/// the right one in a mirror.
#[derive(Clone, Copy)]
pub(super) struct Held { pub lofts: &'static [Vec<Ring>], pub at: V, pub turn: R, pub left: bool,
    /// The two ends of what the forefinger pulls.
    pub trigger: Option<[V; 2]> }

impl Held {
    fn there(&self, V(x, y, z): V) -> V { self.at + self.turn.go(V(x, if self.left { -y } else { y }, z)) }
    /// How far a place is from its surface, and less than nothing within it.
    pub(super) fn far(&self, p: V) -> f32 {
        let p = self.there(p);
        self.lofts.iter().map(|rows| far(rows, p)).fold(f32::INFINITY, f32::min)
    }
    /// The way out of it from there.
    pub(super) fn out(&self, p: V) -> V {
        const STEP: f32 = 0.001;
        let by = |d: V| self.far(p + d * STEP) - self.far(p - d * STEP);
        V(by(V(1., 0., 0.)), by(V(0., 1., 0.)), by(V(0., 0., 1.))).norm()
    }
    /// The same thing for a hand that has moved by so much.
    pub(super) fn moved(&self, by: V) -> Held { Held { at: self.there(by), ..*self } }
    /// Where the trigger ends, as the hand has it.
    pub(super) fn pull(&self) -> Option<[V; 2]> {
        self.trigger.map(|ends| ends.map(|p| { let V(x, y, z) = self.turn.back(p - self.at); V(x, if self.left { -y } else { y }, z) }))
    }
}

/// How far `p` is from a row of ovals along the third axis.
fn far(rows: &[Ring], p: V) -> f32 {
    let last = rows.len() - 1;
    let z = p.2.clamp(rows[0].0.2, rows[last].0.2);
    let i = rows[1..last].partition_point(|r| r.0.2 <= z);
    let ((a, ax, ay), (b, bx, by)) = (rows[i], rows[i + 1]);
    let long = (b.2 - a.2).max(1e-4);
    let t = (z - a.2) / long;
    let (rx, ry) = (lerp(ax, bx, t), lerp(ay, by, t));
    let (u, v) = ((p.0 - lerp(a.0, b.0, t)) / rx, (p.1 - lerp(a.1, b.1, t)) / ry);
    let k = u.hypot(v).max(1e-3);
    // How fast that grows, across and along: a slanting side is nearer than it looks from beside it.
    let across = (u / rx).hypot(v / ry) / k;
    let along = (u * ((b.0 - a.0) + u * (bx - ax)) / rx + v * ((b.1 - a.1) + v * (by - ay)) / ry) / (k * long);
    let side = (k - 1.) / across.hypot(along);
    let past = (p.2 - z).abs();
    if past > 0. { side.max(0.).hypot(past) } else { side }
}
