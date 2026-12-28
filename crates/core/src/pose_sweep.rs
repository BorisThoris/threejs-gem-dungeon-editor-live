//! Bounds for the existing blended part pose between two fits.

use crate::tuning::crowd::{REFIT_DEPTH, REFIT_PROBES};
use gem_matter::same::Alike;
use gem_matter::{Part, V};

#[derive(Clone, Copy)]
pub(crate) struct PartPath {
    from: Part,
    to: Part,
    lengths: V,
    rates: V,
}

impl PartPath {
    pub(crate) fn new(from: Part, to: Part) -> Self {
        let a = [from.turn.0, from.turn.1, from.turn.2];
        let b = [to.turn.0, to.turn.1, to.turn.2];
        let chord = a.iter().zip(b).all(|(&x, y)| x.dot(y) > 0.);
        let lengths = [0, 1, 2].map(|i| a[i].len().larger(b[i].len()));
        let rates = [0, 1, 2].map(|i| {
            let (x, y) = (a[i], b[i]);
            let stretch = (y.len() - x.len()).abs();
            if chord {
                if x == y { return 0.; }
                // A normalized chord changes direction at most as fast as its raw chord divided by its least length.
                let d = y - x;
                let t = (-x.dot(d) / d.dot(d).larger(1e-20)).clamp(0., 1.);
                let low = (x + d * t).len().larger(1e-6);
                stretch + lengths[i] * d.len() / low
            } else {
                // In the quaternion branch an endpoint norm lies in [1/2, 2].
                // The aligned chord stays above 1/(2√2), so unit-quaternion speed is at most 8.
                stretch + 16. * lengths[i]
            }
        });
        Self { from, to, lengths: V(lengths[0], lengths[1], lengths[2]), rates: V(rates[0], rates[1], rates[2]) }
    }

    pub(crate) fn at(self, t: f32) -> Part {
        Part { at: self.from.at.lerp(self.to.at, t), turn: self.from.turn.blend(self.to.turn, t) }
    }

    pub(crate) fn breadth(self) -> f32 { self.lengths.0.larger(self.lengths.1).larger(self.lengths.2) }

    pub(crate) fn shape_speed(self, extent: V, change: V) -> f32 {
        extent.dot(self.rates) + change.dot(self.lengths)
    }

    pub(crate) fn point_speed(self, local: V) -> f32 {
        (self.to.at - self.from.at).len() + self.shape_speed(V(local.0.abs(), local.1.abs(), local.2.abs()), V::default())
    }
}

/// Each sample either proves the whole interval clear, finds a block, or asks for two smaller intervals.
pub(crate) fn path_clear(mut probe: impl FnMut(f32, f32) -> Option<bool>) -> bool {
    fn check(probe: &mut impl FnMut(f32, f32) -> Option<bool>, from: f32, to: f32, depth: usize, left: &mut usize) -> bool {
        if *left == 0 { return false; }
        *left -= 1;
        let mid = (from + to) * 0.5;
        match probe(mid, (to - from) * 0.5) {
            Some(clear) => clear,
            None if depth > 0 => check(probe, from, mid, depth - 1, left) && check(probe, mid, to, depth - 1, left),
            None => false,
        }
    }
    let mut left = REFIT_PROBES;
    check(&mut probe, 0., 1., REFIT_DEPTH, &mut left)
}
